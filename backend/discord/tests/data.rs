//! The stores with a data service: Redis while it says it doesn't keep the data, and an error when it
//! fails. All values are made up.
//!
//! These need Redis and run only when `REDIS_TEST_URL` is set, for example
//! `REDIS_TEST_URL=redis://127.0.0.1:6379 cargo test`; CI sets it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::{HeaderValue, Response};
use axum::Router;
use redis::aio::ConnectionManager;
use tokio::net::TcpListener;
use tonic::transport::server::TcpIncoming;
use uma_stable_match_discord::{DiscordData, KeySecret, SessionStore, StoreError, TrainerStore};

const TOKEN: &str = "made-up-token-made-up-token-0005";

/// A pretend data service answering every call with gRPC status `code`.
async fn pretend(code: u32) -> DiscordData {
    let router = Router::new().fallback(move || async move {
        let mut response = Response::new(axum::body::Body::empty());
        let headers = response.headers_mut();
        headers.insert("content-type", HeaderValue::from_static("application/grpc"));
        headers.insert("grpc-status", HeaderValue::from(code));
        response
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(
        tonic::transport::Server::builder()
            .add_routes(tonic::service::Routes::from(router))
            .serve_with_incoming(TcpIncoming::from(listener)),
    );
    DiscordData::connect_lazy(&format!("http://{addr}"), TOKEN).unwrap()
}

async fn redis() -> Option<ConnectionManager> {
    let Ok(url) = std::env::var("REDIS_TEST_URL") else {
        eprintln!("skipped: set REDIS_TEST_URL to run the Redis tests");
        return None;
    };
    Some(
        ConnectionManager::new(redis::Client::open(url).unwrap())
            .await
            .expect("REDIS_TEST_URL is reachable"),
    )
}

fn secret() -> KeySecret {
    KeySecret::parse("made-up-key-secret-of-32-chars!!").unwrap()
}

/// A Discord ID no other test, or run of the tests, uses.
fn user_id() -> u64 {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    let run = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    run % 1_000_000_000_000 * 1000 + CALLS.fetch_add(1, Ordering::Relaxed)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

const FAILED_PRECONDITION: u32 = 9;
const UNAVAILABLE: u32 = 14;

#[tokio::test]
async fn redis_is_used_while_the_data_service_does_not_keep_the_data() {
    let Some(conn) = redis().await else { return };
    let data = pretend(FAILED_PRECONDITION).await;
    let sessions = SessionStore::new(conn.clone(), secret()).with_data(data.clone());
    let token = format!("made-up-session-{}", user_id());
    sessions.revoke(&token, now() + 60, now()).await.unwrap();
    // A store without the data service sees what was written to Redis.
    let plain = SessionStore::new(conn.clone(), secret());
    assert!(!plain.valid(&token, 1, now()).await.unwrap());

    let trainers = TrainerStore::new(conn, secret()).with_data(data);
    assert!(trainers.linked(user_id()).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_failing_data_service_is_an_error_not_a_fallback() {
    let Some(conn) = redis().await else { return };
    let data = pretend(UNAVAILABLE).await;
    let sessions = SessionStore::new(conn.clone(), secret()).with_data(data);
    let token = format!("made-up-session-{}", user_id());
    let error = sessions
        .revoke(&token, now() + 60, now())
        .await
        .unwrap_err();
    assert!(matches!(error, StoreError::DataService(_)), "{error:?}");
    // Nothing went to Redis instead.
    let plain = SessionStore::new(conn, secret());
    assert!(plain.valid(&token, 1, now()).await.unwrap());
}

#[tokio::test]
async fn an_unreachable_data_service_is_an_error() {
    let Some(conn) = redis().await else { return };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let data = DiscordData::connect_lazy(&format!("http://{addr}"), TOKEN).unwrap();
    let trainers = TrainerStore::new(conn, secret()).with_data(data);
    assert!(trainers.linked(user_id()).await.is_err());
}

#[tokio::test]
async fn without_redis_data_the_service_doesnt_keep_is_an_error() {
    let data = pretend(FAILED_PRECONDITION).await;
    let trainers = TrainerStore::new(None, secret()).with_data(data);
    let error = trainers.linked(user_id()).await.unwrap_err();
    assert!(matches!(error, StoreError::NoRedis), "{error:?}");
}
