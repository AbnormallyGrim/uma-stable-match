//! Follows the scans published in Redis.

use std::future::Future;
use std::time::{Duration, SystemTime};

use tokio::sync::watch;

use crate::cache::{Cache, ScanPhase};
use crate::config::DEFAULT_SCAN_INTERVAL_MINUTES;
use crate::details::ClubDetails;
use crate::scanner::{install, load_scan, Scan, ScanConfig, ScanError};
use crate::shared::{PublishedScan, ScanInProgress, ScanTurn, SharedCache};

const WAIT_POLL: Duration = Duration::from_secs(1);
/// How long to wait before checking again for a scan that couldn't be loaded.
const FOLLOW_RETRY: Duration = Duration::from_secs(60);

/// Builds the club pool from the scans published in Redis until `shutdown` turns true: loads each
/// new one while it's current, and builds a provisional pool from a scan still in progress.
/// `every` is how long a saved scan in progress stays usable; `None` uses
/// [`DEFAULT_SCAN_INTERVAL_MINUTES`](crate::DEFAULT_SCAN_INTERVAL_MINUTES). Without Redis, or
/// while it doesn't answer, the current pool stays.
pub async fn follow_scans(
    details: ClubDetails,
    config: ScanConfig,
    every: Option<Duration>,
    cache: Cache,
    mut shutdown: watch::Receiver<bool>,
) {
    let shared = details.shared().clone();
    let interval = every.unwrap_or(Duration::from_secs(
        u64::from(DEFAULT_SCAN_INTERVAL_MINUTES) * 60,
    ));
    let mut applied: Option<String> = None;
    let mut pooled: Option<String> = None;
    loop {
        let pause = 'turn: {
            match shared.scan_turn(&config).await {
                ScanTurn::Unavailable => {
                    count_turn("unavailable");
                    tracing::warn!("the scan turn didn't answer; keeping the current club pool");
                    FOLLOW_RETRY
                }
                ScanTurn::Wait { progress } => {
                    count_turn("wait");
                    cache.begin_scan();
                    if cache.status().progress.map(|p| p.phase) != Some(ScanPhase::Waiting) {
                        cache.start_progress(ScanPhase::Waiting, None);
                    }
                    if let Some(id) = progress.filter(|id| pooled.as_ref() != Some(id)) {
                        if let Some(saved) = resumable(&shared, &config, interval).await {
                            let started = saved.started();
                            let listed = saved.rows.len();
                            install(&details, saved.rows, &config);
                            details.restore_shared_medians().await;
                            cache.update_progress(|p| {
                                p.started_at = Some(started);
                                p.listed = listed;
                            });
                            tracing::info!("built the pool from the scan in progress");
                            pooled = Some(id);
                        }
                    }
                    WAIT_POLL
                }
                ScanTurn::Fresh { id, remaining } => {
                    count_turn("fresh");
                    if applied.as_deref() != Some(id.as_str()) {
                        cache.begin_scan();
                        let started = SystemTime::now();
                        cache.start_progress(ScanPhase::Loading, Some(started));
                        let work = load_published(&details, &config);
                        let Some(result) = until_stopped(work, &mut shutdown).await else {
                            return cancelled(&cache);
                        };
                        let Some(result) = result else {
                            cache.cancel_scan();
                            tracing::warn!(
                                "the published scan is missing; waiting for the next one"
                            );
                            break 'turn FOLLOW_RETRY;
                        };
                        finish(&cache, result, "published", started);
                        applied = Some(id);
                    }
                    remaining
                }
            }
        };

        tokio::select! {
            _ = tokio::time::sleep(pause) => {}
            _ = shutdown.wait_for(|stop| *stop) => return cache.cancel_scan(),
        }
    }
}

/// Loads the published scan, or gives `None` if it's missing.
async fn load_published(
    details: &ClubDetails,
    config: &ScanConfig,
) -> Option<Result<Scan, ScanError>> {
    match details.shared().published_scan(config).await? {
        PublishedScan { outcome: Ok(rows) } => {
            tracing::info!("loading the published scan");
            Some(Ok(load_scan(details, rows, config).await))
        }
        PublishedScan {
            outcome: Err(message),
        } => Some(Err(ScanError::Shared(message))),
    }
}

async fn until_stopped<T>(
    work: impl Future<Output = T>,
    shutdown: &mut watch::Receiver<bool>,
) -> Option<T> {
    tokio::select! {
        value = work => Some(value),
        _ = shutdown.wait_for(|stop| *stop) => None,
    }
}

fn finish(
    cache: &Cache,
    result: Result<Scan, ScanError>,
    source: &'static str,
    started: SystemTime,
) {
    let outcome = if result.is_ok() { "ok" } else { "error" };
    metrics::counter!("scans_total", "source" => source, "result" => outcome).increment(1);
    let took = SystemTime::now()
        .duration_since(started)
        .unwrap_or_default();
    metrics::histogram!("scan_duration_seconds", "source" => source).record(took.as_secs_f64());
    if let Err(error) = &result {
        tracing::error!(origin = error.origin(), %error, "scan failed; keeping the last results");
    }
    cache.finish_scan(result, SystemTime::now());
}

fn cancelled(cache: &Cache) {
    cache.cancel_scan();
    tracing::info!("stopped following scans for shutdown");
}

async fn resumable(
    shared: &SharedCache,
    config: &ScanConfig,
    interval: Duration,
) -> Option<ScanInProgress> {
    let progress = shared.scan_in_progress(config).await?;
    progress
        .is_current(SystemTime::now(), interval)
        .then_some(progress)
}

fn count_turn(turn: &'static str) {
    metrics::counter!("scan_turns_total", "turn" => turn).increment(1);
}
