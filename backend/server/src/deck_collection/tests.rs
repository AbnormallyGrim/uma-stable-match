use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use tower::ServiceExt;

use super::*;
use crate::deck_planner::{Published, PublishedStore, StoreError};

const SECRET: &str = "test-key-secret-of-at-least-32-characters";
const PLAYER: u64 = 1_000_000_001;
const COOKIE: &str = "session=signed-in";

// Card 10 reaches level 25, 30, 35, 40, 45 by limit break; card 11 is an R. Outfit 20 starts at
// 3 stars, outfit 21 at 1.
fn card_pool() -> Value {
    json!({
        "version": "1-test",
        "cards": [
            { "id": 10, "name": "Test Card", "max_level": [25, 30, 35, 40, 45] },
            { "id": 11, "name": "Other Card", "max_level": [20, 25, 30, 35, 40] },
        ],
        "outfits": [
            { "id": 20, "default_stars": 3 },
            { "id": 21, "default_stars": 1 },
        ],
    })
}

struct Pool(Option<Value>);

impl PublishedStore for Pool {
    fn publish(&self, _parts: [Published; 2]) -> crate::deck_planner::StoreFuture<'_, [bool; 2]> {
        Box::pin(async { Err(StoreError::Unavailable("not in these tests".into())) })
    }

    fn latest(&self) -> crate::deck_planner::StoreFuture<'_, [Option<Published>; 2]> {
        let part = self.0.as_ref().map(|pool| Published {
            version: "1-test".into(),
            body: Bytes::from(pool.to_string()),
        });
        Box::pin(async move { Ok([part, None]) })
    }
}

async fn planner(pool: Option<Value>) -> DeckPlanner {
    let planner = DeckPlanner::with_store(Arc::new(Pool(pool)), None);
    assert!(planner.load().await);
    planner
}

#[derive(Default)]
struct Pretend {
    saved: Mutex<HashMap<String, Saved>>,
    down: AtomicBool,
}

impl Pretend {
    fn check(&self) -> Result<(), Unavailable> {
        if self.down.load(Ordering::SeqCst) {
            return Err(Unavailable("Unavailable".into()));
        }
        Ok(())
    }
}

impl CollectionStore for Pretend {
    fn get(&self, player: String) -> StoreFuture<'_, Option<Saved>> {
        Box::pin(async move {
            self.check()?;
            Ok(self.saved.lock().unwrap().get(&player).cloned())
        })
    }

    fn put(&self, player: String, json: String) -> StoreFuture<'_, i64> {
        Box::pin(async move {
            self.check()?;
            let updated_ms = 1_700_000_000_000;
            self.saved
                .lock()
                .unwrap()
                .insert(player, Saved { json, updated_ms });
            Ok(updated_ms)
        })
    }

    fn delete(&self, player: String) -> StoreFuture<'_, bool> {
        Box::pin(async move {
            self.check()?;
            Ok(self.saved.lock().unwrap().remove(&player).is_some())
        })
    }
}

// Signed in as PLAYER with the cookie, signed out without it; or failing to check.
struct Session {
    broken: bool,
}

impl SignedIn for Session {
    fn user<'a>(&'a self, headers: &'a HeaderMap) -> UserFuture<'a> {
        Box::pin(async move {
            if self.broken {
                return Err("store timed out".into());
            }
            let signed_in = headers
                .get(axum::http::header::COOKIE)
                .is_some_and(|c| c == COOKIE);
            Ok(signed_in.then_some(PLAYER))
        })
    }
}

struct World {
    store: Arc<Pretend>,
    collections: DeckCollections,
}

impl World {
    async fn new(pool: Option<Value>) -> Self {
        let store = Arc::new(Pretend::default());
        let collections = DeckCollections::with_store(
            store.clone(),
            KeySecret::parse(SECRET).unwrap(),
            planner(pool).await,
        );
        Self { store, collections }
    }

    fn router(&self, broken: bool) -> Router {
        self.collections
            .clone()
            .router_with(Arc::new(Session { broken }), None)
    }

    async fn send(&self, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
        let response = self.router(false).oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            headers,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn get(&self) -> (StatusCode, Value) {
        let request = Request::get(COLLECTION_PATH)
            .header("cookie", COOKIE)
            .body(Body::empty())
            .unwrap();
        let (status, _, body) = self.send(request).await;
        (status, body)
    }

    async fn put(&self, body: &Value) -> (StatusCode, Value) {
        let request = Request::put(COLLECTION_PATH)
            .header("cookie", COOKIE)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let (status, _, body) = self.send(request).await;
        (status, body)
    }
}

fn collection() -> Value {
    json!({
        "cards": [{ "id": 10, "limit_break": 4, "level": 45 }],
        "outfits": [{ "id": 20, "stars": 4 }],
    })
}

#[tokio::test]
async fn a_saved_collection_is_read_back() {
    let world = World::new(Some(card_pool())).await;
    let (status, body) = world.get().await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "collection": null, "updated_ms": null }));

    let (status, body) = world.put(&collection()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "updated_ms": 1_700_000_000_000_i64 }));

    let (status, body) = world.get().await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["collection"], collection());
    assert_eq!(body["updated_ms"], json!(1_700_000_000_000_i64));
}

#[tokio::test]
async fn saving_again_replaces_the_collection() {
    let world = World::new(Some(card_pool())).await;
    world.put(&collection()).await;
    let fewer = json!({ "cards": [], "outfits": [{ "id": 21, "stars": 1 }] });
    assert_eq!(world.put(&fewer).await.0, StatusCode::OK);
    assert_eq!(world.get().await.1["collection"], fewer);
}

#[tokio::test]
async fn the_store_never_sees_the_discord_id() {
    let world = World::new(Some(card_pool())).await;
    world.put(&collection()).await;
    let saved = world.store.saved.lock().unwrap();
    let key = saved.keys().next().unwrap();
    assert_eq!(key.len(), 32);
    assert!(!key.contains(&PLAYER.to_string()));
    assert_eq!(
        *key,
        player_hash(&KeySecret::parse(SECRET).unwrap(), PLAYER)
    );
}

#[tokio::test]
async fn players_are_hashed_apart_and_by_the_secret() {
    let secret = KeySecret::parse(SECRET).unwrap();
    let other = KeySecret::parse("another-test-secret-of-32-characters-plus").unwrap();
    assert_ne!(
        player_hash(&secret, PLAYER),
        player_hash(&secret, PLAYER + 1)
    );
    assert_ne!(player_hash(&secret, PLAYER), player_hash(&other, PLAYER));
}

#[tokio::test]
async fn every_route_needs_a_signed_in_player() {
    let world = World::new(Some(card_pool())).await;
    for method in ["GET", "PUT", "DELETE"] {
        let request = Request::builder()
            .method(method)
            .uri(COLLECTION_PATH)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(collection().to_string()))
            .unwrap();
        let (status, _, body) = world.send(request).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
        assert_eq!(body["code"], "signed_out", "{method}");
    }
    assert!(world.store.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_session_that_cannot_be_checked_is_unavailable() {
    let world = World::new(Some(card_pool())).await;
    let request = Request::get(COLLECTION_PATH)
        .header("cookie", COOKIE)
        .body(Body::empty())
        .unwrap();
    let response = world.router(true).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn answers_are_never_cached() {
    let world = World::new(Some(card_pool())).await;
    let request = Request::get(COLLECTION_PATH)
        .header("cookie", COOKIE)
        .body(Body::empty())
        .unwrap();
    let (_, headers, _) = world.send(request).await;
    assert_eq!(headers[CACHE_CONTROL], "private, no-store");
}

#[tokio::test]
async fn entries_the_card_pool_refuses_are_listed_and_nothing_is_saved() {
    let world = World::new(Some(card_pool())).await;
    let bad = json!({
        "cards": [
            { "id": 99, "limit_break": 0, "level": 1 },
            { "id": 10, "limit_break": 4, "level": 45 },
            { "id": 10, "limit_break": 4, "level": 45 },
            { "id": 11, "limit_break": 5, "level": 1 },
        ],
        "outfits": [
            { "id": 98, "stars": 3 },
            { "id": 20, "stars": 2 },
            { "id": 21, "stars": 6 },
        ],
    });
    let (status, body) = world.put(&bad).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "invalid_collection");
    assert_eq!(
        body["problems"],
        json!([
            { "kind": "unknown-card", "id": 99 },
            { "kind": "repeated-card", "id": 10 },
            { "kind": "bad-limit-break", "id": 11 },
            { "kind": "unknown-outfit", "id": 98 },
            { "kind": "bad-stars", "id": 20 },
            { "kind": "bad-stars", "id": 21 },
        ])
    );
    assert!(world.store.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_level_must_fit_the_limit_break() {
    let world = World::new(Some(card_pool())).await;
    for (limit_break, level, ok) in [(0, 25, true), (0, 26, false), (2, 35, true), (1, 0, false)] {
        let body = json!({
            "cards": [{ "id": 10, "limit_break": limit_break, "level": level }],
            "outfits": [],
        });
        let (status, _) = world.put(&body).await;
        let expected = if ok {
            StatusCode::OK
        } else {
            StatusCode::UNPROCESSABLE_ENTITY
        };
        assert_eq!(status, expected, "LB{limit_break} level {level}");
    }
}

#[tokio::test]
async fn a_body_that_is_not_a_collection_is_refused() {
    let world = World::new(Some(card_pool())).await;
    for body in [
        json!({ "cards": [] }),
        json!({ "cards": [], "outfits": [], "parents": [] }),
        json!({ "cards": [{ "id": 10, "limit_break": 4 }], "outfits": [] }),
        json!({ "cards": [{ "id": -1, "limit_break": 0, "level": 1 }], "outfits": [] }),
        json!([]),
    ] {
        assert_eq!(world.put(&body).await.0, StatusCode::BAD_REQUEST, "{body}");
    }
}

#[tokio::test]
async fn a_collection_must_be_sent_as_json() {
    let world = World::new(Some(card_pool())).await;
    let request = Request::put(COLLECTION_PATH)
        .header("cookie", COOKIE)
        .header(CONTENT_TYPE, "text/plain")
        .body(Body::from(collection().to_string()))
        .unwrap();
    let (status, _, _) = world.send(request).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn nothing_is_saved_until_the_card_pool_is_loaded() {
    let world = World::new(None).await;
    let (status, body) = world.put(&collection()).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "not_loaded");
}

#[tokio::test]
async fn a_card_pool_without_levels_or_stars_saves_nothing() {
    let world = World::new(Some(json!({ "version": "1", "cards": [{ "id": 10 }] }))).await;
    assert_eq!(
        world.put(&collection()).await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn deleting_removes_the_collection() {
    let world = World::new(Some(card_pool())).await;
    world.put(&collection()).await;
    let request = Request::delete(COLLECTION_PATH)
        .header("cookie", COOKIE)
        .body(Body::empty())
        .unwrap();
    let (status, _, _) = world.send(request).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(world.get().await.1["collection"], Value::Null);
}

#[tokio::test]
async fn deleting_the_account_deletes_the_collection() {
    let world = World::new(Some(card_pool())).await;
    world.put(&collection()).await;
    world
        .collections
        .account_data()
        .forget(PLAYER)
        .await
        .unwrap();
    assert!(world.store.saved.lock().unwrap().is_empty());
    // Deleting an account with nothing saved is fine too.
    world
        .collections
        .account_data()
        .forget(PLAYER)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_store_that_is_down_is_unavailable() {
    let world = World::new(Some(card_pool())).await;
    world.store.down.store(true, Ordering::SeqCst);
    assert_eq!(world.get().await.0, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        world.put(&collection()).await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert!(world
        .collections
        .account_data()
        .forget(PLAYER)
        .await
        .is_err());
}
