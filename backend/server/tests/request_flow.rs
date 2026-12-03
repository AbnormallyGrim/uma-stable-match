//! Shortlist and coverage tests: searches score stored clubs and never fetch. All data is made up.

mod common;

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uma_stable_match_server::{
    router, AppState, Cache, ClubDetails, DetailConfig, MatchSettings, PaceLookup, RateLimits,
    ScanConfig, SharedPool, DEFAULT_PACE_TTL,
};
use uma_stable_match_umamoe_client::{ApiKey, Client, ClientConfig, RetryConfig};
use wiremock::matchers::{path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const M: i64 = 1_000_000;
const CLUBS: u64 = 6;

fn client(server: &MockServer) -> Client {
    Client::new(ClientConfig {
        base_url: server.uri(),
        min_interval: Duration::ZERO,
        retry: RetryConfig {
            max_retries: 0,
            ..Default::default()
        },
        ..ClientConfig::new(ApiKey::new("test-key"))
    })
    .unwrap()
}

fn circle(id: u64, join_style: i32) -> Value {
    json!({
        "circle_id": id,
        "name": format!("Flow Club {id}"),
        "member_count": 10,
        "join_style": join_style,
        "monthly_rank": 100 + id,
        "monthly_point": id as i64 * M * 18 * 10,
        "last_updated": "2026-03-19T15:00:00Z",
    })
}

fn detail(id: u64, join_style: i32) -> Value {
    let members: Vec<Value> = (0..10)
        .map(|k| {
            let gain = id as i64 * M + k * M / 10;
            let fans: Vec<i64> = (0..=18).map(|day| 100 * M + gain * day).collect();
            json!({ "viewer_id": 7000 + id * 100 + k as u64, "year": 2026, "month": 3, "daily_fans": fans })
        })
        .collect();
    json!({ "circle": circle(id, join_style), "members": members })
}

struct Flow {
    server: MockServer,
    cache: Cache,
    details: ClubDetails,
}

/// Loads every club except `missing`, whose details the mock server fails, so they aren't stored.
async fn flow(closed: &[u64], missing: &[u64]) -> Flow {
    let server = MockServer::start().await;
    let style = |id: u64| if closed.contains(&id) { 3 } else { 1 };
    let rows: Vec<Value> = (1..=CLUBS).map(|id| circle(id, style(id))).collect();
    for id in 1..=CLUBS {
        let response = if missing.contains(&id) {
            ResponseTemplate::new(500)
        } else {
            ResponseTemplate::new(200).set_body_json(detail(id, style(id)))
        };
        Mock::given(path("/api/v4/circles"))
            .and(query_param("circle_id", id.to_string()))
            .respond_with(response)
            .mount(&server)
            .await;
    }

    let details = ClubDetails::new(
        client(&server),
        SharedPool::default(),
        DetailConfig::default(),
    );
    let cache = Cache::new();
    let config = ScanConfig {
        rank_from: 1,
        rank_to: 900,
        max_details: 10,
        page_size: 100,
        lower_to: None,
    };
    common::load_listing(&details, &cache, &rows, &config).await;
    server.reset().await;
    Flow {
        server,
        cache,
        details,
    }
}

impl Flow {
    async fn get(&self, matching: MatchSettings, query: &str) -> (StatusCode, Value) {
        let state = AppState {
            cache: self.cache.clone(),
            details: self.details.clone(),
            matching,
            paces: PaceLookup::new(client(&self.server), DEFAULT_PACE_TTL),
            limits: RateLimits::new(10_000, 10_000, false),
            human: Default::default(),
        };
        let response = router(state)
            .oneshot(
                Request::get(format!("/api/v1/recommendations{query}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn fetches(&self) -> usize {
        self.server.received_requests().await.unwrap().len()
    }
}

fn settings(shortlist_size: usize) -> MatchSettings {
    MatchSettings { shortlist_size }
}

const NEAR_3M: &str = "?pace=3529412";

fn ids(body: &Value) -> Vec<u64> {
    let mut ids: Vec<u64> = body["clubs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["circle_id"].as_u64().unwrap())
        .collect();
    ids.sort_unstable();
    ids
}

#[tokio::test]
async fn scores_the_nearest_stored_clubs() {
    let flow = flow(&[], &[]).await;
    let (status, body) = flow.get(settings(2), NEAR_3M).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["coverage"],
        json!({ "considered": 6, "shortlisted": 2, "scored": 4, "pending": 0 })
    );
    assert_eq!(ids(&body), vec![2, 3, 4, 5]);
    assert_eq!(flow.fetches().await, 0);
}

#[tokio::test]
async fn clubs_that_are_not_stored_are_pending_and_not_fetched() {
    let flow = flow(&[], &[3]).await;
    let (status, body) = flow.get(settings(2), NEAR_3M).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["coverage"],
        json!({ "considered": 6, "shortlisted": 2, "scored": 3, "pending": 1 })
    );
    assert_eq!(ids(&body), vec![2, 4, 5]);
    assert_eq!(flow.fetches().await, 0);
}

#[tokio::test]
async fn cached_clubs_next_to_the_shortlist_are_scored_too() {
    let flow = flow(&[], &[]).await;
    let (_, body) = flow.get(settings(1), NEAR_3M).await;
    assert_eq!(
        body["coverage"],
        json!({ "considered": 6, "shortlisted": 1, "scored": 2, "pending": 0 })
    );
    assert_eq!(ids(&body), vec![2, 3]);
}

#[tokio::test]
async fn closed_clubs_are_shortlisted_only_when_asked() {
    let flow = flow(&[3], &[]).await;
    let (_, body) = flow.get(settings(2), NEAR_3M).await;
    assert!(!ids(&body).contains(&3));

    let (_, body) = flow
        .get(settings(2), &format!("{NEAR_3M}&include_closed=true"))
        .await;
    assert!(ids(&body).contains(&3));
}

#[tokio::test]
async fn invalid_requests_are_rejected() {
    let flow = flow(&[], &[]).await;
    for query in ["?pace=0", "?pace=3000000&balance_weight=2"] {
        let (status, _) = flow.get(settings(4), query).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
    }
}

#[tokio::test]
async fn reports_the_data_month() {
    let flow = flow(&[], &[]).await;
    let (_, body) = flow.get(MatchSettings::default(), NEAR_3M).await;
    assert_eq!(body["month"], "2026-03");
}
