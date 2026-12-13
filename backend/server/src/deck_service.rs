//! Deck requests (contract 2): a player's setup and the CM list, passed on to the Deck Planner
//! service. See the README's Deck requests section.

use std::fmt;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{Map, Value};

use crate::api_error::ApiError;
use crate::app::AppState;
use crate::human::require_human;
use crate::limits::limit_requests;

/// Where the web app asks for a deck.
pub const DECK_PATH: &str = "/api/v1/deck";

/// Where the web app reads the CMs a deck can aim at.
pub const CMS_PATH: &str = "/api/v1/cms";

/// Largest deck request body, in bytes.
pub const DECK_MAX_BYTES: usize = 256 * 1024;

/// How long a deck request may take: under the server's 30-second limit.
const DECK_TIMEOUT: Duration = Duration::from_secs(25);
const CMS_TIMEOUT: Duration = Duration::from_secs(10);
const MIN_TOKEN_LEN: usize = 32;
const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");
// Only the visitor's browser keeps it: the route needs a human check token.
const CMS_CACHE: HeaderValue = HeaderValue::from_static("private, max-age=300");
const JSON: HeaderValue = HeaderValue::from_static("application/json");

/// Base URL deck requests are sent to, such as `http://127.0.0.1:8080`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckServiceUrl(String);

impl DeckServiceUrl {
    /// The URL without a trailing `/`, or `None` without an `http://` or `https://` scheme and a
    /// host.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim_end_matches('/');
        let rest = value
            .strip_prefix("http://")
            .or_else(|| value.strip_prefix("https://"))?;
        let valid = !rest.is_empty() && reqwest::Url::parse(value).is_ok_and(|u| u.has_host());
        valid.then(|| Self(value.to_owned()))
    }
}

/// Token this server sends with each deck request. `Debug` output hides it.
#[derive(Clone, PartialEq, Eq)]
pub struct DeckServiceToken(String);

impl DeckServiceToken {
    /// The token, or `None` if it's shorter than 32 characters.
    pub fn parse(value: &str) -> Option<Self> {
        (value.chars().count() >= MIN_TOKEN_LEN).then(|| Self(value.to_owned()))
    }
}

impl fmt::Debug for DeckServiceToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeckServiceToken(<redacted>)")
    }
}

/// Where deck requests go, from `DECK_PLANNER_URL` and `DECK_PLANNER_TOKEN`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckServiceConfig {
    /// Base URL requests are sent to.
    pub url: DeckServiceUrl,
    /// The token it checks.
    pub token: DeckServiceToken,
}

/// Passes deck requests and the CM list on to `DECK_PLANNER_URL`. Clones share one client.
#[derive(Debug, Clone)]
pub struct DeckService {
    client: reqwest::Client,
    config: DeckServiceConfig,
}

impl DeckService {
    /// A client for `config`.
    pub fn new(config: DeckServiceConfig) -> Self {
        let client = reqwest::Client::builder()
            .build()
            .expect("the HTTP client builds with default settings");
        Self { client, config }
    }

    /// `POST /api/v1/deck` and `GET /api/v1/cms`, each rate limited and behind the human check.
    pub fn router(self, state: AppState) -> Router {
        Router::new()
            .route(
                DECK_PATH,
                post(deck)
                    .route_layer(from_fn_with_state(state.clone(), require_human))
                    .route_layer(from_fn_with_state(state.clone(), limit_requests))
                    .layer(DefaultBodyLimit::max(DECK_MAX_BYTES)),
            )
            .route(
                CMS_PATH,
                get(cms)
                    .route_layer(from_fn_with_state(state.clone(), require_human))
                    .route_layer(from_fn_with_state(state, limit_requests)),
            )
            .with_state(self)
    }

    async fn send(
        &self,
        request: reqwest::RequestBuilder,
        timeout: Duration,
        route: &'static str,
    ) -> Result<(StatusCode, Bytes), ApiError> {
        let sent = request
            .bearer_auth(&self.config.token.0)
            .timeout(timeout)
            .send()
            .await;
        let answer = match sent {
            Ok(response) => {
                let status = response.status();
                response.bytes().await.map(|body| (status, body))
            }
            Err(error) => Err(error),
        };
        answer.map_err(|error| {
            tracing::error!(
                route,
                timed_out = error.is_timeout(),
                "could not reach DECK_PLANNER_URL"
            );
            if error.is_timeout() {
                ApiError::new(
                    StatusCode::GATEWAY_TIMEOUT,
                    "the Deck Planner took too long to answer; try again",
                )
                .with_code("deck_planner_timeout")
            } else {
                unavailable()
            }
        })
    }
}

fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::BAD_GATEWAY,
        "the Deck Planner is unavailable; try again later",
    )
    .with_code("deck_planner_unavailable")
}

/// What to make of a status `DECK_PLANNER_URL` answered with, other than 200 and the deck's 422.
fn not_answered(status: StatusCode, route: &'static str) -> ApiError {
    if status == StatusCode::SERVICE_UNAVAILABLE {
        return ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "the Deck Planner isn't ready yet; try again later",
        )
        .with_code("deck_planner_not_ready");
    }
    // 401 or 404 here means the token or URL is wrong, which the player can't fix.
    tracing::error!(
        route,
        status = status.as_u16(),
        "DECK_PLANNER_URL answered with an error"
    );
    unavailable()
}

fn json(status: StatusCode, cache: HeaderValue, body: Bytes) -> Response {
    (status, [(CONTENT_TYPE, JSON), (CACHE_CONTROL, cache)], body).into_response()
}

// The setup is passed on as it came, and never logged or kept: it holds the player's parents.
async fn deck(State(service): State<DeckService>, body: Bytes) -> Result<Response, ApiError> {
    if serde_json::from_slice::<Map<String, Value>>(&body).is_err() {
        return Err(ApiError::bad_request("the body must be a JSON object"));
    }
    let url = format!("{}/deck", service.config.url.0);
    let request = service
        .client
        .post(url)
        .header(CONTENT_TYPE, JSON)
        .body(body);
    match service.send(request, DECK_TIMEOUT, "deck").await? {
        (status @ (StatusCode::OK | StatusCode::UNPROCESSABLE_ENTITY), body) => {
            Ok(json(status, NO_STORE, body))
        }
        (status, _) => Err(not_answered(status, "deck")),
    }
}

async fn cms(State(service): State<DeckService>) -> Result<Response, ApiError> {
    let url = format!("{}/cms", service.config.url.0);
    let request = service.client.get(url);
    match service.send(request, CMS_TIMEOUT, "cms").await? {
        (StatusCode::OK, body) => Ok(json(StatusCode::OK, CMS_CACHE, body)),
        (status, _) => Err(not_answered(status, "cms")),
    }
}

#[cfg(test)]
mod tests;
