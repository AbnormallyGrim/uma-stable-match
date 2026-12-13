//! Deck request forwarding tests.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uma_stable_match_server::{
    router, AppState, Cache, ClubDetails, DeckService, DeckServiceConfig, DeckServiceToken,
    DeckServiceUrl, DetailConfig, HumanCheck, MatchSettings, PaceLookup, RateLimits, SharedPool,
    SigningKey, TurnstileSecret, CMS_PATH, DECK_MAX_BYTES, DECK_PATH, DEFAULT_PACE_TTL,
};
use uma_stable_match_umamoe_client::{ApiKey, Client, ClientConfig};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TOKEN: &str = "made-up-deck-token-made-up-token-0005";

fn state(human: HumanCheck, requests_per_minute: u32) -> AppState {
    let client = Client::new(ClientConfig {
        base_url: "http://127.0.0.1:9".into(),
        ..ClientConfig::new(ApiKey::new("test-key"))
    })
    .unwrap();
    AppState {
        cache: Cache::new(),
        details: ClubDetails::new(&client, SharedPool::default(), DetailConfig::default()),
        matching: MatchSettings::default(),
        human,
        paces: PaceLookup::new(client, DEFAULT_PACE_TTL),
        limits: RateLimits::new(requests_per_minute, 10_000, true),
    }
}

fn app_at(url: &str, state: AppState) -> axum::Router {
    let service = DeckService::new(DeckServiceConfig {
        url: DeckServiceUrl::parse(url).unwrap(),
        token: DeckServiceToken::parse(TOKEN).unwrap(),
    });
    router(state.clone()).merge(service.router(state))
}

async fn app(service: &MockServer) -> axum::Router {
    app_at(&service.uri(), state(HumanCheck::default(), 10_000))
}

async fn answers(service: &MockServer, route: &str, status: u16, body: Value) {
    Mock::given(path(route))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(service)
        .await;
}

fn deck_request(body: impl Into<Body>) -> Request<Body> {
    Request::post(DECK_PATH)
        .header("content-type", "application/json")
        .header("x-forwarded-for", "203.0.113.1")
        .body(body.into())
        .unwrap()
}

fn cms_request() -> Request<Body> {
    Request::get(CMS_PATH)
        .header("x-forwarded-for", "203.0.113.1")
        .body(Body::empty())
        .unwrap()
}

async fn send(app: &axum::Router, request: Request<Body>) -> (StatusCode, Option<String>, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let cache = response
        .headers()
        .get("cache-control")
        .map(|v| v.to_str().unwrap().to_owned());
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, cache, body)
}

#[tokio::test]
async fn passes_the_setup_on_and_returns_the_deck() {
    let service = MockServer::start().await;
    let setup = json!({ "scenario": "made-up", "cards": [] });
    Mock::given(method("POST"))
        .and(path("/deck"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .and(body_json(&setup))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "deck": [1, 2, 3] })))
        .mount(&service)
        .await;
    let (status, cache, body) = send(&app(&service).await, deck_request(setup.to_string())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cache.as_deref(), Some("no-store"));
    assert_eq!(body, json!({ "deck": [1, 2, 3] }));
}

#[tokio::test]
async fn passes_the_setups_problems_on() {
    let service = MockServer::start().await;
    let problems = json!({ "problems": ["made-up problem"] });
    answers(&service, "/deck", 422, problems.clone()).await;
    let (status, _, body) = send(&app(&service).await, deck_request("{}")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body, problems);
}

#[tokio::test]
async fn refuses_a_body_that_isnt_a_json_object_without_asking_the_service() {
    let service = MockServer::start().await;
    let app = app(&service).await;
    for body in ["not json", "[1, 2]", ""] {
        let (status, _, _) = send(&app, deck_request(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");
    }
    let too_big = format!("{{\"x\":\"{}\"}}", "a".repeat(DECK_MAX_BYTES));
    let (status, _, _) = send(&app, deck_request(too_big)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(service.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_service_that_isnt_ready_answers_503() {
    let service = MockServer::start().await;
    answers(&service, "/deck", 503, json!("no game data yet")).await;
    let (status, _, body) = send(&app(&service).await, deck_request("{}")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "deck_planner_not_ready");
}

#[tokio::test]
async fn other_service_errors_answer_502() {
    for status in [401, 404, 500] {
        let service = MockServer::start().await;
        answers(&service, "/deck", status, json!(null)).await;
        let (answer, _, body) = send(&app(&service).await, deck_request("{}")).await;
        assert_eq!(answer, StatusCode::BAD_GATEWAY, "{status}");
        assert_eq!(body["code"], "deck_planner_unavailable");
    }
}

#[tokio::test]
async fn an_unreachable_service_answers_502() {
    let app = app_at("http://127.0.0.1:9", state(HumanCheck::default(), 10_000));
    let (status, _, body) = send(&app, deck_request("{}")).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(body["code"], "deck_planner_unavailable");
}

#[tokio::test]
async fn passes_the_cm_list_on() {
    let service = MockServer::start().await;
    let cms = json!({ "cms": [{ "id": 1, "name": "Made-up Cup" }] });
    answers(&service, "/cms", 200, cms.clone()).await;
    let (status, cache, body) = send(&app(&service).await, cms_request()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cache.as_deref(), Some("private, max-age=300"));
    assert_eq!(body, cms);
}

#[tokio::test]
async fn both_routes_need_a_human_check_token() {
    let service = MockServer::start().await;
    let human = HumanCheck::new(
        "made-up-site-key",
        TurnstileSecret::parse("made-up-secret").unwrap(),
        SigningKey::parse(&"k".repeat(32)).unwrap(),
    );
    let app = app_at(&service.uri(), state(human, 10_000));
    let (status, _, _) = send(&app, deck_request("{}")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = send(&app, cms_request()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(service.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn both_routes_are_rate_limited() {
    let service = MockServer::start().await;
    answers(&service, "/deck", 200, json!({})).await;
    answers(&service, "/cms", 200, json!({ "cms": [] })).await;
    let app = app_at(&service.uri(), state(HumanCheck::default(), 1));
    assert_eq!(send(&app, deck_request("{}")).await.0, StatusCode::OK);
    assert_eq!(
        send(&app, cms_request()).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
}
