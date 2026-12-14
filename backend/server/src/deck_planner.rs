//! The Deck Planner's published data: the card pool and tier list published here (contract 1),
//! kept in the data service and served as versioned JSON.
//! See the README's Deck Planner section.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::api_error::ApiError;
use crate::data_service::DataService;
use crate::deck_collection::PoolRules;

/// Where the Deck Planner's data is published.
pub const PUBLISH_PATH: &str = "/api/v1/deck-planner/publish";

/// Largest publish body, in bytes.
pub const PUBLISH_MAX_BYTES: usize = 16 * 1024 * 1024;

const MIN_TOKEN_LEN: usize = 32;
const VERSION_MAX: usize = 64;
const FOREVER: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");
const NO_CACHE: HeaderValue = HeaderValue::from_static("no-cache");

/// Token each publish carries. `Debug` output hides it.
#[derive(Clone, PartialEq, Eq)]
pub struct PublishToken(String);

impl PublishToken {
    /// The token, or `None` if it's shorter than 32 characters.
    pub fn parse(value: &str) -> Option<Self> {
        (value.chars().count() >= MIN_TOKEN_LEN).then(|| Self(value.to_owned()))
    }

    // Comparing digests takes the same time wherever the tokens differ.
    fn matches(&self, given: &str) -> bool {
        Sha256::digest(self.0.as_bytes()) == Sha256::digest(given.as_bytes())
    }
}

impl fmt::Debug for PublishToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PublishToken(<redacted>)")
    }
}

/// The two published parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    CardPool,
    TierList,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Part::CardPool => "card_pool",
            Part::TierList => "tier_list",
        }
    }
}

/// One published part: its version and its JSON object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Published {
    pub(crate) version: String,
    pub(crate) body: Bytes,
}

/// Why the store didn't take a publish or answer.
#[derive(Debug)]
pub(crate) enum StoreError {
    /// This part's version is kept with different JSON; nothing was stored.
    VersionReused(Part),
    /// The store didn't answer, with why.
    Unavailable(String),
}

pub(crate) type StoreFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, StoreError>> + Send + 'a>>;

/// Where the published parts are kept: the data service, or a pretend one in tests.
pub(crate) trait PublishedStore: Send + Sync + 'static {
    /// Stores both parts (card pool, tier list) in one transaction. Returns whether each changed.
    fn publish(&self, parts: [Published; 2]) -> StoreFuture<'_, [bool; 2]>;
    /// The parts last published (card pool, tier list).
    fn latest(&self) -> StoreFuture<'_, [Option<Published>; 2]>;
}

#[derive(Debug, Default)]
struct Latest {
    // Whether the store has answered yet; until then nothing is known.
    loaded: bool,
    parts: [Option<Published>; 2],
    // What the card pool allows in a saved collection, if it has the fields for it.
    rules: Option<Arc<PoolRules>>,
}

impl Latest {
    fn new(parts: [Option<Published>; 2]) -> Self {
        let rules = parts[Part::CardPool as usize].as_ref().and_then(|pool| {
            let rules = PoolRules::from_card_pool(&pool.body);
            if rules.is_none() {
                tracing::warn!(
                    version = pool.version,
                    "the card pool lacks what saved collections are checked against"
                );
            }
            rules.map(Arc::new)
        });
        Self {
            loaded: true,
            parts,
            rules,
        }
    }

    fn get(&self, part: Part) -> Option<&Published> {
        self.parts[part as usize].as_ref()
    }
}

/// The published card pool and tier list, kept in the data service and served from memory. Clones
/// share them.
#[derive(Clone)]
pub struct DeckPlanner {
    store: Arc<dyn PublishedStore>,
    token: Option<PublishToken>,
    latest: Arc<RwLock<Latest>>,
    // Publishes one at a time, so memory follows the store's order.
    publishing: Arc<tokio::sync::Mutex<()>>,
}

impl fmt::Debug for DeckPlanner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeckPlanner").finish_non_exhaustive()
    }
}

impl DeckPlanner {
    /// Published data kept in the data service. Nothing is served until [`Self::load`] succeeds
    /// or a publish arrives. Without `token`, every publish is refused.
    pub fn new(data: DataService, token: Option<PublishToken>) -> Self {
        Self::with_store(Arc::new(data), token)
    }

    pub(crate) fn with_store(store: Arc<dyn PublishedStore>, token: Option<PublishToken>) -> Self {
        Self {
            store,
            token,
            latest: Arc::default(),
            publishing: Arc::default(),
        }
    }

    /// Reads what was last published from the store. Returns whether it answered.
    pub async fn load(&self) -> bool {
        let _publishing = self.publishing.lock().await;
        match self.store.latest().await {
            Ok(parts) => {
                *self.latest.write().unwrap_or_else(|e| e.into_inner()) = Latest::new(parts);
                true
            }
            Err(error) => {
                tracing::warn!(?error, "could not read the Deck Planner's published data");
                false
            }
        }
    }

    /// Calls [`Self::load`] every `every` until it succeeds.
    pub async fn load_until_answered(self, every: Duration) {
        while !self.load().await {
            tokio::time::sleep(every).await;
        }
    }

    /// `GET /api/v1/deck-planner/current` and each part by version, for the app's port.
    pub fn router(self) -> Router {
        Router::new()
            .route("/api/v1/deck-planner/current", get(current))
            .route("/api/v1/deck-planner/card-pool/{version}", get(card_pool))
            .route("/api/v1/deck-planner/tier-list/{version}", get(tier_list))
            .with_state(self)
    }

    /// `POST /api/v1/deck-planner/publish`. Serve it only on a private address, never the app's
    /// port. Without a token, every publish is refused.
    pub fn publish_router(self) -> Router {
        Router::new()
            .route(
                PUBLISH_PATH,
                post(publish).layer(DefaultBodyLimit::max(PUBLISH_MAX_BYTES)),
            )
            .with_state(self)
    }

    /// What the current card pool allows in a saved collection, or `None` before it's loaded
    /// or if it lacks the fields for it.
    pub(crate) fn pool_rules(&self) -> Option<Arc<PoolRules>> {
        self.latest().rules.clone()
    }

    fn latest(&self) -> std::sync::RwLockReadGuard<'_, Latest> {
        self.latest.read().unwrap_or_else(|e| e.into_inner())
    }

    async fn store(&self, parts: [Published; 2]) -> Result<[bool; 2], StoreError> {
        let _publishing = self.publishing.lock().await;
        let changed = self.store.publish(parts.clone()).await?;
        // Both parts are known now, whether or not loading had finished.
        *self.latest.write().unwrap_or_else(|e| e.into_inner()) = Latest::new(parts.map(Some));
        Ok(changed)
    }
}

fn outcome(changed: bool) -> &'static str {
    if changed {
        "published"
    } else {
        "unchanged"
    }
}

/// The publish body: both parts, each a JSON object with a `version`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    card_pool: Map<String, Value>,
    tier_list: Map<String, Value>,
}

fn parse_part(part: Part, object: Map<String, Value>) -> Result<Published, ApiError> {
    let version = match object.get("version") {
        Some(Value::String(v)) if valid_version(v) => v.clone(),
        _ => {
            return Err(ApiError::bad_request(format!(
                "{}.version must be 1 to {VERSION_MAX} letters, digits, '.', '-' or '_'",
                part.name()
            )))
        }
    };
    // `Map` keeps keys sorted, so the same content always gives the same bytes.
    let body = serde_json::to_vec(&object).expect("a JSON object serializes");
    Ok(Published {
        version,
        body: Bytes::from(body),
    })
}

fn valid_version(version: &str) -> bool {
    (1..=VERSION_MAX).contains(&version.len())
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

async fn publish(
    State(planner): State<DeckPlanner>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let given = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let authorized = match (&planner.token, given) {
        (Some(token), Some(given)) => token.matches(given),
        _ => false,
    };
    if !authorized {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid publish token",
        ));
    }
    let payload: Payload = serde_json::from_slice(&body).map_err(|e| {
        ApiError::bad_request(format!(
            "the body must be {{\"card_pool\": {{...}}, \"tier_list\": {{...}}}}: {e}"
        ))
    })?;
    let parts = [
        parse_part(Part::CardPool, payload.card_pool)?,
        parse_part(Part::TierList, payload.tier_list)?,
    ];
    let versions = parts.clone().map(|p| p.version);
    match planner.store(parts).await {
        Ok([card_pool, tier_list]) => {
            tracing::info!(
                card_pool = %versions[0],
                tier_list = %versions[1],
                card_pool_outcome = outcome(card_pool),
                tier_list_outcome = outcome(tier_list),
                "deck planner publish"
            );
            Ok(Json(json!({
                "card_pool": outcome(card_pool),
                "tier_list": outcome(tier_list),
            })))
        }
        Err(StoreError::VersionReused(part)) => Err(ApiError::new(
            StatusCode::CONFLICT,
            format!(
                "{} version is already published with different content; give the new content a new version",
                part.name()
            ),
        )
        .with_code("version_reused")),
        Err(StoreError::Unavailable(reason)) => {
            tracing::error!(reason, "deck planner publish failed");
            Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "could not store the publish; try again",
            ))
        }
    }
}

async fn current(State(planner): State<DeckPlanner>) -> Response {
    let latest = planner.latest();
    if !latest.loaded {
        return not_loaded();
    }
    let version = |part| latest.get(part).map(|p: &Published| p.version.clone());
    let body = json!({
        "card_pool": version(Part::CardPool),
        "tier_list": version(Part::TierList),
    });
    ([(CACHE_CONTROL, NO_CACHE)], Json(body)).into_response()
}

async fn card_pool(state: State<DeckPlanner>, version: Path<String>) -> Response {
    serve(state, version, Part::CardPool)
}

async fn tier_list(state: State<DeckPlanner>, version: Path<String>) -> Response {
    serve(state, version, Part::TierList)
}

fn not_loaded() -> Response {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "the published data isn't loaded yet; try again",
    )
    .with_code("not_loaded")
    .into_response()
}

fn serve(State(planner): State<DeckPlanner>, Path(version): Path<String>, part: Part) -> Response {
    let latest = planner.latest();
    if !latest.loaded {
        return not_loaded();
    }
    match latest.get(part).filter(|p| p.version == version) {
        Some(published) => (
            [
                (CONTENT_TYPE, HeaderValue::from_static("application/json")),
                (CACHE_CONTROL, FOREVER),
            ],
            published.body.clone(),
        )
            .into_response(),
        None => ApiError::new(StatusCode::NOT_FOUND, "not published; read current first")
            .with_code("not_current")
            .into_response(),
    }
}

#[cfg(test)]
mod tests;
