use super::*;

fn at(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text).unwrap().into()
}

fn minutes(n: u64) -> Duration {
    Duration::from_secs(n * 60)
}

#[test]
fn defaults_follow_the_daily_update() {
    let config = RefreshConfig::default();
    assert_eq!(config.every, None);
    assert_eq!(config.margin, minutes(30));
    assert_eq!(config.recheck, minutes(60));
    assert_eq!(config.retry, minutes(5));
    assert_eq!(config.lower_delay, minutes(2 * 24 * 60));
}

#[test]
fn next_refresh_is_a_day_after_the_update_plus_the_margin() {
    let config = RefreshConfig::default();
    let updated = at("2026-03-19T15:00:00Z");
    let now = at("2026-03-19T18:00:00Z");
    assert_eq!(
        config.next_refresh(Some(updated), now),
        at("2026-03-20T15:30:00Z")
    );
}

#[test]
fn rechecks_later_when_uma_moe_has_not_updated_yet() {
    let config = RefreshConfig::default();
    let updated = at("2026-03-19T15:00:00Z");
    let now = at("2026-03-20T15:31:00Z");
    assert_eq!(
        config.next_refresh(Some(updated), now),
        at("2026-03-20T16:31:00Z")
    );
    assert_eq!(config.next_refresh(None, now), at("2026-03-20T16:31:00Z"));
}

#[test]
fn a_fixed_interval_overrides_the_daily_update() {
    let config = RefreshConfig {
        every: Some(minutes(90)),
        ..RefreshConfig::default()
    };
    let updated = at("2026-03-19T15:00:00Z");
    let now = at("2026-03-19T18:00:00Z");
    assert_eq!(
        config.next_refresh(Some(updated), now),
        at("2026-03-19T19:30:00Z")
    );
}
