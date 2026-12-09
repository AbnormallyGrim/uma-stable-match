//! Log output, as readable text or JSON lines.

use std::backtrace::Backtrace;

use opentelemetry_sdk::trace::SdkTracer;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

use crate::traces::TraceExport;

/// How log lines are written, from `LOG_FORMAT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogFormat {
    /// Human-readable lines.
    #[default]
    Text,
    /// One JSON object per line, with the event's fields at the top level.
    Json,
}

/// A `LOG_FORMAT` other than `text` or `json`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("LOG_FORMAT must be text or json, got {0:?}")]
pub struct InvalidLogFormat(pub String);

impl LogFormat {
    /// Reads `LOG_FORMAT`. Unset or blank means [`LogFormat::Text`].
    pub fn from_env() -> Result<Self, InvalidLogFormat> {
        Self::parse(std::env::var("LOG_FORMAT").ok().as_deref())
    }

    /// Parses a `LOG_FORMAT` value. `None` or blank means [`LogFormat::Text`].
    pub fn parse(value: Option<&str>) -> Result<Self, InvalidLogFormat> {
        match value.map(str::trim) {
            None | Some("" | "text") => Ok(Self::Text),
            Some("json") => Ok(Self::Json),
            Some(other) => Err(InvalidLogFormat(other.to_owned())),
        }
    }
}

/// Sends logs to stdout in `format`, filtered by `RUST_LOG` (default `info`), and logs panics with a
/// stack trace. With `traces`, spans are exported too, but log lines aren't. Call it once.
pub fn init_logging(format: LogFormat, traces: Option<&TraceExport>) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    subscriber(
        format,
        filter,
        std::io::stdout,
        traces.map(TraceExport::tracer),
    )
    .init();
    std::panic::set_hook(Box::new(log_panic));
}

/// Logs a panic as one error line with its message, location and a stack trace.
fn log_panic(info: &std::panic::PanicHookInfo<'_>) {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("panic");
    tracing::error!(
        origin = "server",
        panic = message,
        location = info.location().map(|l| format!("{}:{}", l.file(), l.line())),
        backtrace = %Backtrace::force_capture(),
        "panicked"
    );
}

pub(crate) fn subscriber<W>(
    format: LogFormat,
    filter: EnvFilter,
    writer: W,
    tracer: Option<SdkTracer>,
) -> Box<dyn Subscriber + Send + Sync>
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let lines = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_file(true)
        .with_line_number(true);
    let lines = match format {
        LogFormat::Text => lines.boxed(),
        LogFormat::Json => lines
            .json()
            .flatten_event(true)
            .with_current_span(false)
            .with_span_list(false)
            .boxed(),
    };
    Box::new(
        tracing_subscriber::registry()
            .with(filter)
            .with(lines)
            .with(CountProblems::default())
            .with(sentry_layers())
            .with(export_spans(tracer)),
    )
}

/// Sends errors to Sentry as issues, and info, warning and error lines as Sentry logs, with the
/// spans as its traces. It does nothing until [`crate::init_sentry`] has started a client.
fn sentry_layers<S>() -> Vec<Box<dyn Layer<S> + Send + Sync>>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    use sentry::integrations::tracing::{ErrorLayer, LogLayer, SpanLayer};
    use tracing_subscriber::filter::LevelFilter;
    vec![
        ErrorLayer::new().with_filter(LevelFilter::ERROR).boxed(),
        LogLayer::new().with_filter(LevelFilter::INFO).boxed(),
        SpanLayer::new().with_filter(LevelFilter::INFO).boxed(),
    ]
}

// Events stay out of exported spans, so traces never hold what log lines do.
fn export_spans<S>(tracer: Option<SdkTracer>) -> Option<impl Layer<S>>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    tracer.map(|tracer| {
        tracing_opentelemetry::layer()
            .with_tracer(tracer)
            .with_filter(filter_fn(|metadata| metadata.is_span()))
    })
}

/// Counts every warning and error as `log_events_total`, by level, the file and line that logged
/// it, its message and the error it carried (the `error`, `umamoe_error`, `reason` or `panic`
/// field), so a dashboard can say what went wrong as well as where. A panic is counted at the line
/// that panicked, and a line forwarded from the `log` crate at the line its `log.file` and
/// `log.line` fields name. Long values are cut short, and once [`MAX_DISTINCT`] different label sets have
/// been counted, new ones are counted together under [`TOO_MANY`], so a message that varies, such
/// as one holding an ID, can't grow the metric without limit.
#[derive(Default)]
struct CountProblems {
    seen: std::sync::Mutex<std::collections::HashSet<Problem>>,
}

/// Most distinct label sets [`CountProblems`] keeps.
const MAX_DISTINCT: usize = 500;
/// Longest message or error kept, in characters.
const MAX_CHARS: usize = 160;
/// The message counted once [`MAX_DISTINCT`] is reached.
const TOO_MANY: &str = "(too many different messages to list)";

#[derive(Clone, PartialEq, Eq, Hash)]
struct Problem {
    level: &'static str,
    file: String,
    line: String,
    message: String,
    error: String,
}

impl<S: Subscriber> Layer<S> for CountProblems {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let metadata = event.metadata();
        let level = match *metadata.level() {
            Level::ERROR => "error",
            Level::WARN => "warn",
            _ => return,
        };
        let mut fields = Fields::default();
        event.record(&mut fields);
        let location = fields.location.as_deref().and_then(|l| l.rsplit_once(':'));
        let (file, line) = match (location, fields.log_file.take()) {
            (Some((file, line)), _) => (file.to_owned(), line.to_owned()),
            (None, Some(file)) => (file, fields.log_line.take().unwrap_or_default()),
            (None, None) => (
                metadata.file().unwrap_or_default().to_owned(),
                metadata
                    .line()
                    .map(|line| line.to_string())
                    .unwrap_or_default(),
            ),
        };
        let mut problem = Problem {
            level,
            file,
            line,
            message: shorten(&fields.message),
            error: shorten(&fields.error),
        };
        {
            let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            if !seen.contains(&problem) {
                if seen.len() < MAX_DISTINCT {
                    seen.insert(problem.clone());
                } else {
                    problem.file.clear();
                    problem.line.clear();
                    problem.message = TOO_MANY.to_owned();
                    problem.error.clear();
                }
            }
        }
        let Problem {
            level,
            file,
            line,
            message,
            error,
        } = problem;
        metrics::counter!(
            "log_events_total",
            "level" => level,
            "file" => file,
            "line" => line,
            "message" => message,
            "error" => error
        )
        .increment(1);
    }
}

/// The fields of an event that [`CountProblems`] labels it with.
#[derive(Default)]
struct Fields {
    message: String,
    /// The first of `error`, `umamoe_error`, `reason` and `panic` found, by that order.
    error: String,
    error_rank: usize,
    location: Option<String>,
    log_file: Option<String>,
    log_line: Option<String>,
}

impl Fields {
    fn keep(&mut self, name: &str, value: String) {
        const ERRORS: [&str; 4] = ["error", "umamoe_error", "reason", "panic"];
        match name {
            "message" => self.message = value,
            "location" => self.location = Some(value),
            "log.file" => self.log_file = Some(value),
            "log.line" => self.log_line = Some(value),
            _ => {
                if let Some(rank) = ERRORS.iter().position(|e| *e == name) {
                    if self.error.is_empty() || rank < self.error_rank {
                        self.error = value;
                        self.error_rank = rank;
                    }
                }
            }
        }
    }
}

impl tracing::field::Visit for Fields {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.keep(field.name(), value.to_owned());
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.keep(field.name(), format!("{value:?}"));
    }
}

/// One line, at most [`MAX_CHARS`] characters, ending in `…` when cut.
fn shorten(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX_CHARS {
        return line;
    }
    let mut short: String = line.chars().take(MAX_CHARS - 1).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests;
