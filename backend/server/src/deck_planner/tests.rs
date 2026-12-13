use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use tower::ServiceExt;

use super::*;

const TOKEN: &str = "test-publish-token-of-at-least-32-chars";

// Keeps parts as the data service does: checks both, then stores the new ones.
#[derive(Default)]
struct Pretend {
    parts: std::sync::Mutex<[Option<Published>; 2]>,
    down: std::sync::atomic::AtomicBool,
}

impl Pretend {
    fn check(&self) -> Result<(), StoreError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(StoreError::Unavailable("Unavailable".into()));
        }
        Ok(())
    }
}

impl PublishedStore for Pretend {
    fn publish(&self, parts: [Published; 2]) -> StoreFuture<'_, [bool; 2]> {
        Box::pin(async move {
            self.check()?;
            let mut kept = self.parts.lock().unwrap();
            let mut changed = [false; 2];
            for (i, new) in parts.iter().enumerate() {
                match &kept[i] {
                    Some(old) if old.version == new.version && old != new => {
                        return Err(StoreError::VersionReused(
                            [Part::CardPool, Part::TierList][i],
                        ));
                    }
                    Some(old) if old == new => {}
                    _ => changed[i] = true,
                }
            }
            *kept = parts.map(Some);
            Ok(changed)
        })
    }

    fn latest(&self) -> StoreFuture<'_, [Option<Published>; 2]> {
        Box::pin(async move {
            self.check()?;
            Ok(self.parts.lock().unwrap().clone())
        })
    }
}

async fn planner(store: &Arc<Pretend>) -> DeckPlanner {
    let planner = DeckPlanner::with_store(store.clone(), PublishToken::parse(TOKEN));
    assert!(planner.load().await);
    planner
}

fn payload(card_pool: &str, tier_list: &str, cards: u32) -> Value {
    json!({
        "card_pool": { "version": card_pool, "cards": [{ "id": 1, "name": "Test Card" }] },
        "tier_list": { "version": tier_list, "cards": cards },
    })
}

async fn send(router: Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        headers,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn post_publish(planner: &DeckPlanner, token: &str, body: &Value) -> (StatusCode, Value) {
    let request = Request::post(PUBLISH_PATH)
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let (status, _, body) = send(planner.clone().publish_router(), request).await;
    (status, body)
}

async fn get_path(planner: &DeckPlanner, path: &str) -> (StatusCode, HeaderMap, Value) {
    send(
        planner.clone().router(),
        Request::get(path).body(Body::empty()).unwrap(),
    )
    .await
}

#[tokio::test]
async fn publishes_and_serves_each_part_by_version() {
    let store = Arc::new(Pretend::default());
    let planner = planner(&store).await;
    let (_, _, current) = get_path(&planner, "/api/v1/deck-planner/current").await;
    assert_eq!(current, json!({ "card_pool": null, "tier_list": null }));

    let (status, body) = post_publish(&planner, TOKEN, &payload("100", "100-r1", 3)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "card_pool": "published", "tier_list": "published" })
    );

    let (status, headers, current) = get_path(&planner, "/api/v1/deck-planner/current").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[CACHE_CONTROL], "no-cache");
    assert_eq!(
        current,
        json!({ "card_pool": "100", "tier_list": "100-r1" })
    );

    let (status, headers, pool) = get_path(&planner, "/api/v1/deck-planner/card-pool/100").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[CACHE_CONTROL], FOREVER);
    assert_eq!(pool, payload("100", "100-r1", 3)["card_pool"]);
    let (status, _, tiers) = get_path(&planner, "/api/v1/deck-planner/tier-list/100-r1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tiers["cards"], 3);

    let (status, _, error) = get_path(&planner, "/api/v1/deck-planner/card-pool/99").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error["code"], "not_current");
}

#[tokio::test]
async fn the_same_publish_twice_changes_nothing() {
    let store = Arc::new(Pretend::default());
    let planner = planner(&store).await;
    post_publish(&planner, TOKEN, &payload("100", "100-r1", 3)).await;
    let (status, body) = post_publish(&planner, TOKEN, &payload("100", "100-r1", 3)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "card_pool": "unchanged", "tier_list": "unchanged" })
    );
}

#[tokio::test]
async fn a_new_tier_list_alone_keeps_the_card_pool() {
    let store = Arc::new(Pretend::default());
    let planner = planner(&store).await;
    post_publish(&planner, TOKEN, &payload("100", "100-r1", 3)).await;
    let (status, body) = post_publish(&planner, TOKEN, &payload("100", "100-r2", 4)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "card_pool": "unchanged", "tier_list": "published" })
    );
    let (_, _, current) = get_path(&planner, "/api/v1/deck-planner/current").await;
    assert_eq!(
        current,
        json!({ "card_pool": "100", "tier_list": "100-r2" })
    );
}

#[tokio::test]
async fn refuses_new_content_under_a_published_version() {
    let store = Arc::new(Pretend::default());
    let planner = planner(&store).await;
    post_publish(&planner, TOKEN, &payload("100", "100-r1", 3)).await;
    let (status, body) = post_publish(&planner, TOKEN, &payload("101", "100-r1", 4)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "version_reused");
    // Neither part changed.
    let (_, _, current) = get_path(&planner, "/api/v1/deck-planner/current").await;
    assert_eq!(
        current,
        json!({ "card_pool": "100", "tier_list": "100-r1" })
    );
}

#[tokio::test]
async fn a_restart_reads_what_was_published_from_the_store() {
    let store = Arc::new(Pretend::default());
    post_publish(&planner(&store).await, TOKEN, &payload("100", "100-r1", 3)).await;
    let reopened = planner(&store).await;
    let (status, _, tiers) = get_path(&reopened, "/api/v1/deck-planner/tier-list/100-r1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tiers["cards"], 3);
}

#[tokio::test]
async fn refuses_a_wrong_or_missing_token() {
    let store = Arc::new(Pretend::default());
    let planner = planner(&store).await;
    let (status, _) = post_publish(
        &planner,
        "wrong-token-of-at-least-32-characters",
        &payload("1", "1", 1),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let request = Request::post(PUBLISH_PATH)
        .body(Body::from(payload("1", "1", 1).to_string()))
        .unwrap();
    let (status, _, _) = send(planner.clone().publish_router(), request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (_, _, current) = get_path(&planner, "/api/v1/deck-planner/current").await;
    assert_eq!(current["card_pool"], Value::Null);
}

#[tokio::test]
async fn refuses_invalid_payloads() {
    let store = Arc::new(Pretend::default());
    let planner = planner(&store).await;
    let invalid = [
        json!({ "card_pool": { "version": "1" } }),
        json!({ "card_pool": { "version": "1" }, "tier_list": { "version": "1" }, "extra": 1 }),
        json!({ "card_pool": { "version": 1 }, "tier_list": { "version": "1" } }),
        json!({ "card_pool": { "version": "../1" }, "tier_list": { "version": "1" } }),
        json!({ "card_pool": { "version": "" }, "tier_list": { "version": "1" } }),
        json!({ "card_pool": [], "tier_list": { "version": "1" } }),
    ];
    for body in invalid {
        let (status, _) = post_publish(&planner, TOKEN, &body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
}

#[tokio::test]
async fn the_public_routes_cannot_publish() {
    let store = Arc::new(Pretend::default());
    let request = Request::post(PUBLISH_PATH)
        .header(AUTHORIZATION, format!("Bearer {TOKEN}"))
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(payload("1", "1", 1).to_string()))
        .unwrap();
    let response = planner(&store)
        .await
        .router()
        .oneshot(request)
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn without_a_token_every_publish_is_refused() {
    let store = Arc::new(Pretend::default());
    let planner = DeckPlanner::with_store(store.clone(), None);
    let (status, _) = post_publish(&planner, TOKEN, &payload("1", "1", 1)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn nothing_is_served_until_the_store_answers() {
    let store = Arc::new(Pretend::default());
    store.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let planner = DeckPlanner::with_store(store.clone(), PublishToken::parse(TOKEN));
    assert!(!planner.load().await);
    let (status, _, error) = get_path(&planner, "/api/v1/deck-planner/current").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(error["code"], "not_loaded");
    let (status, _, _) = get_path(&planner, "/api/v1/deck-planner/tier-list/1").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

    store.down.store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(planner.load().await);
    let (status, _, current) = get_path(&planner, "/api/v1/deck-planner/current").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(current, json!({ "card_pool": null, "tier_list": null }));
}

#[tokio::test]
async fn a_publish_the_store_refuses_is_503_and_changes_nothing() {
    let store = Arc::new(Pretend::default());
    let planner = planner(&store).await;
    store.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let (status, _) = post_publish(&planner, TOKEN, &payload("1", "1", 1)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let (_, _, current) = get_path(&planner, "/api/v1/deck-planner/current").await;
    assert_eq!(current["card_pool"], Value::Null);
}
