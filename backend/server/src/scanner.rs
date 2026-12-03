//! Turns a published club listing into the club pool.

use std::collections::HashSet;
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use uma_stable_match_umamoe_client::Circle;

use crate::details::ClubDetails;
use crate::pool::{game_month, is_early_month, previous_game_month, ClubPool, ListedClub, Period};
use crate::priors::month_before;

/// Which clubs a scan looks at. Names the shared keys its listing is published under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanConfig {
    /// Best monthly rank to include.
    pub rank_from: u32,
    /// Worst monthly rank to include.
    pub rank_to: u32,
    /// Most clubs to keep details for, best rank first.
    pub max_details: u32,
    /// Clubs per list page.
    pub page_size: u32,
    /// List below `rank_to` down to this rank too, stopping early at the first page that ends with
    /// a club with no fans this month. `None` lists only up to `rank_to`.
    pub lower_to: Option<u32>,
}

impl ScanConfig {
    /// The worst rank listed: `lower_to` when it's below `rank_to`, otherwise `rank_to`.
    pub fn last_rank(&self) -> u32 {
        self.lower_to
            .filter(|lower| *lower > self.rank_to)
            .unwrap_or(self.rank_to)
    }

    /// Whether `rank` is in the lower range, below `rank_to`.
    pub fn is_lower(&self, rank: u32) -> bool {
        rank > self.rank_to && rank <= self.last_rank()
    }
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            rank_from: 80,
            rank_to: 900,
            max_details: 200,
            page_size: 100,
            lower_to: None,
        }
    }
}

/// Result of one scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    /// Clubs that passed the scan filters.
    pub candidates: usize,
    /// Clubs whose details were loaded.
    pub prefetched: usize,
    /// Clubs whose details failed to load.
    pub failed: usize,
    /// Game month of the listed data, as `YYYY-MM`.
    pub month: Option<String>,
    /// When uma.moe last updated the listed data.
    pub updated_at: Option<DateTime<Utc>>,
}

/// Why a scan failed.
#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    /// The scan failed where it ran, with a message that's safe to show visitors.
    #[error("{message}")]
    Failed {
        /// Where it failed, for logs and metrics.
        origin: &'static str,
        /// Short, public description.
        message: String,
    },
    /// The published scan failed, with its public message.
    #[error("{0}")]
    Shared(String),
}

impl ScanError {
    /// Where the error came from. A failed published scan counts as `"server"`.
    pub fn origin(&self) -> &'static str {
        match self {
            Self::Failed { origin, .. } => origin,
            Self::Shared(_) => "server",
        }
    }

    /// A short message that's safe to show visitors: no URLs or upstream error text.
    pub fn public_message(&self) -> String {
        match self {
            Self::Failed { message, .. } | Self::Shared(message) => message.clone(),
        }
    }
}

/// Builds the club pool from a published listing and swaps it into `details`, keeping the exact
/// medians it already has and those stored in the shared cache.
pub async fn load_scan(details: &ClubDetails, rows: Vec<Circle>, config: &ScanConfig) -> Scan {
    let installed = install(details, rows, config);
    details.restore_shared_medians().await;
    let prefetched = details.cached_in_pool().len();
    tracing::info!(
        candidates = installed.candidates,
        lower = installed.lower,
        prefetched,
        "loaded the club listing"
    );
    Scan {
        candidates: installed.candidates,
        prefetched,
        failed: 0,
        month: installed.month,
        updated_at: installed.updated_at,
    }
}

/// What [`install`] put in the pool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Clubs in the pool, full clubs and the lower range included.
    pub candidates: usize,
    /// Clubs in the pool from the lower range.
    pub lower: usize,
    /// Game month of the listed data, as `YYYY-MM`.
    pub month: Option<String>,
    /// When uma.moe last updated the listed data.
    pub updated_at: Option<DateTime<Utc>>,
}

/// Builds the club pool from listed clubs and swaps it into `details`: drops lower-range clubs
/// that aren't gaining fans, picks the month, and carries over the exact medians that still apply.
pub fn install(details: &ClubDetails, rows: Vec<Circle>, config: &ScanConfig) -> Installed {
    let rows: Vec<Circle> = rows
        .into_iter()
        .filter(|c| !config.is_lower(rank(c)) || gaining(c))
        .collect();
    let snapshot = rows
        .iter()
        .filter_map(|c| c.last_updated.as_deref())
        .filter_map(|t| DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.with_timezone(&Utc))
        .max();
    // The first two days have too little data for this month's points, so the pool's estimates
    // and trainers fall back on last month's. Club details are this month's, blended with priors.
    let prior_period = snapshot
        .filter(|at| is_early_month(*at))
        .map(previous_game_month);
    let month = snapshot.map(|at| month_label(game_month(at)));

    let listed = if prior_period.is_some() {
        ListedClub::from_circle_last_month
    } else {
        ListedClub::from_circle
    };
    let mut pool = ClubPool::new(rows.iter().filter_map(listed));
    let lower = rows
        .iter()
        .filter(|c| config.is_lower(rank(c)) && pool.contains(c.circle_id))
        .map(|c| c.circle_id)
        .collect::<HashSet<_>>()
        .len();
    // The cache drops clubs as they come due, just before the daily scan, so the previous pool
    // holds most medians. Another month's medians don't apply.
    let previous = snapshot.map(|at| month_before(game_month(at)));
    match (details.listing(), previous) {
        (Some((_, listed)), _) if listed == month => {
            details.carry_exact_medians(&mut pool);
        }
        (Some((_, Some(listed))), Some(previous)) if listed == month_label(previous) => {
            details.keep_club_priors(previous);
        }
        _ => {}
    }
    details.set_period(None);
    details.set_prior_period(prior_period);
    details.set_listed(rows.into_iter().map(|c| (c.circle_id, c)));
    details.restore_exact_medians(&mut pool);
    let candidates = pool.len();
    details.replace_pool(pool);
    details.set_listing(SystemTime::now(), month.clone());
    Installed {
        candidates,
        lower,
        month,
        updated_at: snapshot,
    }
}

fn gaining(circle: &Circle) -> bool {
    if listed_early(circle) {
        return true;
    }
    let points = circle.monthly_point.unwrap_or(0);
    points > 0
        && circle
            .yesterday_points
            .is_none_or(|yesterday| points > yesterday)
}

fn rank(circle: &Circle) -> u32 {
    circle
        .monthly_rank
        .and_then(|r| u32::try_from(r).ok())
        .unwrap_or(u32::MAX)
}

fn month_label((year, month): Period) -> String {
    format!("{year:04}-{month:02}")
}

fn listed_early(circle: &Circle) -> bool {
    circle
        .last_updated
        .as_deref()
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
        .is_some_and(|t| is_early_month(t.with_timezone(&Utc)))
}

#[cfg(test)]
mod tests;
