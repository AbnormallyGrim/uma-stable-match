//! When stored club details are next due.

use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// When a stored club is next due for a refresh. The web app serves clubs whatever their age;
/// this sets the due time and expiry written with each club. See the crate README.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefreshConfig {
    /// Refresh every club this often instead of after uma.moe's daily update.
    pub every: Option<Duration>,
    /// Wait after uma.moe's daily update before refreshing.
    pub margin: Duration,
    /// Wait before checking again a club that uma.moe hasn't updated yet.
    pub recheck: Duration,
    /// Wait before retrying a failed refresh, and how long a due copy stays in memory.
    pub retry: Duration,
    /// How much longer lower-range clubs wait between refreshes.
    pub lower_delay: Duration,
}

impl Default for RefreshConfig {
    fn default() -> Self {
        Self {
            every: None,
            margin: Duration::from_secs(30 * 60),
            recheck: Duration::from_secs(60 * 60),
            retry: Duration::from_secs(5 * 60),
            lower_delay: 2 * DAY,
        }
    }
}

impl RefreshConfig {
    /// When to next refresh a club last updated at `last_updated`.
    pub fn next_refresh(
        &self,
        last_updated: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> DateTime<Utc> {
        if let Some(every) = self.every {
            return now + every;
        }
        match last_updated.map(|at| at + DAY + self.margin) {
            Some(due) if due > now => due,
            _ => now + self.recheck,
        }
    }
}

/// The current time.
pub fn utc_now() -> DateTime<Utc> {
    SystemTime::now().into()
}

#[cfg(test)]
mod tests;
