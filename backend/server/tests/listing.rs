//! Tests for building the club pool from a published listing. All data is made up.

use std::time::Duration;

use serde_json::{json, Value};
use uma_stable_match_server::{load_scan, ClubDetails, DetailConfig, ScanConfig, SharedPool};
use uma_stable_match_umamoe_client::{ApiKey, Circle, Client, ClientConfig, Priority};
use wiremock::matchers::{path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn config() -> ScanConfig {
    ScanConfig {
        rank_from: 10,
        rank_to: 50,
        max_details: 10,
        page_size: 3,
        lower_to: None,
    }
}

fn listed(id: u64, rank: i32, members: i32) -> Value {
    json!({
        "circle_id": id,
        "name": format!("Listed Club {id}"),
        "monthly_rank": rank,
        "member_count": members,
        "join_style": 1,
        "monthly_point": id as i64 * 1_000_000,
        "last_updated": "2026-03-19T15:00:00Z",
    })
}

fn rows(values: Vec<Value>) -> Vec<Circle> {
    values
        .into_iter()
        .map(|value| serde_json::from_value(value).unwrap())
        .collect()
}

fn details(server: &MockServer) -> ClubDetails {
    let client = Client::new(ClientConfig {
        base_url: server.uri(),
        min_interval: Duration::ZERO,
        ..ClientConfig::new(ApiKey::new("test-key"))
    })
    .unwrap();
    ClubDetails::new(client, SharedPool::default(), DetailConfig::default())
}

fn detail(id: u64) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "circle": { "circle_id": id, "name": format!("Listed Club {id}"), "member_count": 20 },
        "members": [{ "viewer_id": 7001, "year": 2026, "month": 3, "daily_fans": [100, 200, 300] }],
        "club_rank": 5,
    }))
}

async fn mount_detail(server: &MockServer, id: u64, response: ResponseTemplate) {
    Mock::given(path("/api/v4/circles"))
        .and(query_param("circle_id", id.to_string()))
        .respond_with(response)
        .mount(server)
        .await;
}

fn pooled(details: &ClubDetails, ids: impl IntoIterator<Item = u64>) -> Vec<u64> {
    let pool = details.pool().read().unwrap();
    ids.into_iter().filter(|id| pool.contains(*id)).collect()
}

#[tokio::test]
async fn full_clubs_stay_in_the_pool_but_unknown_sizes_do_not() {
    let server = MockServer::start().await;
    let mut unknown = listed(3, 14, 20);
    unknown["member_count"] = Value::Null;
    let details = details(&server);

    let scan = load_scan(
        &details,
        rows(vec![listed(1, 12, 30), listed(2, 13, 29), unknown]),
        &config(),
    )
    .await;
    assert_eq!(scan.candidates, 2);
    assert_eq!(pooled(&details, 1..=3), vec![1, 2]);
    let pool = details.pool().read().unwrap();
    assert!(!pool.is_joinable(1));
    assert!(pool.is_joinable(2));
}

#[tokio::test]
async fn closed_clubs_stay_in_the_pool() {
    let server = MockServer::start().await;
    let mut closed = listed(1, 12, 20);
    closed["join_style"] = json!(3);
    let details = details(&server);

    load_scan(&details, rows(vec![closed, listed(2, 13, 20)]), &config()).await;
    assert_eq!(pooled(&details, 1..=2), vec![1, 2]);
}

#[tokio::test]
async fn clubs_without_points_are_left_out() {
    let server = MockServer::start().await;
    let mut no_points = listed(1, 12, 20);
    no_points["monthly_point"] = Value::Null;
    let details = details(&server);

    let scan = load_scan(
        &details,
        rows(vec![no_points, listed(2, 13, 20)]),
        &config(),
    )
    .await;
    assert_eq!(scan.candidates, 1);
    assert_eq!(pooled(&details, 1..=2), vec![2]);
}

#[tokio::test]
async fn reports_the_game_month_and_update_time() {
    let server = MockServer::start().await;
    let details = details(&server);

    let scan = load_scan(&details, rows(vec![listed(1, 12, 20)]), &config()).await;
    assert_eq!(scan.month.as_deref(), Some("2026-03"));
    assert_eq!(
        scan.updated_at.map(|t| t.to_rfc3339()).as_deref(),
        Some("2026-03-19T15:00:00+00:00")
    );
}

#[tokio::test]
async fn clubs_loaded_since_count_as_prefetched_in_the_next_listing() {
    let server = MockServer::start().await;
    mount_detail(&server, 1, detail(1)).await;
    let details = details(&server);

    let first = load_scan(
        &details,
        rows(vec![listed(1, 12, 20), listed(2, 13, 20)]),
        &config(),
    )
    .await;
    assert_eq!(first.prefetched, 0);
    details.get(1, Priority::Interactive).await.unwrap();
    let second = load_scan(
        &details,
        rows(vec![
            listed(1, 12, 20),
            listed(2, 13, 20),
            listed(3, 14, 20),
        ]),
        &config(),
    )
    .await;
    assert_eq!(second.candidates, 3);
    assert_eq!(second.prefetched, 1);
    assert!(details.cached(1).await.is_some());
}

#[tokio::test]
async fn missing_club_information_comes_from_the_listing() {
    let server = MockServer::start().await;
    mount_detail(
        &server,
        1,
        ResponseTemplate::new(200).set_body_json(json!({ "members": [], "club_rank": 4 })),
    )
    .await;
    let details = details(&server);
    load_scan(&details, rows(vec![listed(1, 12, 20)]), &config()).await;

    let club = details.get(1, Priority::Interactive).await.unwrap();
    assert_eq!(club.circle_id, 1);
    assert_eq!(club.name, "Listed Club 1");
    assert_eq!(club.monthly_rank, Some(12));
    assert_eq!(club.club_rank, Some(4));
}

#[tokio::test]
async fn a_new_listing_keeps_the_previous_pools_medians() {
    let server = MockServer::start().await;
    let details = details(&server);
    let listing = || rows(vec![listed(1, 12, 20), listed(2, 13, 20)]);

    load_scan(&details, listing(), &config()).await;
    // Recorded earlier, but no longer cached.
    details.pool().write().unwrap().set_exact_median(1, 123.0);
    load_scan(&details, listing(), &config()).await;

    let pool = details.pool().read().unwrap();
    assert_eq!(pool.estimated_median(1), Some(123.0));
    assert_eq!(pool.exact_medians(), 1);
}

fn early(id: u64, rank: i32) -> Value {
    let mut row = listed(id, rank, 20);
    row["last_updated"] = json!("2026-03-02T15:00:00Z");
    row["monthly_point"] = json!(id as i64 * 10_000);
    row["last_month_point"] = json!(id as i64 * 56_000_000);
    row
}

#[tokio::test]
async fn a_new_month_drops_the_previous_pools_medians() {
    let server = MockServer::start().await;
    let mut february = listed(1, 12, 20);
    february["last_updated"] = json!("2026-02-19T15:00:00Z");
    let details = details(&server);

    load_scan(&details, rows(vec![february]), &config()).await;
    details.pool().write().unwrap().set_exact_median(1, 123.0);
    let second = load_scan(&details, rows(vec![early(1, 12)]), &config()).await;

    assert_eq!(second.month.as_deref(), Some("2026-03"));
    assert_eq!(details.pool().read().unwrap().exact_medians(), 0);
}

#[tokio::test]
async fn early_in_the_month_the_pool_uses_last_months_points() {
    let server = MockServer::start().await;
    let details = details(&server);

    let scan = load_scan(&details, rows(vec![early(1, 12), early(2, 13)]), &config()).await;
    assert_eq!(scan.month.as_deref(), Some("2026-03"));
    assert_eq!(scan.candidates, 2);
    assert_eq!(details.period(), None);
    assert_eq!(details.prior_period(), Some((2026, 2)));
    let pool = details.pool().read().unwrap();
    assert_eq!(pool.estimated_median(1), Some(1_000_000.0 / 10.0));
}

#[tokio::test]
async fn later_in_the_month_there_is_no_prior_month() {
    let server = MockServer::start().await;
    let details = details(&server);

    load_scan(&details, rows(vec![listed(1, 12, 20)]), &config()).await;
    assert_eq!(details.period(), None);
    assert_eq!(details.prior_period(), None);
}

fn stalled(id: u64, rank: i32) -> Value {
    let mut row = listed(id, rank, 20);
    row["yesterday_points"] = row["monthly_point"].clone();
    row
}

#[tokio::test]
async fn the_lower_range_keeps_only_clubs_still_gaining_fans() {
    let server = MockServer::start().await;
    let config = ScanConfig {
        rank_from: 1,
        rank_to: 3,
        max_details: 10,
        page_size: 3,
        lower_to: Some(12),
    };
    let details = details(&server);

    let scan = load_scan(
        &details,
        rows(vec![
            stalled(1, 1),
            listed(2, 2, 20),
            listed(3, 3, 20),
            stalled(4, 4),
            listed(5, 5, 20),
        ]),
        &config,
    )
    .await;
    assert_eq!(scan.candidates, 4);
    assert_eq!(pooled(&details, 1..=5), vec![1, 2, 3, 5]);
}
