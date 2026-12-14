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
use crate::scanner::ScanConfig;
use crate::shared::{club_key, KeySecret, RedisUrl, ScanKeys, ScanTurn, SharedCache};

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

type Shared<K, V> = Arc<std::sync::Mutex<HashMap<K, V>>>;

#[derive(Clone)]
struct Pretend {
    clubs: HashMap<u64, proto::ClubDetails>,
    mode: Mode,
    calls: Arc<AtomicUsize>,
    writes: Arc<std::sync::Mutex<Vec<Write>>>,
    // Medians and priors by (call kind, month, ID), and paces by (trainer, month).
    numbers: Shared<(&'static str, String, u64), f64>,
    paces: Shared<(String, Option<(i32, u32)>), proto::Pace>,
    // The Deck Planner's card pool and tier list.
    deck_planner: Arc<std::sync::Mutex<[Option<proto::DeckPlannerPart>; 2]>>,
    // Saved collections by player hash.
    collections: Shared<String, String>,
}

impl Pretend {
    fn get_numbers(
        &self,
        kind: &'static str,
        request: proto::GetNumbersRequest,
    ) -> Result<Response<proto::NumbersResponse>, Status> {
        if self.mode == Mode::Unavailable {
            return Err(Status::unavailable("unavailable"));
        }
        let numbers = self.numbers.lock().unwrap();
        let mut values: Vec<_> = numbers
            .iter()
            .filter(|((k, month, id), _)| {
                *k == kind
                    && *month == request.month
                    && (request.ids.is_empty() || request.ids.contains(id))
            })
            .map(|((_, _, id), value)| proto::IdNumber {
                id: *id,
                value: *value,
            })
            .collect();
        values.sort_by_key(|number| number.id);
        Ok(Response::new(proto::NumbersResponse { values }))
    }

    fn put_numbers(
        &self,
        kind: &'static str,
        request: proto::PutNumbersRequest,
    ) -> Result<Response<proto::PutNumbersResponse>, Status> {
        let ids = request.values.iter().map(|number| number.id).collect();
        self.take((kind, None, ids))?;
        let mut numbers = self.numbers.lock().unwrap();
        for number in request.values {
            numbers.insert((kind, request.month.clone(), number.id), number.value);
        }
        Ok(Response::new(proto::PutNumbersResponse {}))
    }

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

    async fn get_medians(
        &self,
        request: Request<proto::GetNumbersRequest>,
    ) -> Result<Response<proto::NumbersResponse>, Status> {
        self.get_numbers("medians", request.into_inner())
    }

    async fn put_medians(
        &self,
        request: Request<proto::PutNumbersRequest>,
    ) -> Result<Response<proto::PutNumbersResponse>, Status> {
        self.put_numbers("medians", request.into_inner())
    }

    async fn get_priors(
        &self,
        request: Request<proto::GetNumbersRequest>,
    ) -> Result<Response<proto::NumbersResponse>, Status> {
        self.get_numbers("priors", request.into_inner())
    }

    async fn put_priors(
        &self,
        request: Request<proto::PutNumbersRequest>,
    ) -> Result<Response<proto::PutNumbersResponse>, Status> {
        self.put_numbers("priors", request.into_inner())
    }

    async fn get_pace(
        &self,
        request: Request<proto::GetPaceRequest>,
    ) -> Result<Response<proto::GetPaceResponse>, Status> {
        if self.mode == Mode::Unavailable {
            return Err(Status::unavailable("unavailable"));
        }
        let request = request.into_inner();
        let key = (request.trainer, request.period.map(|p| (p.year, p.month)));
        let pace = self.paces.lock().unwrap().get(&key).cloned();
        Ok(Response::new(proto::GetPaceResponse { pace }))
    }

    async fn put_pace(
        &self,
        request: Request<proto::PutPaceRequest>,
    ) -> Result<Response<proto::PutPaceResponse>, Status> {
        let request = request.into_inner();
        let period = request.period.map(|p| (p.year, p.month));
        self.take(("put_pace", period, vec![]))?;
        self.paces
            .lock()
            .unwrap()
            .insert((request.trainer, period), request.pace.unwrap_or_default());
        Ok(Response::new(proto::PutPaceResponse {}))
    }

    async fn get_scan_turn(
        &self,
        request: Request<proto::ScanRequest>,
    ) -> Result<Response<proto::ScanTurnResponse>, Status> {
        self.scan(request)?;
        Ok(Response::new(proto::ScanTurnResponse {
            turn: Some(proto::scan_turn_response::Turn::Fresh(proto::ScanFresh {
                id: "made-up-scan".to_owned(),
                remaining_ms: 60_000,
            })),
        }))
    }

    async fn get_scan_in_progress(
        &self,
        request: Request<proto::ScanRequest>,
    ) -> Result<Response<proto::ScanInProgressResponse>, Status> {
        self.scan(request)?;
        Ok(Response::new(proto::ScanInProgressResponse {
            listing: Some(proto::ScanListing {
                listed_at_ms: 1_770_000_000_000,
                started_at_ms: 0,
                clubs: vec![listed_club()],
            }),
        }))
    }

    async fn get_published_scan(
        &self,
        request: Request<proto::ScanRequest>,
    ) -> Result<Response<proto::PublishedScanResponse>, Status> {
        self.scan(request)?;
        Ok(Response::new(proto::PublishedScanResponse {
            outcome: Some(proto::published_scan_response::Outcome::Clubs(
                proto::ListedClubs {
                    clubs: vec![listed_club()],
                },
            )),
        }))
    }

    async fn publish_deck_planner(
        &self,
        request: Request<proto::PublishDeckPlannerRequest>,
    ) -> Result<Response<proto::PublishDeckPlannerResponse>, Status> {
        if self.mode == Mode::Unavailable {
            return Err(Status::unavailable("unavailable"));
        }
        let request = request.into_inner();
        let mut kept = self.deck_planner.lock().unwrap();
        let new = [request.card_pool, request.tier_list];
        let names = ["card_pool", "tier_list"];
        let mut changed = [false; 2];
        for i in 0..2 {
            match (&kept[i], &new[i]) {
                (Some(old), Some(new)) if old.version == new.version && old.json != new.json => {
                    return Err(Status::already_exists(format!(
                        "{} version is kept with different JSON",
                        names[i]
                    )));
                }
                (Some(old), Some(new)) if old == new => {}
                _ => changed[i] = true,
            }
        }
        *kept = new;
        Ok(Response::new(proto::PublishDeckPlannerResponse {
            card_pool_changed: changed[0],
            tier_list_changed: changed[1],
        }))
    }

    async fn get_deck_planner(
        &self,
        _: Request<proto::GetDeckPlannerRequest>,
    ) -> Result<Response<proto::DeckPlannerResponse>, Status> {
        if self.mode == Mode::Unavailable {
            return Err(Status::unavailable("unavailable"));
        }
        let [card_pool, tier_list] = self.deck_planner.lock().unwrap().clone();
        Ok(Response::new(proto::DeckPlannerResponse {
            card_pool,
            tier_list,
        }))
    }

    async fn get_deck_collection(
        &self,
        request: Request<proto::DeckCollectionRequest>,
    ) -> Result<Response<proto::DeckCollectionResponse>, Status> {
        if self.mode == Mode::Unavailable {
            return Err(Status::unavailable("unavailable"));
        }
        let json = self
            .collections
            .lock()
            .unwrap()
            .get(&request.into_inner().player)
            .cloned();
        Ok(Response::new(proto::DeckCollectionResponse {
            updated_ms: if json.is_some() { SAVED_MS } else { 0 },
            json,
        }))
    }

    async fn put_deck_collection(
        &self,
        request: Request<proto::PutDeckCollectionRequest>,
    ) -> Result<Response<proto::PutDeckCollectionResponse>, Status> {
        if self.mode == Mode::Unavailable {
            return Err(Status::unavailable("unavailable"));
        }
        let request = request.into_inner();
        self.collections
            .lock()
            .unwrap()
            .insert(request.player, request.json);
        Ok(Response::new(proto::PutDeckCollectionResponse {
            updated_ms: SAVED_MS,
        }))
    }

    async fn delete_deck_collection(
        &self,
        request: Request<proto::DeckCollectionRequest>,
    ) -> Result<Response<proto::DeleteDeckCollectionResponse>, Status> {
        if self.mode == Mode::Unavailable {
            return Err(Status::unavailable("unavailable"));
        }
        let deleted = self
            .collections
            .lock()
            .unwrap()
            .remove(&request.into_inner().player)
            .is_some();
        Ok(Response::new(proto::DeleteDeckCollectionResponse {
            deleted,
        }))
    }
}

// When the pretend service says a collection was saved.
const SAVED_MS: i64 = 1_700_000_000_000;

impl Pretend {
    // Refuses a scan window other than the default one, and answers nothing while unavailable.
    fn scan(&self, request: Request<proto::ScanRequest>) -> Result<(), Status> {
        if self.mode == Mode::Unavailable {
            return Err(Status::unavailable("unavailable"));
        }
        let expected = ScanKeys::new(&ScanConfig::default());
        if request.into_inner().scan != expected.name() {
            return Err(Status::invalid_argument("invalid_argument"));
        }
        Ok(())
    }
}

fn listed_club() -> proto::ListedClub {
    proto::ListedClub {
        circle_id: 4321,
        name: "Made-up club".to_owned(),
        member_count: Some(29),
        join_style: Some(1),
        monthly_rank: Some(7),
        archived: Some(false),
        ..proto::ListedClub::default()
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
        numbers: Arc::default(),
        paces: Arc::default(),
        deck_planner: Arc::default(),
        collections: Arc::default(),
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

#[tokio::test]
async fn medians_and_priors_go_to_the_data_service_once_it_keeps_club_data() {
    let (data, _, writes) = pretend_writes(&[], Mode::Answer).await;
    let shared = SharedCache::none().with_club_tables(data);
    let keep = Duration::from_secs(60);
    shared
        .store_medians("2026-12", &[(1, 2.5), (2, 3.5)], keep)
        .await;
    shared.store_priors("2026-12", &[(9, 0.75)], keep).await;
    assert_eq!(
        shared.medians_of("2026-12", &[2, 3]).await,
        [Some(3.5), None]
    );
    let mut all = shared.medians("2026-12").await;
    all.sort_by_key(|(id, _)| *id);
    assert_eq!(all, [(1, 2.5), (2, 3.5)]);
    assert_eq!(shared.priors("2026-12", &[9]).await, [Some(0.75)]);
    assert!(shared.priors("2026-11", &[9]).await == [None]);
    assert_eq!(writes.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn without_an_answer_club_data_falls_back() {
    let (data, _) = pretend(&[], Mode::Unavailable).await;
    let shared = SharedCache::none().with_club_tables(data);
    // No Redis here, so the fallback finds nothing, rather than failing.
    assert_eq!(shared.medians_of("2026-12", &[1]).await, [None]);
    assert!(shared.medians("2026-12").await.is_empty());
}

// Needs Redis: runs only when `REDIS_TEST_URL` is set, as in `tests/redis.rs`.
#[tokio::test]
async fn with_club_tables_redis_is_neither_read_nor_written_while_the_service_answers() {
    let Some(url) = std::env::var("REDIS_TEST_URL")
        .ok()
        .and_then(|url| RedisUrl::parse(&url))
    else {
        eprintln!("skipped: set REDIS_TEST_URL to run the Redis tests");
        return;
    };
    let secret = KeySecret::parse("made-up-secret-made-up-secret-0003").unwrap();
    let redis = SharedCache::connect(&url, secret).await.unwrap();
    let only_in_redis = fastrand::u64(100_000_000_000..900_000_000_000);
    let stored = stored_club(proto_club(only_in_redis, "From Redis")).unwrap();
    redis
        .set(
            &club_key(only_in_redis, None),
            &stored,
            Duration::from_secs(60),
        )
        .await;
    let (data, _, writes) = pretend_writes(&[], Mode::Answer).await;
    let shared = redis.clone().with_club_tables(data.clone());
    let (_umamoe, source) = umamoe(1).await;
    let details = details(&source, shared).with_data_service(data);
    // The data service doesn't have it, so it's fetched, not read from Redis, and stored there
    // rather than in Redis.
    let club = details
        .get(only_in_redis, Priority::Interactive)
        .await
        .unwrap();
    assert_eq!(club.name, "From uma.moe");
    assert!(writes
        .lock()
        .unwrap()
        .iter()
        .any(|(call, _, _)| *call == "put"));
    let in_redis = redis
        .get::<StoredClub>(&club_key(only_in_redis, None))
        .await
        .unwrap();
    assert_eq!(in_redis.club.name, "From Redis");
    redis.delete(&club_key(only_in_redis, None)).await;
}

#[tokio::test]
async fn scans_come_from_the_data_service_once_it_keeps_them() {
    let (data, _) = pretend(&[], Mode::Answer).await;
    let shared = SharedCache::none().with_scan_tables(data);
    let config = ScanConfig::default();
    match shared.scan_turn(&config).await {
        ScanTurn::Fresh { id, remaining } => {
            assert_eq!(id, "made-up-scan");
            assert_eq!(remaining, Duration::from_secs(60));
        }
        _ => panic!("expected a current scan"),
    }
    let published = shared.published_scan(&config).await.unwrap();
    let rows = published.outcome.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].circle_id, 4321);
    assert_eq!(rows[0].member_count, Some(29));
    let progress = shared.scan_in_progress(&config).await.unwrap();
    assert_eq!(progress.listed_at_ms, 1_770_000_000_000);
    assert_eq!(progress.rows[0].name, "Made-up club");
}

#[tokio::test]
async fn without_an_answer_scans_fall_back() {
    let (data, _) = pretend(&[], Mode::Unavailable).await;
    let shared = SharedCache::none().with_scan_tables(data);
    let config = ScanConfig::default();
    // No Redis here, so the fallback has nothing, rather than failing.
    assert!(matches!(
        shared.scan_turn(&config).await,
        ScanTurn::Unavailable
    ));
    assert!(shared.published_scan(&config).await.is_none());
    assert!(shared.scan_in_progress(&config).await.is_none());
}

fn deck_part(version: &str, json: &str) -> Published {
    Published {
        version: version.to_owned(),
        body: json.as_bytes().to_vec().into(),
    }
}

#[tokio::test]
async fn publishes_and_reads_the_deck_planner_parts() {
    let (service, _, _) = pretend_writes(&[], Mode::Answer).await;
    assert_eq!(
        PublishedStore::latest(&service).await.unwrap(),
        [None, None]
    );
    let parts = [deck_part("1", r#"{"a":1}"#), deck_part("1-1", r#"{"b":1}"#)];
    let changed = service.publish(parts.clone()).await.unwrap();
    assert_eq!(changed, [true, true]);
    assert_eq!(
        service.publish(parts.clone()).await.unwrap(),
        [false, false]
    );
    assert_eq!(
        PublishedStore::latest(&service).await.unwrap(),
        parts.map(Some)
    );
}

#[tokio::test]
async fn a_reused_deck_planner_version_names_its_part() {
    let (service, _, _) = pretend_writes(&[], Mode::Answer).await;
    let parts = [deck_part("1", r#"{"a":1}"#), deck_part("1-1", r#"{"b":1}"#)];
    service.publish(parts).await.unwrap();
    let reused = [deck_part("2", r#"{"a":2}"#), deck_part("1-1", r#"{"b":2}"#)];
    let error = service.publish(reused).await.unwrap_err();
    assert!(matches!(error, StoreError::VersionReused(Part::TierList)));
}

#[tokio::test]
async fn deck_planner_calls_report_an_unavailable_service() {
    let (service, _, _) = pretend_writes(&[], Mode::Unavailable).await;
    let parts = [deck_part("1", "{}"), deck_part("1", "{}")];
    assert!(matches!(
        service.publish(parts).await.unwrap_err(),
        StoreError::Unavailable(_)
    ));
    assert!(matches!(
        PublishedStore::latest(&service).await.unwrap_err(),
        StoreError::Unavailable(_)
    ));
}

#[tokio::test]
async fn saves_reads_and_deletes_a_collection() {
    let (service, _, _) = pretend_writes(&[], Mode::Answer).await;
    let player = "0123456789abcdef0123456789abcdef".to_owned();
    assert_eq!(
        CollectionStore::get(&service, player.clone())
            .await
            .unwrap(),
        None
    );
    let json = r#"{"cards":[],"outfits":[]}"#.to_owned();
    let saved = CollectionStore::put(&service, player.clone(), json.clone())
        .await
        .unwrap();
    assert_eq!(saved, SAVED_MS);
    assert_eq!(
        CollectionStore::get(&service, player.clone())
            .await
            .unwrap(),
        Some(Saved {
            json,
            updated_ms: SAVED_MS
        })
    );
    assert!(CollectionStore::delete(&service, player.clone())
        .await
        .unwrap());
    assert!(!CollectionStore::delete(&service, player.clone())
        .await
        .unwrap());
    assert_eq!(CollectionStore::get(&service, player).await.unwrap(), None);
}

#[tokio::test]
async fn collection_calls_report_an_unavailable_service() {
    let (service, _, _) = pretend_writes(&[], Mode::Unavailable).await;
    let player = "0123456789abcdef0123456789abcdef".to_owned();
    assert!(CollectionStore::get(&service, player.clone())
        .await
        .is_err());
    assert!(CollectionStore::put(&service, player.clone(), "{}".into())
        .await
        .is_err());
    assert!(CollectionStore::delete(&service, player).await.is_err());
}
