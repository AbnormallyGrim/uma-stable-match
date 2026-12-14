//! Deck Planner collections saved by signed-in players, kept in the data service by a keyed hash
//! of the player's Discord ID. See the README's Deck Planner section.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Sha256;
use uma_stable_match_discord::{AccountData, Discord};

use crate::api_error::ApiError;
use crate::app::AppState;
use crate::deck_planner::DeckPlanner;
use crate::limits::limit_requests;
use crate::shared::KeySecret;

/// Where the signed-in player's collection is read, saved and deleted.
pub const COLLECTION_PATH: &str = "/api/v1/deck-planner/collection";

/// Largest collection body, in bytes.
pub const COLLECTION_MAX_BYTES: usize = 256 * 1024;

/// Highest limit break (MLB).
const MAX_LIMIT_BREAK: u8 = 4;
/// Highest star level.
const MAX_STARS: u8 = 5;

const NO_STORE: HeaderValue = HeaderValue::from_static("private, no-store");

/// A saved collection: its JSON object and when it was saved (Unix milliseconds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Saved {
    pub(crate) json: String,
    pub(crate) updated_ms: i64,
}

/// The store didn't answer, with why.
#[derive(Debug)]
pub(crate) struct Unavailable(pub(crate) String);

type StoreFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, Unavailable>> + Send + 'a>>;

/// Where collections are kept, by player hash: the data service, or a pretend one in tests.
pub(crate) trait CollectionStore: Send + Sync + 'static {
    /// The player's saved collection, if any.
    fn get(&self, player: String) -> StoreFuture<'_, Option<Saved>>;
    /// Saves the player's collection. Returns when it was saved.
    fn put(&self, player: String, json: String) -> StoreFuture<'_, i64>;
    /// Deletes the player's collection. Returns whether there was one.
    fn delete(&self, player: String) -> StoreFuture<'_, bool>;
}

type UserFuture<'a> = Pin<Box<dyn Future<Output = Result<Option<u64>, String>> + Send + 'a>>;

/// Who is signed in: Discord sign-in, or a pretend one in tests.
pub(crate) trait SignedIn: Send + Sync + 'static {
    /// The signed-in Discord ID, `None` when nobody is, or why the session couldn't be checked.
    fn user<'a>(&'a self, headers: &'a HeaderMap) -> UserFuture<'a>;
}

impl SignedIn for Discord {
    fn user<'a>(&'a self, headers: &'a HeaderMap) -> UserFuture<'a> {
        Box::pin(async move {
            self.signed_in_user(headers)
                .await
                .map_err(|e| e.to_string())
        })
    }
}

/// What the card pool allows in a collection: each card's highest level at each limit break, and
/// each outfit's starting stars.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct PoolRules {
    cards: HashMap<u64, [u32; 5]>,
    outfits: HashMap<u64, u8>,
}

#[derive(Deserialize)]
struct PoolShape {
    cards: Vec<PoolCard>,
    outfits: Vec<PoolOutfit>,
}

#[derive(Deserialize)]
struct PoolCard {
    id: u64,
    max_level: [u32; 5],
}

#[derive(Deserialize)]
struct PoolOutfit {
    id: u64,
    default_stars: u8,
}

impl PoolRules {
    /// The rules from a published card pool, or `None` if it lacks the fields they need.
    pub(crate) fn from_card_pool(json: &[u8]) -> Option<Self> {
        let pool: PoolShape = serde_json::from_slice(json).ok()?;
        Some(Self {
            cards: pool
                .cards
                .into_iter()
                .map(|c| (c.id, c.max_level))
                .collect(),
            outfits: pool
                .outfits
                .into_iter()
                .map(|o| (o.id, o.default_stars))
                .collect(),
        })
    }
}

/// An owned support card.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct OwnedCard {
    id: u64,
    limit_break: u8,
    level: u32,
}

/// An owned uma outfit at its star level.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct OwnedOutfit {
    id: u64,
    stars: u8,
}

/// Owned cards and outfits, in a deck request's `collection` shape.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Collection {
    cards: Vec<OwnedCard>,
    outfits: Vec<OwnedOutfit>,
}

/// Why an entry can't be saved.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum ProblemKind {
    UnknownCard,
    RepeatedCard,
    BadLimitBreak,
    BadLevel,
    UnknownOutfit,
    RepeatedOutfit,
    BadStars,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct Problem {
    kind: ProblemKind,
    id: u64,
}

/// Every entry the card pool doesn't accept, with the same rules as a deck request: known cards
/// and outfits, each once, limit break 0 to 4, level 1 to the card's highest at that limit break,
/// stars from the outfit's starting stars to 5.
fn problems(collection: &Collection, rules: &PoolRules) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut seen = HashSet::new();
    for card in &collection.cards {
        let kind = match rules.cards.get(&card.id) {
            None => Some(ProblemKind::UnknownCard),
            Some(_) if !seen.insert(card.id) => Some(ProblemKind::RepeatedCard),
            Some(_) if card.limit_break > MAX_LIMIT_BREAK => Some(ProblemKind::BadLimitBreak),
            Some(max) if card.level < 1 || card.level > max[usize::from(card.limit_break)] => {
                Some(ProblemKind::BadLevel)
            }
            Some(_) => None,
        };
        if let Some(kind) = kind {
            problems.push(Problem { kind, id: card.id });
        }
    }
    let mut seen = HashSet::new();
    for outfit in &collection.outfits {
        let kind = match rules.outfits.get(&outfit.id) {
            None => Some(ProblemKind::UnknownOutfit),
            Some(_) if !seen.insert(outfit.id) => Some(ProblemKind::RepeatedOutfit),
            Some(&start) if outfit.stars < start || outfit.stars > MAX_STARS => {
                Some(ProblemKind::BadStars)
            }
            Some(_) => None,
        };
        if let Some(kind) = kind {
            problems.push(Problem {
                kind,
                id: outfit.id,
            });
        }
    }
    problems
}

/// Keyed hash of a Discord ID: the only name a saved collection has.
fn player_hash(secret: &KeySecret, user: u64) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.expose().as_bytes())
        .expect("HMAC accepts any key length");
    mac.update(format!("deck-planner.collection.v1.{user}").as_bytes());
    mac.finalize()
        .into_bytes()
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Saved Deck Planner collections. Clones share the store.
#[derive(Clone)]
pub struct DeckCollections {
    store: Arc<dyn CollectionStore>,
    secret: KeySecret,
    planner: DeckPlanner,
}

impl fmt::Debug for DeckCollections {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeckCollections").finish_non_exhaustive()
    }
}

impl DeckCollections {
    /// Collections kept in the data service by a hash keyed with `secret`, checked against the
    /// card pool `planner` holds.
    pub fn new(
        store: crate::data_service::DataService,
        secret: KeySecret,
        planner: DeckPlanner,
    ) -> Self {
        Self::with_store(Arc::new(store), secret, planner)
    }

    pub(crate) fn with_store(
        store: Arc<dyn CollectionStore>,
        secret: KeySecret,
        planner: DeckPlanner,
    ) -> Self {
        Self {
            store,
            secret,
            planner,
        }
    }

    /// `GET`, `PUT` and `DELETE` [`COLLECTION_PATH`], for the player signed in with `discord`.
    pub fn router(self, discord: Discord, state: AppState) -> Router {
        self.router_with(Arc::new(discord), Some(state))
    }

    pub(crate) fn router_with(
        self,
        signed_in: Arc<dyn SignedIn>,
        state: Option<AppState>,
    ) -> Router {
        let routes = get(read)
            .put(save)
            .delete(remove)
            .layer(DefaultBodyLimit::max(COLLECTION_MAX_BYTES));
        let routes = match state {
            Some(state) => routes.route_layer(from_fn_with_state(state, limit_requests)),
            None => routes,
        };
        Router::new()
            .route(COLLECTION_PATH, routes)
            .with_state(Routes {
                collections: self,
                signed_in,
            })
    }

    /// Deletes the player's saved collection when they delete their account.
    pub fn account_data(&self) -> Arc<dyn AccountData> {
        Arc::new(Forget {
            store: self.store.clone(),
            secret: self.secret.clone(),
        })
    }
}

#[derive(Clone)]
struct Routes {
    collections: DeckCollections,
    signed_in: Arc<dyn SignedIn>,
}

impl Routes {
    /// The signed-in player's hash, or the error to answer with.
    async fn player(&self, headers: &HeaderMap) -> Result<String, ApiError> {
        match self.signed_in.user(headers).await {
            Ok(Some(user)) => Ok(player_hash(&self.collections.secret, user)),
            Ok(None) => Err(
                ApiError::new(StatusCode::UNAUTHORIZED, "sign in with Discord first")
                    .with_code("signed_out"),
            ),
            Err(reason) => {
                tracing::warn!(reason, "could not check the session for a saved collection");
                Err(unavailable())
            }
        }
    }
}

fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "saved collections can't be reached; try again",
    )
}

fn store_failed(call: &'static str, Unavailable(reason): Unavailable) -> ApiError {
    tracing::error!(call, reason, "saved collection store failed");
    metrics::counter!("deck_collection_errors_total", "call" => call).increment(1);
    unavailable()
}

fn private(response: impl IntoResponse) -> Response {
    let mut response = response.into_response();
    response.headers_mut().insert(CACHE_CONTROL, NO_STORE);
    response
}

async fn read(State(routes): State<Routes>, headers: HeaderMap) -> Result<Response, ApiError> {
    let player = routes.player(&headers).await?;
    let saved = routes
        .collections
        .store
        .get(player)
        .await
        .map_err(|e| store_failed("get", e))?;
    let body = match saved {
        Some(saved) => {
            let collection: Value = serde_json::from_str(&saved.json).map_err(|_| {
                tracing::error!("a saved collection isn't JSON");
                unavailable()
            })?;
            json!({ "collection": collection, "updated_ms": saved.updated_ms })
        }
        None => json!({ "collection": null, "updated_ms": null }),
    };
    Ok(private(Json(body)))
}

async fn save(
    State(routes): State<Routes>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    let player = routes.player(&headers).await?;
    // A JSON content type makes another site's request need a preflight, which it won't pass.
    let is_json = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(';').next() == Some("application/json"));
    if !is_json {
        return Err(ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "send the collection as application/json",
        ));
    }
    let collection: Collection = serde_json::from_slice(&body).map_err(|e| {
        ApiError::bad_request(format!(
            "the body must be {{\"cards\": [...], \"outfits\": [...]}}: {e}"
        ))
    })?;
    let Some(rules) = routes.collections.planner.pool_rules() else {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "the card pool isn't loaded yet; try again",
        )
        .with_code("not_loaded"));
    };
    let problems = problems(&collection, &rules);
    if !problems.is_empty() {
        return Ok(private((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "some entries aren't in the card pool or break its rules",
                "code": "invalid_collection",
                "problems": problems,
            })),
        )));
    }
    let json = serde_json::to_string(&collection).expect("a collection serializes");
    let updated_ms = routes
        .collections
        .store
        .put(player, json)
        .await
        .map_err(|e| store_failed("put", e))?;
    metrics::counter!("deck_collection_saves_total").increment(1);
    Ok(private(Json(json!({ "updated_ms": updated_ms }))))
}

async fn remove(State(routes): State<Routes>, headers: HeaderMap) -> Result<Response, ApiError> {
    let player = routes.player(&headers).await?;
    routes
        .collections
        .store
        .delete(player)
        .await
        .map_err(|e| store_failed("delete", e))?;
    Ok(private(StatusCode::NO_CONTENT))
}

/// Deletes a collection with the account; holds no sign-in, so the Discord app can keep it.
struct Forget {
    store: Arc<dyn CollectionStore>,
    secret: KeySecret,
}

impl fmt::Debug for Forget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeckCollections")
    }
}

impl AccountData for Forget {
    fn forget(
        &self,
        user: u64,
    ) -> Pin<Box<dyn Future<Output = Result<(), uma_stable_match_discord::StoreError>> + Send + '_>>
    {
        Box::pin(async move {
            self.store
                .delete(player_hash(&self.secret, user))
                .await
                .map(|_| ())
                .map_err(|Unavailable(reason)| {
                    uma_stable_match_discord::StoreError::DataService(reason)
                })
        })
    }
}

#[cfg(test)]
mod tests;
