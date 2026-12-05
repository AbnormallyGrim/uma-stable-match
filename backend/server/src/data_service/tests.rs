use std::sync::atomic::AtomicUsize;

use tokio::net::TcpListener;
use tonic::transport::server::TcpIncoming;
use tonic::Response;
use uma_stable_match_umamoe_client::{ApiKey, Client, ClientConfig, Priority};
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::proto::serve_server::{Serve, ServeServer};
use super::*;
use crate::details::{ClubDetails, DetailConfig, SharedPool};
use crate::shared::{club_key, KeySecret, RedisUrl, SharedCache};

const TOKEN: &str = "made-up-token-made-up-token-0003";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Answer,
    Unavailable,
    Slow,
    // Answers reads, refuses writes, as a service from before writes would.
    ReadOnly,
}

// A write the pretend service took: the call, the month and the club IDs.
type Write = (&'static str, Option<(i32, u32)>, Vec<u64>);

#[derive(Clone)]
struct Pretend {
    clubs: HashMap<u64, proto::ClubDetails>,
    mode: Mode,
    calls: Arc<AtomicUsize>,
    writes: Arc<std::sync::Mutex<Vec<Write>>>,
}

impl Pretend {
    fn take(&self, write: Write) -> Result<(), Status> {
        match self.mode {
            Mode::ReadOnly => Err(Status::unimplemented("unimplemented")),
            Mode::Unavailable => Err(Status::unavailable("unavailable")),
            Mode::Answer | Mode::Slow => {
                self.writes.lock().unwrap().push(write);
                Ok(())
            }
        }
    }
}

#[tonic::async_trait]
impl Serve for Pretend {
    async fn get_clubs(
        &self,
        request: Request<proto::GetClubsRequest>,
    ) -> Result<tonic::Response<proto::GetClubsResponse>, Status> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let token = request.metadata().get("authorization").cloned();
        assert_eq!(token.unwrap(), format!("Bearer {TOKEN}").as_str());
        match self.mode {
            Mode::Unavailable => return Err(Status::unavailable("unavailable")),
            Mode::Slow => tokio::time::sleep(Duration::from_secs(2)).await,
            Mode::Answer | Mode::ReadOnly => {}
        }
        let clubs = request
            .into_inner()
            .circle_ids
            .iter()
            .filter_map(|id| self.clubs.get(id).cloned())
            .collect();
        Ok(Response::new(proto::GetClubsResponse { clubs }))
    }

    async fn put_clubs(
        &self,
        request: Request<proto::PutClubsRequest>,
    ) -> Result<tonic::Response<proto::PutClubsResponse>, Status> {
        let request = request.into_inner();
        let ids = request
            .clubs
            .iter()
            .filter_map(|c| c.club.as_ref().map(|c| c.circle_id))
            .collect();
        self.take(("put", request.period.map(|p| (p.year, p.month)), ids))?;
        Ok(Response::new(proto::PutClubsResponse {}))
    }

    async fn delete_clubs(
        &self,
        request: Request<proto::DeleteClubsRequest>,
    ) -> Result<tonic::Response<proto::DeleteClubsResponse>, Status> {
        let request = request.into_inner();
        let write = (
            "delete",
            request.period.map(|p| (p.year, p.month)),
            request.circle_ids,
        );
        self.take(write)?;
        Ok(Response::new(proto::DeleteClubsResponse {}))
    }

    async fn add_count(
        &self,
        request: Request<proto::AddCountRequest>,
    ) -> Result<tonic::Response<proto::CountResponse>, Status> {
        let request = request.into_inner();
        assert_eq!(request.name, SEARCHES);
        self.take(("add_count", None, vec![request.by]))?;
        Ok(Response::new(proto::CountResponse { total: 43 }))
    }

    async fn get_count(
        &self,
        request: Request<proto::GetCountRequest>,
    ) -> Result<tonic::Response<proto::CountResponse>, Status> {
        assert_eq!(request.into_inner().name, SEARCHES);
        match self.mode {
            Mode::ReadOnly => Err(Status::unimplemented("unimplemented")),
            Mode::Unavailable => Err(Status::unavailable("unavailable")),
            Mode::Answer | Mode::Slow => Ok(Response::new(proto::CountResponse { total: 42 })),
        }
    }
}

fn proto_club(circle_id: u64, name: &str) -> proto::ClubDetails {
    proto::ClubDetails {
        club: Some(proto::Club {
            circle_id,
            name: name.to_owned(),
            member_count: Some(9),
            monthly_rank: Some(12),
            last_month_rank: None,
            join_style: proto::JoinStyle::Approval.into(),
            policy: Some(3),
            club_rank: Some(9),
            comment: Some("made up".to_owned()),
            members: (1..=9)
                .map(|i| proto::Member {
                    viewer_id: 7000 + i,
                    year: Some(2026),
                    month: Some(3),
                    daily_fans: (0..4)
                        .map(|day| 100_000_000 + 100 * i as i64 * day)
                        .collect(),
                    prior: None,
                    name: Some(format!("Trainer {i}")),
                })
                .collect(),
        }),
        last_updated: Some(1_770_000_000),
        due_ms: Some((utc_now() + chrono::TimeDelta::hours(1)).timestamp_millis()),
    }
}

// Starts a pretend data service with `clubs`, returning a client for it and its call count.
async fn pretend(clubs: &[(u64, &str)], mode: Mode) -> (DataService, Arc<AtomicUsize>) {
    let (data, calls, _) = pretend_writes(clubs, mode).await;
    (data, calls)
}

// As `pretend`, also returning the writes it takes.
async fn pretend_writes(
    clubs: &[(u64, &str)],
    mode: Mode,
) -> (
    DataService,
    Arc<AtomicUsize>,
    Arc<std::sync::Mutex<Vec<Write>>>,
) {
    let calls = Arc::new(AtomicUsize::new(0));
    let writes = Arc::default();
    let service = Pretend {
        writes: Arc::clone(&writes),
        clubs: clubs
            .iter()
            .map(|&(id, name)| (id, proto_club(id, name)))
            .collect(),
        mode,
        calls: calls.clone(),
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(
        tonic::transport::Server::builder()
            .add_service(ServeServer::new(service))
            .serve_with_incoming(TcpIncoming::from(listener)),
    );
    (client(&format!("http://{addr}")), calls, writes)
}

fn client(url: &str) -> DataService {
    let config = DataServiceConfig {
        url: DataServiceUrl::parse(url).unwrap(),
        token: DataServiceToken::parse(TOKEN).unwrap(),
    };
    DataService::with_timeout(&config, Duration::from_millis(300)).unwrap()
}

// A pretend uma.moe that answers every club, so a fallback all the way to the source shows.
async fn umamoe(expected_calls: u64) -> (MockServer, Client) {
    let server = MockServer::start().await;
    let members: Vec<_> = (1..=9)
        .map(|i| serde_json::json!({ "viewer_id": 8000 + i, "year": 2026, "month": 3, "daily_fans": [100, 200] }))
        .collect();
    Mock::given(path("/api/v4/circles"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "circle": { "circle_id": 900_000_999, "name": "From uma.moe", "member_count": 9 },
            "members": members
        })))
        .expect(expected_calls)
        .mount(&server)
        .await;
    let client = Client::new(ClientConfig {
        base_url: server.uri(),
        min_interval: Duration::ZERO,
        ..ClientConfig::new(ApiKey::new("test-key"))
    })
    .unwrap();
    (server, client)
}

fn details(source: &Client, shared: SharedCache) -> ClubDetails {
    ClubDetails::with_shared(
        source,
        SharedPool::default(),
        DetailConfig::default(),
        shared,
    )
}

#[test]
fn settings_parse() {
    assert!(DataServiceUrl::parse("http://127.0.0.1:50051").is_some());
    assert!(DataServiceUrl::parse("https://data.internal:50051").is_some());
    for bad in ["", "http://", "127.0.0.1:50051", "redis://localhost"] {
        assert!(DataServiceUrl::parse(bad).is_none(), "{bad}");
    }
    assert!(DataServiceToken::parse("short").is_none());
    let token = DataServiceToken::parse(TOKEN).unwrap();
    assert!(!format!("{token:?}").contains(TOKEN));
}

#[test]
fn clubs_convert_back_whole() {
    let stored = stored_club(proto_club(900_000_101, "Made-up Club")).unwrap();
    assert_eq!(stored.last_updated, Some(1_770_000_000));
    let club = stored.club;
    assert_eq!(
        (club.circle_id, club.name.as_str()),
        (900_000_101, "Made-up Club")
    );
    assert_eq!(club.member_count, Some(9));
    assert_eq!(club.monthly_rank, Some(12));
    assert_eq!(club.join_style, Some(JoinStyle::Approval));
    assert_eq!((club.policy, club.club_rank), (Some(3), Some(9)));
    assert_eq!(club.comment.as_deref(), Some("made up"));
    assert_eq!(club.members.len(), 9);
    assert_eq!(club.members[0].viewer_id, 7001);
    assert_eq!(club.members[0].name.as_deref(), Some("Trainer 1"));
    assert_eq!(club.members[0].daily_fans.len(), 4);

    let mut odd = proto_club(900_000_102, "Odd");
    let inner = odd.club.as_mut().unwrap();
    inner.join_style = proto::JoinStyle::Unspecified.into();
    inner.club_rank = Some(300);
    let club = stored_club(odd).unwrap().club;
    assert_eq!((club.join_style, club.club_rank), (None, None));
    assert!(stored_club(proto::ClubDetails::default()).is_none());
}

#[tokio::test]
async fn clubs_come_from_the_data_service_first() {
    let (data, calls) = pretend(&[(900_000_101, "From the data service")], Mode::Answer).await;
    let (_umamoe, source) = umamoe(0).await;
    let details = details(&source, SharedCache::none()).with_data_service(data);
    let club = details
        .get(900_000_101, Priority::Interactive)
        .await
        .unwrap();
    assert_eq!(club.name, "From the data service");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_club_it_doesnt_have_falls_back() {
    let (data, _) = pretend(&[], Mode::Answer).await;
    let (_umamoe, source) = umamoe(1).await;
    let details = details(&source, SharedCache::none()).with_data_service(data);
    let club = details
        .get(900_000_999, Priority::Interactive)
        .await
        .unwrap();
    assert_eq!(club.name, "From uma.moe");
}

#[tokio::test]
async fn an_unavailable_service_falls_back_and_is_skipped_for_a_while() {
    let (data, calls) = pretend(&[(900_000_101, "Unused")], Mode::Unavailable).await;
    let (_umamoe, source) = umamoe(2).await;
    let details = details(&source, SharedCache::none()).with_data_service(data);
    details
        .get(900_000_101, Priority::Interactive)
        .await
        .unwrap();
    details
        .get(900_000_102, Priority::Interactive)
        .await
        .unwrap();
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "skipped after the first failure"
    );
}

#[tokio::test]
async fn a_slow_or_missing_service_falls_back() {
    let (slow, _) = pretend(&[(900_000_101, "Too late")], Mode::Slow).await;
    // Nothing listens on port 1.
    let missing = client("http://127.0.0.1:1");
    for data in [slow, missing] {
        let (_umamoe, source) = umamoe(1).await;
        let details = details(&source, SharedCache::none()).with_data_service(data);
        let started = std::time::Instant::now();
        let club = details
            .get(900_000_101, Priority::Interactive)
            .await
            .unwrap();
        assert_eq!(club.name, "From uma.moe");
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}

#[tokio::test]
async fn batches_take_what_the_service_has() {
    let (data, _) = pretend(&[(900_000_101, "From the data service")], Mode::Answer).await;
    let (_umamoe, source) = umamoe(0).await;
    let details = details(&source, SharedCache::none()).with_data_service(data);
    let clubs = details.load_shared(&[900_000_101, 900_000_102]).await;
    let names: Vec<_> = clubs.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["From the data service"]);
}

// Needs Redis: runs only when `REDIS_TEST_URL` is set, as in `tests/redis.rs`.
#[tokio::test]
async fn batches_read_the_rest_from_redis() {
    let Some(url) = std::env::var("REDIS_TEST_URL")
        .ok()
        .and_then(|url| RedisUrl::parse(&url))
    else {
        eprintln!("skipped: set REDIS_TEST_URL to run the Redis tests");
        return;
    };
    let secret = KeySecret::parse("made-up-secret-made-up-secret-0003").unwrap();
    let shared = SharedCache::connect(&url, secret).await.unwrap();
    let in_data = fastrand::u64(100_000_000_000..900_000_000_000);
    let in_redis = in_data + 1;
    let stored = stored_club(proto_club(in_redis, "From Redis")).unwrap();
    shared
        .set(&club_key(in_redis, None), &stored, Duration::from_secs(60))
        .await;
    let (data, _) = pretend(&[(in_data, "From the data service")], Mode::Answer).await;
    let (_umamoe, source) = umamoe(0).await;
    let details = details(&source, shared.clone()).with_data_service(data);
    let clubs = details.load_shared(&[in_data, in_redis]).await;
    let names: Vec<_> = clubs.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["From the data service", "From Redis"]);
    shared.delete(&club_key(in_redis, None)).await;
}

#[test]
fn clubs_convert_there_and_back_whole() {
    let stored = stored_club(proto_club(900_000_103, "Round trip")).unwrap();
    let back = stored_club(club_details(stored.clone())).unwrap();
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        serde_json::to_value(&stored).unwrap()
    );
}

#[test]
fn a_club_expires_a_day_after_its_due() {
    let mut stored = stored_club(proto_club(900_000_104, "Due")).unwrap();
    stored.due_ms = Some(1_000);
    assert_eq!(stored.expires_ms(), Some(1_000 + 24 * 60 * 60 * 1000));
    stored.due_ms = None;
    assert_eq!(stored.expires_ms(), None);
}

#[tokio::test]
async fn a_club_fetched_from_umamoe_is_sent_to_the_data_service() {
    let (data, _, writes) = pretend_writes(&[], Mode::Answer).await;
    let (_umamoe, source) = umamoe(1).await;
    let details = details(&source, SharedCache::none()).with_data_service(data);
    let club = details
        .get(900_000_999, Priority::Interactive)
        .await
        .unwrap();
    assert_eq!(club.name, "From uma.moe");
    assert_eq!(
        *writes.lock().unwrap(),
        vec![("put", None, vec![900_000_999])]
    );
}

#[tokio::test]
async fn a_forgotten_club_is_dropped_from_the_data_service() {
    let (data, _, writes) = pretend_writes(&[], Mode::Answer).await;
    let (_umamoe, source) = umamoe(0).await;
    let details = details(&source, SharedCache::none()).with_data_service(data);
    details.forget(900_000_105).await;
    assert_eq!(
        *writes.lock().unwrap(),
        vec![("delete", None, vec![900_000_105])]
    );
}

#[tokio::test]
async fn a_refused_write_leaves_reads_alone() {
    let (data, calls, writes) =
        pretend_writes(&[(900_000_106, "Still read")], Mode::ReadOnly).await;
    let stored = stored_club(proto_club(900_000_107, "Refused")).unwrap();
    data.put_clubs(None, &[stored]).await;
    assert!(writes.lock().unwrap().is_empty());
    let found = data.clubs(&[900_000_106], None).await.unwrap();
    assert_eq!(found[&900_000_106].club.name, "Still read");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn searches_are_counted_and_read_from_the_data_service() {
    let (data, _, writes) = pretend_writes(&[], Mode::Answer).await;
    data.add_count(SEARCHES, 1).await;
    assert_eq!(*writes.lock().unwrap(), vec![("add_count", None, vec![1])]);
    assert_eq!(data.count(SEARCHES).await, Some(42));
}

#[tokio::test]
async fn a_total_it_cant_give_leaves_club_reads_alone() {
    for mode in [Mode::ReadOnly, Mode::Unavailable] {
        let (data, calls) = pretend(&[(900_000_108, "Still read")], mode).await;
        assert_eq!(data.count(SEARCHES).await, None);
        if mode == Mode::ReadOnly {
            let found = data.clubs(&[900_000_108], None).await.unwrap();
            assert_eq!(found[&900_000_108].club.name, "Still read");
            assert_eq!(calls.load(Ordering::SeqCst), 1);
        }
    }
}
