use super::*;

#[test]
fn month_labels_are_year_and_month() {
    assert_eq!(month_label((2026, 3)), "2026-03");
    assert_eq!(month_label((2026, 12)), "2026-12");
}

#[test]
fn shared_failures_keep_their_public_message() {
    let error = ScanError::Shared("listing clubs failed: could not reach uma.moe".into());
    assert_eq!(
        error.public_message(),
        "listing clubs failed: could not reach uma.moe"
    );
    assert_eq!(
        error.to_string(),
        "listing clubs failed: could not reach uma.moe"
    );
}

#[test]
fn failures_where_the_scan_ran_keep_their_origin() {
    let error = ScanError::Failed {
        origin: "network",
        message: "listing clubs failed: could not reach uma.moe".into(),
    };
    assert_eq!(error.origin(), "network");
    assert_eq!(
        error.public_message(),
        "listing clubs failed: could not reach uma.moe"
    );
}

fn lower(rank_to: u32, lower_to: Option<u32>) -> ScanConfig {
    ScanConfig {
        rank_to,
        lower_to,
        ..ScanConfig::default()
    }
}

#[test]
fn the_lower_range_starts_below_the_window() {
    let config = lower(900, Some(2_000));
    assert_eq!(config.last_rank(), 2_000);
    assert!(!config.is_lower(900));
    assert!(config.is_lower(901));
    assert!(config.is_lower(2_000));
    assert!(!config.is_lower(2_001));
    assert_eq!(lower(900, None).last_rank(), 900);
    assert_eq!(lower(900, Some(800)).last_rank(), 900);
    assert!(!lower(900, None).is_lower(901));
}

fn row(rank: i32, points: i64, updated: &str) -> Circle {
    Circle {
        monthly_rank: Some(rank),
        monthly_point: Some(points),
        last_updated: Some(updated.into()),
        ..Default::default()
    }
}

#[test]
fn early_in_the_month_every_lower_club_counts_as_gaining() {
    let mut circle = row(1_500, 100, "2026-03-02T15:00:00Z");
    circle.yesterday_points = Some(100);
    assert!(gaining(&circle));
    circle.last_updated = Some("2026-03-19T15:00:00Z".into());
    assert!(!gaining(&circle));
    circle.yesterday_points = Some(90);
    assert!(gaining(&circle));
    circle.yesterday_points = None;
    assert!(gaining(&circle));
}
