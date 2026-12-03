//! Helpers shared by the integration tests. All data is made up.

#![allow(dead_code)]

use std::time::SystemTime;

use serde_json::Value;
use uma_stable_match_server::{load_scan, Cache, ClubDetails, Scan, ScanConfig};
use uma_stable_match_umamoe_client::{Circle, Priority};

/// Loads `listing` as a published scan: only clubs in the scan window, then the
/// details of every pooled club the mock server answers for. Marks the scan finished in `cache`.
pub async fn load_listing(
    details: &ClubDetails,
    cache: &Cache,
    listing: &[Value],
    config: &ScanConfig,
) -> Scan {
    let rows: Vec<Circle> = listing
        .iter()
        .map(|row| serde_json::from_value(row.clone()).unwrap())
        .filter(|row: &Circle| {
            row.monthly_rank
                .and_then(|rank| u32::try_from(rank).ok())
                .is_some_and(|rank| (config.rank_from..=config.last_rank()).contains(&rank))
        })
        .collect();
    let ids: Vec<u64> = rows.iter().map(|row| row.circle_id).collect();
    let mut scan = load_scan(details, rows, config).await;
    let pooled: Vec<u64> = {
        let pool = details.pool().read().unwrap();
        ids.into_iter().filter(|id| pool.contains(*id)).collect()
    };
    let mut loaded = 0;
    let mut failed = 0;
    for id in pooled {
        match details.get(id, Priority::Background).await {
            Ok(_) => loaded += 1,
            Err(_) => failed += 1,
        }
    }
    scan.prefetched = loaded;
    scan.failed = failed;
    cache.finish_scan(Ok(scan.clone()), SystemTime::now());
    scan
}
