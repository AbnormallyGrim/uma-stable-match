//! The stores with a data service: Redis while it says it doesn't keep the data, and an error when it
//! fails. All values are made up.
//!
//! These need Redis and run only when `REDIS_TEST_URL` is set, for example
//! `REDIS_TEST_URL=redis://127.0.0.1:6379 cargo test`; CI sets it.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, Response};
use axum::routing::post;
use axum::Router;
use http_body_util::{BodyExt, Full};
use prost::Message;
use redis::aio::ConnectionManager;
use tokio::net::TcpListener;
use tonic::transport::server::TcpIncoming;
use uma_stable_match_discord::{
    ClubStore, DiscordData, KeySecret, SessionStore, StoreError, TrainerStore,
};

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

#[derive(Clone, PartialEq, prost::Message)]
struct ClubsResponse {
    #[prost(uint64, repeated, tag = "1")]
    circle_ids: Vec<u64>,
}

/// A pretend data service whose only call lists `taking` as the clubs taking applications,
/// counting how often it's asked.
async fn pretend_taking(taking: Vec<u64>, calls: Arc<AtomicUsize>) -> DiscordData {
    let handler = move || {
        let (taking, calls) = (taking.clone(), calls.clone());
        async move {
            calls.fetch_add(1, Ordering::Relaxed);
            let reply = ClubsResponse { circle_ids: taking }.encode_to_vec();
            let mut framed = vec![0];
            framed.extend(u32::try_from(reply.len()).unwrap().to_be_bytes());
            framed.extend(reply);
            let mut trailers = HeaderMap::new();
            trailers.insert("grpc-status", HeaderValue::from(0));
            let body = Full::new(Bytes::from(framed))
                .with_trailers(async { Some(Ok::<_, std::convert::Infallible>(trailers)) });
            let mut response = Response::new(Body::new(body));
            response
                .headers_mut()
                .insert("content-type", HeaderValue::from_static("application/grpc"));
            response
        }
    };
    let router = Router::new().route("/discord.v1.Discord/ClubsTakingApplications", post(handler));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(
        tonic::transport::Server::builder()
            .add_routes(tonic::service::Routes::from(router))
            .serve_with_incoming(TcpIncoming::from(listener)),
    );
    DiscordData::connect_lazy(&format!("http://{addr}"), TOKEN).unwrap()
}

#[tokio::test]
async fn any_number_of_clubs_is_checked_in_one_call() {
    let calls = Arc::new(AtomicUsize::new(0));
    let data = pretend_taking(vec![930_000_002, 930_000_004, 940_000_000], calls.clone()).await;
    let store = ClubStore::new(None, &secret()).with_data(data);
    let asked: Vec<u64> = (930_000_001..=930_001_234).rev().collect();

    let taking = store.taking_applications_among(&asked).await.unwrap();

    assert_eq!(taking, [930_000_004, 930_000_002]);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert!(store
        .taking_applications_among(&[])
        .await
        .unwrap()
        .is_empty());
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}
