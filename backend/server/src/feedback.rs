//! The feedback form: a visitor's message, posted to a private Discord channel through a webhook,
//! optionally one channel per category.
//! See the README's Feedback section.

use std::fmt;
use std::net::IpAddr;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Json, Router};
use governor::clock::Clock;
use governor::{DefaultDirectRateLimiter, DefaultKeyedRateLimiter, Quota};
use serde::Deserialize;
use serde_json::json;
use uma_stable_match_discord::Discord;

use crate::api_error::ApiError;
use crate::app::AppState;
use crate::limits::{limit_requests, Visitor};

/// Where the form posts.
pub const FEEDBACK_PATH: &str = "/api/v1/feedback";

/// Longest message, in characters. Leaves room for the header within Discord's 2000.
pub const MESSAGE_MAX: usize = 1500;

const PAGE_MAX: usize = 100;
const NAME_MAX: usize = 64;
const BODY_LIMIT: usize = 16 * 1024;
const POST_TIMEOUT: Duration = Duration::from_secs(5);
/// Discord's flag that stops links in the message from unfurling.
const SUPPRESS_EMBEDS: u32 = 1 << 2;
const WEBHOOK_PREFIXES: [&str; 2] = [
    "https://discord.com/api/webhooks/",
    "https://discordapp.com/api/webhooks/",
];

/// A Discord webhook that receives feedback. `Debug` output hides it.
#[derive(Clone, PartialEq, Eq)]
pub struct WebhookUrl(String);

impl WebhookUrl {
    /// The URL, or `None` if it isn't a Discord webhook URL.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let rest = WEBHOOK_PREFIXES
            .iter()
            .find_map(|prefix| value.strip_prefix(prefix))?;
        let valid = !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_'));
        valid.then(|| Self(value.to_owned()))
    }
}

impl fmt::Debug for WebhookUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WebhookUrl(<redacted>)")
    }
}

/// Where each category is posted: its own webhook if set, else `default`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackWebhooks {
    /// Takes feedback, and bugs or ideas when they have no webhook of their own.
    pub default: WebhookUrl,
    /// Bug reports.
    pub bug: Option<WebhookUrl>,
    /// Ideas.
    pub idea: Option<WebhookUrl>,
}

impl FeedbackWebhooks {
    /// Every category posted to `default`.
    pub fn new(default: WebhookUrl) -> Self {
        Self {
            default,
            bug: None,
            idea: None,
        }
    }

    fn for_category(&self, category: Category) -> &WebhookUrl {
        let own = match category {
            Category::Bug => self.bug.as_ref(),
            Category::Idea => self.idea.as_ref(),
            Category::Feedback => None,
        };
        own.unwrap_or(&self.default)
    }
}

/// How often feedback may be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedbackLimits {
    /// Messages per visitor, and per signed-in person, per hour.
    pub per_visitor_per_hour: u32,
    /// Messages from everyone together per hour.
    pub overall_per_hour: u32,
}

impl Default for FeedbackLimits {
    fn default() -> Self {
        Self {
            per_visitor_per_hour: 1,
            overall_per_hour: 20,
        }
    }
}

/// The feedback form's webhooks and counters. Clones share the same counters.
#[derive(Clone)]
pub struct Feedback {
    webhooks: FeedbackWebhooks,
    client: reqwest::Client,
    visitors: Arc<DefaultKeyedRateLimiter<IpAddr>>,
    people: Arc<DefaultKeyedRateLimiter<u64>>,
    overall: Arc<DefaultDirectRateLimiter>,
}

impl fmt::Debug for Feedback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feedback").finish_non_exhaustive()
    }
}

impl Feedback {
    /// Feedback posted to `webhooks`, sent no more often than `limits` allow.
    pub fn new(webhooks: FeedbackWebhooks, limits: FeedbackLimits) -> Self {
        let client = reqwest::Client::builder()
            .timeout(POST_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("the HTTP client builds with default settings");
        let per_visitor = Quota::per_hour(at_least_one(limits.per_visitor_per_hour));
        Self {
            webhooks,
            client,
            visitors: Arc::new(DefaultKeyedRateLimiter::keyed(per_visitor)),
            people: Arc::new(DefaultKeyedRateLimiter::keyed(per_visitor)),
            overall: Arc::new(DefaultDirectRateLimiter::direct(Quota::per_hour(
                at_least_one(limits.overall_per_hour),
            ))),
        }
    }

    /// Posts to `origin` (such as `http://127.0.0.1:1234`) instead of Discord, keeping each
    /// webhook's path, for tests.
    pub fn with_discord_origin(mut self, origin: &str) -> Self {
        let swap = |url: &mut WebhookUrl| {
            let path = WEBHOOK_PREFIXES
                .iter()
                .find_map(|prefix| url.0.strip_prefix(prefix.trim_end_matches("api/webhooks/")))
                .unwrap_or_default();
            url.0 = format!("{}/{path}", origin.trim_end_matches('/'));
        };
        swap(&mut self.webhooks.default);
        for url in [&mut self.webhooks.bug, &mut self.webhooks.idea]
            .into_iter()
            .flatten()
        {
            swap(url);
        }
        self
    }
}

fn at_least_one(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap_or(NonZeroU32::MIN)
}

/// `POST /api/v1/feedback`, behind the per-minute request limit. `Discord`, when it's added as an
/// extension, names the signed-in sender.
pub fn router(state: AppState, feedback: Feedback) -> Router {
    Router::new()
        .route(
            FEEDBACK_PATH,
            post(submit)
                .route_layer(from_fn_with_state(state.clone(), limit_requests))
                .layer(DefaultBodyLimit::max(BODY_LIMIT)),
        )
        .layer(Extension(feedback))
        .with_state(state)
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Category {
    Bug,
    Idea,
    Feedback,
}

impl Category {
    fn label(self) -> &'static str {
        match self {
            Category::Bug => "🐞 Bug",
            Category::Idea => "💡 Idea",
            Category::Feedback => "💬 Feedback",
        }
    }
}

/// How a rating from 1 (very dissatisfied) to 5 (very satisfied) shows in Discord.
fn rating_label(rating: u8) -> Option<&'static str> {
    Some(match rating {
        1 => "😠 Very dissatisfied",
        2 => "🙁 Dissatisfied",
        3 => "😐 Neutral",
        4 => "🙂 Satisfied",
        5 => "😄 Very satisfied",
        _ => return None,
    })
}

#[derive(Deserialize)]
struct Submission {
    category: Category,
    /// Optional with a rating.
    #[serde(default)]
    message: String,
    /// From 1 (very dissatisfied) to 5 (very satisfied). Only for `feedback`.
    #[serde(default)]
    rating: Option<u8>,
    /// The page's path, without its query.
    #[serde(default)]
    page: Option<String>,
    /// A fresh Turnstile response.
    #[serde(default)]
    response: Option<String>,
    /// A field people never see. Bots that fill in every field give themselves away.
    #[serde(default)]
    website: Option<String>,
}

async fn submit(
    State(state): State<AppState>,
    Extension(feedback): Extension<Feedback>,
    Extension(visitor): Extension<Visitor>,
    discord: Option<Extension<Discord>>,
    headers: HeaderMap,
    Json(submission): Json<Submission>,
) -> Response {
    match accept(&state, &feedback, visitor, discord, &headers, submission).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => error.into_response(),
    }
}

async fn accept(
    state: &AppState,
    feedback: &Feedback,
    visitor: Visitor,
    discord: Option<Extension<Discord>>,
    headers: &HeaderMap,
    submission: Submission,
) -> Result<(), ApiError> {
    // Looks sent, so a bot learns nothing.
    if submission.website.is_some_and(|value| !value.is_empty()) {
        metrics::counter!("feedback_total", "result" => "honeypot").increment(1);
        return Ok(());
    }
    let rating = match submission.rating {
        None => None,
        Some(_) if !matches!(submission.category, Category::Feedback) => {
            return Err(ApiError::bad_request("only feedback takes a rating"));
        }
        Some(rating) => Some(
            rating_label(rating).ok_or_else(|| ApiError::bad_request("rating must be 1 to 5"))?,
        ),
    };
    let message = clean_message(&submission.message);
    if (message.is_empty() && rating.is_none()) || message.chars().count() > MESSAGE_MAX {
        return Err(ApiError::bad_request(format!(
            "message must be 1 to {MESSAGE_MAX} characters, or empty with a rating"
        )));
    }
    state
        .human
        .check_response(submission.response.as_deref())
        .await?;
    let sender = match discord {
        Some(Extension(discord)) => discord.signed_in_person(headers).await,
        None => None,
    };

    check_keyed(&feedback.visitors, &visitor.0)?;
    if let Some((id, _)) = &sender {
        check_keyed(&feedback.people, id)?;
    }
    if let Err(not_until) = feedback.overall.check() {
        metrics::counter!("feedback_total", "result" => "busy").increment(1);
        let wait = not_until.wait_time_from(feedback.overall.clock().now());
        return Err(ApiError::rate_limited(wait).with_code("feedback_busy"));
    }

    let content = render(
        submission.category,
        rating,
        &message,
        submission.page.as_deref().and_then(clean_page),
        sender.as_ref().map(|(id, name)| (*id, name.as_deref())),
    );
    let sent = feedback
        .client
        .post(format!(
            "{}?wait=true",
            feedback.webhooks.for_category(submission.category).0
        ))
        .json(&json!({
            "content": content,
            "flags": SUPPRESS_EMBEDS,
        }))
        .send()
        .await
        .and_then(|reply| reply.error_for_status());
    match sent {
        Ok(_) => {
            metrics::counter!("feedback_total", "result" => "sent").increment(1);
            Ok(())
        }
        Err(error) => {
            metrics::counter!("feedback_total", "result" => "failed").increment(1);
            tracing::warn!(status = ?error.status(), "could not post feedback to Discord");
            Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "the feedback could not be delivered; try again later",
            ))
        }
    }
}

fn check_keyed<K>(limiter: &DefaultKeyedRateLimiter<K>, key: &K) -> Result<(), ApiError>
where
    K: Clone + Eq + std::hash::Hash,
{
    if limiter.len() > 10_000 {
        limiter.retain_recent();
    }
    limiter.check_key(key).map_err(|not_until| {
        metrics::counter!("feedback_total", "result" => "rate_limited").increment(1);
        ApiError::rate_limited(not_until.wait_time_from(limiter.clock().now()))
    })
}

/// The Discord message: a header line, then any message in a code block so Discord shows it as
/// typed, with no links, formatting or mentions.
fn render(
    category: Category,
    rating: Option<&str>,
    message: &str,
    page: Option<&str>,
    sender: Option<(u64, Option<&str>)>,
) -> String {
    let mut header = format!("**{}**", category.label());
    if let Some(rating) = rating {
        header.push_str(&format!(" · {rating}"));
    }
    if let Some(page) = page {
        header.push_str(&format!(" · page `{page}`"));
    }
    match sender {
        Some((id, Some(name))) => {
            header.push_str(&format!(" · from `{}` (`{id}`)", clean_name(name)))
        }
        Some((id, None)) => header.push_str(&format!(" · from `{id}`")),
        None => header.push_str(" · anonymous"),
    }
    if message.is_empty() {
        return header;
    }
    format!("{header}\n```text\n{message}\n```")
}

/// The message with anything that could hide text, fake its direction or break out of the code
/// block taken out: control and invisible characters, and backticks, which become `ˋ`. Line
/// endings become `\n`, trailing spaces go, and runs of blank lines shrink to one.
pub(crate) fn clean_message(raw: &str) -> String {
    let text = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line: String = line
            .chars()
            .filter(|&c| c == '\t' || !(c.is_control() || is_invisible(c)))
            .map(|c| if c == '`' { 'ˋ' } else { c })
            .collect();
        let line = line.trim_end().to_owned();
        if line.is_empty() && lines.last().is_some_and(String::is_empty) {
            continue;
        }
        lines.push(line);
    }
    lines.join("\n").trim().to_owned()
}

// Zero-width and direction-changing characters, and the invisible tag characters.
fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{061C}' | '\u{180E}'
        | '\u{200B}'..='\u{200C}' | '\u{200E}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}'
        | '\u{FEFF}' | '\u{E0000}'..='\u{E007F}')
}

/// The page path if it's a plain one, such as `/club/123`, or `None`.
pub(crate) fn clean_page(raw: &str) -> Option<&str> {
    let valid = raw.starts_with('/')
        && raw.len() <= PAGE_MAX
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'));
    valid.then_some(raw)
}

// A Discord name fit for an inline code span.
fn clean_name(raw: &str) -> String {
    raw.chars()
        .filter(|&c| c != '`' && !c.is_control() && !is_invisible(c))
        .take(NAME_MAX)
        .collect()
}

#[cfg(test)]
mod tests;
