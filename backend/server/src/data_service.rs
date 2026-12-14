//! Optional client for the data service, asked for clubs before Redis, and sent every
//! club the site writes to Redis.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tonic::metadata::MetadataValue;
use tonic::service::interceptor::InterceptedService;
use tonic::transport::{Channel, Endpoint};
use tonic::{Request, Status};
use uma_stable_match_scoring::{Club, JoinStyle, MemberSnapshot};
use uma_stable_match_umamoe_client::Circle;

use crate::deck_collection::{CollectionStore, Saved, Unavailable};
use crate::deck_planner::{Part, Published, PublishedStore, StoreError};
use crate::details::StoredClub;
use crate::pool::Period;
use crate::shared::{PublishedScan, ScanInProgress};
use crate::timing::utc_now;

/// gRPC code generated from `proto/serve.proto`.
#[allow(missing_docs, dead_code, clippy::all, clippy::pedantic)]
pub(crate) mod proto {
    tonic::include_proto!("serve.v1");
}

use proto::serve_client::ServeClient;

const MIN_TOKEN_LEN: usize = 32;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
const OP_TIMEOUT: Duration = Duration::from_millis(500);
const SCAN_TIMEOUT: Duration = Duration::from_secs(5);
// The Deck Planner's published data is up to 16 MB of JSON.
const DECK_PLANNER_TIMEOUT: Duration = Duration::from_secs(10);
const COLLECTION_TIMEOUT: Duration = Duration::from_secs(5);
const DECK_PLANNER_MAX_BYTES: usize = 32 * 1024 * 1024;
// After a failure, calls go straight to Redis for this long.
const BACKOFF: Duration = Duration::from_secs(30);
/// The data service's name for the search total.
pub(crate) const SEARCHES: &str = "searches";
// Most clubs asked for in one call, as the service allows.
const MAX_CLUBS_PER_CALL: usize = 500;

/// The data service's address, an `http://` or `https://` URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataServiceUrl(String);

impl DataServiceUrl {
    /// The URL.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The URL, or `None` without an `http://` or `https://` scheme and a host.
    pub fn parse(value: &str) -> Option<Self> {
        let rest = value
            .strip_prefix("http://")
            .or_else(|| value.strip_prefix("https://"))?;
        (!rest.is_empty() && Endpoint::from_shared(value.to_owned()).is_ok())
            .then(|| Self(value.to_owned()))
    }
}

/// Token the data service checks on every call. `Debug` output hides it.
#[derive(Clone, PartialEq, Eq)]
pub struct DataServiceToken(String);

impl DataServiceToken {
    /// The token itself.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// The token, or `None` if it's shorter than 32 characters.
    pub fn parse(value: &str) -> Option<Self> {
        (value.chars().count() >= MIN_TOKEN_LEN).then(|| Self(value.to_owned()))
    }
}

impl fmt::Debug for DataServiceToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DataServiceToken(<redacted>)")
    }
}

/// Where the data service is and the token for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataServiceConfig {
    /// From `DATA_SERVICE_URL`.
    pub url: DataServiceUrl,
    /// From `DATA_SERVICE_TOKEN`.
    pub token: DataServiceToken,
}

/// Why the client couldn't be made.
#[derive(Debug, thiserror::Error)]
#[error("invalid DATA_SERVICE_URL or DATA_SERVICE_TOKEN")]
pub struct DataServiceError;

#[derive(Clone)]
struct AddToken(MetadataValue<tonic::metadata::Ascii>);

impl tonic::service::Interceptor for AddToken {
    fn call(&mut self, mut request: Request<()>) -> Result<Request<()>, Status> {
        request
            .metadata_mut()
            .insert("authorization", self.0.clone());
        Ok(request)
    }
}

/// Client for the data service. Any failure, timeout or `UNAVAILABLE` answer counts as no answer,
/// so callers read Redis instead, and Redis is used alone for a while after. Clones share one
/// connection.
#[derive(Clone)]
pub struct DataService {
    client: ServeClient<InterceptedService<Channel, AddToken>>,
    timeout: Duration,
    // Unix milliseconds until which calls are skipped.
    skip_until: Arc<AtomicI64>,
    healthy: Arc<AtomicBool>,
}

impl fmt::Debug for DataService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataService").finish_non_exhaustive()
    }
}

impl DataService {
    /// A client that connects on its first call.
    pub fn connect_lazy(config: &DataServiceConfig) -> Result<Self, DataServiceError> {
        Self::with_timeout(config, OP_TIMEOUT)
    }

    /// A client for the published scans, which are larger than a club and get 5 seconds.
    pub fn for_scans(config: &DataServiceConfig) -> Result<Self, DataServiceError> {
        Self::with_timeout(config, SCAN_TIMEOUT)
    }

    /// A client for the Deck Planner's published data, which takes up to 10 seconds and 32 MB a
    /// call.
    pub fn for_deck_planner(config: &DataServiceConfig) -> Result<Self, DataServiceError> {
        let mut service = Self::with_timeout(config, DECK_PLANNER_TIMEOUT)?;
        service.client = service
            .client
            .max_decoding_message_size(DECK_PLANNER_MAX_BYTES)
            .max_encoding_message_size(DECK_PLANNER_MAX_BYTES);
        Ok(service)
    }

    /// A client for saved Deck Planner collections, up to 256 KB each, which get 5 seconds.
    pub fn for_collections(config: &DataServiceConfig) -> Result<Self, DataServiceError> {
        Self::with_timeout(config, COLLECTION_TIMEOUT)
    }

    pub(crate) fn with_timeout(
        config: &DataServiceConfig,
        timeout: Duration,
    ) -> Result<Self, DataServiceError> {
        let channel = Endpoint::from_shared(config.url.0.clone())
            .map_err(|_| DataServiceError)?
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(timeout)
            .connect_lazy();
        let token = format!("Bearer {}", config.token.0)
            .parse()
            .map_err(|_| DataServiceError)?;
        Ok(Self {
            client: ServeClient::with_interceptor(channel, AddToken(token)),
            timeout,
            skip_until: Arc::default(),
            healthy: Arc::new(AtomicBool::new(true)),
        })
    }

    /// The stored clubs among `ids` for `period`, keyed by club ID, or `None` if the service didn't
    /// answer. Clubs it doesn't have are missing from the map.
    pub(crate) async fn clubs(
        &self,
        ids: &[u64],
        period: Option<Period>,
    ) -> Option<HashMap<u64, StoredClub>> {
        if ids.is_empty() {
            return Some(HashMap::new());
        }
        if utc_now().timestamp_millis() < self.skip_until.load(Ordering::Relaxed) {
            count("skipped");
            return None;
        }
        let mut found = HashMap::with_capacity(ids.len());
        for chunk in ids.chunks(MAX_CLUBS_PER_CALL) {
            let request = proto::GetClubsRequest {
                circle_ids: chunk.to_vec(),
                period: proto_period(period),
            };
            let mut client = self.client.clone();
            let reply = tokio::time::timeout(self.timeout, client.get_clubs(request)).await;
            match reply {
                Ok(Ok(response)) => found.extend(
                    response
                        .into_inner()
                        .clubs
                        .into_iter()
                        .filter_map(stored_club)
                        .map(|stored| (stored.club.circle_id, stored)),
                ),
                Ok(Err(status)) => return self.failed(&format!("{:?}", status.code())),
                Err(_) => return self.failed("timed out"),
            }
        }
        count("ok");
        metrics::gauge!("data_service_up").set(1.0);
        if !self.healthy.swap(true, Ordering::Relaxed) {
            tracing::info!("the data service is answering again");
        }
        Some(found)
    }

    /// Stores `clubs` for `period`. Best effort: a failure is logged and counted, and doesn't stop
    /// reads. Skipped while reads are. Returns whether every club was stored.
    pub(crate) async fn put_clubs(&self, period: Option<Period>, clubs: &[StoredClub]) -> bool {
        let mut stored = true;
        for chunk in clubs.chunks(MAX_CLUBS_PER_CALL) {
            let request = proto::PutClubsRequest {
                period: proto_period(period),
                clubs: chunk.iter().cloned().map(club_details).collect(),
            };
            let mut client = self.client.clone();
            stored &= self
                .write(
                    "put",
                    async move { client.put_clubs(request).await.map(drop) },
                )
                .await;
        }
        stored
    }

    /// Drops `ids` for `period`. Best effort, like [`Self::put_clubs`].
    pub(crate) async fn delete_clubs(&self, period: Option<Period>, ids: &[u64]) -> bool {
        let mut dropped = true;
        for chunk in ids.chunks(MAX_CLUBS_PER_CALL) {
            let request = proto::DeleteClubsRequest {
                period: proto_period(period),
                circle_ids: chunk.to_vec(),
            };
            let mut client = self.client.clone();
            dropped &= self
                .write("delete", async move {
                    client.delete_clubs(request).await.map(drop)
                })
                .await;
        }
        dropped
    }

    /// Adds `by` to the total `name`, alongside Redis. Best effort, like [`Self::put_clubs`].
    pub(crate) async fn add_count(&self, name: &str, by: u64) {
        let request = proto::AddCountRequest {
            name: name.to_owned(),
            by,
        };
        let mut client = self.client.clone();
        self.write("add_count", async move {
            client.add_count(request).await.map(drop)
        })
        .await;
    }

    /// Clubs' exact medians (`Numbers::Medians`) or trainers' priors in a game month (`YYYY-MM`),
    /// for `ids`, or every one with no IDs; `None` if the service didn't answer.
    pub(crate) async fn numbers(
        &self,
        kind: Numbers,
        month: &str,
        ids: &[u64],
    ) -> Option<HashMap<u64, f64>> {
        let call = kind.call("get");
        if utc_now().timestamp_millis() < self.skip_until.load(Ordering::Relaxed) {
            count_read(call, "skipped");
            return None;
        }
        let request = proto::GetNumbersRequest {
            month: month.to_owned(),
            ids: ids.to_vec(),
        };
        let mut client = self.client.clone();
        let reply = tokio::time::timeout(self.timeout, async move {
            match kind {
                Numbers::Medians => client.get_medians(request).await,
                Numbers::Priors => client.get_priors(request).await,
            }
        })
        .await;
        match reply {
            Ok(Ok(response)) => Some(
                response
                    .into_inner()
                    .values
                    .into_iter()
                    .map(|number| (number.id, number.value))
                    .collect(),
            ),
            Ok(Err(status)) => {
                count_read(call, &format!("{:?}", status.code()));
                None
            }
            Err(_) => {
                count_read(call, "timed out");
                None
            }
        }
    }

    /// Stores medians or priors for a game month, keeping the whole month for `keep` from now.
    /// Returns whether they were stored.
    pub(crate) async fn put_numbers(
        &self,
        kind: Numbers,
        month: &str,
        values: &[(u64, f64)],
        keep: Duration,
    ) -> bool {
        let request = proto::PutNumbersRequest {
            month: month.to_owned(),
            values: values
                .iter()
                .map(|&(id, value)| proto::IdNumber { id, value })
                .collect(),
            keep_ms: u64::try_from(keep.as_millis()).unwrap_or(u64::MAX),
        };
        let mut client = self.client.clone();
        self.write(kind.call("put"), async move {
            match kind {
                Numbers::Medians => client.put_medians(request).await.map(drop),
                Numbers::Priors => client.put_priors(request).await.map(drop),
            }
        })
        .await
    }

    /// The stored pace for a trainer's keyed hash in a month: `Some(None)` if there's none,
    /// `None` if the service didn't answer.
    pub(crate) async fn pace(
        &self,
        trainer: &str,
        period: Option<Period>,
    ) -> Option<Option<proto::Pace>> {
        const CALL: &str = "get_pace";
        if utc_now().timestamp_millis() < self.skip_until.load(Ordering::Relaxed) {
            count_read(CALL, "skipped");
            return None;
        }
        let request = proto::GetPaceRequest {
            trainer: trainer.to_owned(),
            period: proto_period(period),
        };
        let mut client = self.client.clone();
        match tokio::time::timeout(self.timeout, client.get_pace(request)).await {
            Ok(Ok(response)) => Some(response.into_inner().pace),
            Ok(Err(status)) => {
                count_read(CALL, &format!("{:?}", status.code()));
                None
            }
            Err(_) => {
                count_read(CALL, "timed out");
                None
            }
        }
    }

    /// Stores a trainer's pace for `keep` from now. Returns whether it was stored.
    pub(crate) async fn put_pace(
        &self,
        trainer: &str,
        period: Option<Period>,
        pace: proto::Pace,
        keep: Duration,
    ) -> bool {
        let request = proto::PutPaceRequest {
            trainer: trainer.to_owned(),
            period: proto_period(period),
            pace: Some(pace),
            keep_ms: u64::try_from(keep.as_millis()).unwrap_or(u64::MAX),
        };
        let mut client = self.client.clone();
        self.write("put_pace", async move {
            client.put_pace(request).await.map(drop)
        })
        .await
    }

    /// The total `name`, or `None` if the service didn't answer or doesn't have it yet. A failure
    /// is counted, and doesn't stop club reads: the caller reads Redis instead.
    pub(crate) async fn count(&self, name: &str) -> Option<u64> {
        if utc_now().timestamp_millis() < self.skip_until.load(Ordering::Relaxed) {
            return None;
        }
        let request = proto::GetCountRequest {
            name: name.to_owned(),
        };
        let mut client = self.client.clone();
        match tokio::time::timeout(self.timeout, client.get_count(request)).await {
            Ok(Ok(response)) => Some(response.into_inner().total),
            Ok(Err(status)) => {
                count_read("get_count", &format!("{:?}", status.code()));
                None
            }
            Err(_) => {
                count_read("get_count", "timed out");
                None
            }
        }
    }

    /// Where `scan`'s scan stands, or `None` if the service didn't answer.
    pub(crate) async fn scan_turn(&self, scan: &str) -> Option<proto::scan_turn_response::Turn> {
        let mut client = self.client.clone();
        let request = scan_request(scan);
        self.read("get_scan_turn", async move {
            client.get_scan_turn(request).await
        })
        .await?
        .turn
    }

    /// The listing saved by `scan`'s scan in progress: `Some(None)` if there's none, `None` if the
    /// service didn't answer.
    pub(crate) async fn scan_in_progress(&self, scan: &str) -> Option<Option<ScanInProgress>> {
        let mut client = self.client.clone();
        let request = scan_request(scan);
        let reply = self
            .read("get_scan_in_progress", async move {
                client.get_scan_in_progress(request).await
            })
            .await?;
        Some(reply.listing.map(|listing| ScanInProgress {
            listed_at_ms: listing.listed_at_ms,
            started_at_ms: listing.started_at_ms,
            rows: listing.clubs.into_iter().map(circle).collect(),
        }))
    }

    /// The scan last published for `scan`: `Some(None)` if there's none, `None` if the service
    /// didn't answer.
    pub(crate) async fn published_scan(&self, scan: &str) -> Option<Option<PublishedScan>> {
        let mut client = self.client.clone();
        let request = scan_request(scan);
        let reply = self
            .read("get_published_scan", async move {
                client.get_published_scan(request).await
            })
            .await?;
        Some(reply.outcome.map(|outcome| PublishedScan {
            outcome: match outcome {
                proto::published_scan_response::Outcome::Clubs(listed) => {
                    Ok(listed.clubs.into_iter().map(circle).collect())
                }
                proto::published_scan_response::Outcome::Error(message) => Err(message),
            },
        }))
    }

    // A read that, like the medians', counts a failure without making club reads back off.
    async fn read<T>(
        &self,
        call: &'static str,
        sent: impl std::future::Future<Output = Result<tonic::Response<T>, Status>>,
    ) -> Option<T> {
        if utc_now().timestamp_millis() < self.skip_until.load(Ordering::Relaxed) {
            count_read(call, "skipped");
            return None;
        }
        match tokio::time::timeout(self.timeout, sent).await {
            Ok(Ok(response)) => Some(response.into_inner()),
            Ok(Err(status)) => {
                count_read(call, &format!("{:?}", status.code()));
                None
            }
            Err(_) => {
                count_read(call, "timed out");
                None
            }
        }
    }

    // Whether the write went through.
    async fn write(
        &self,
        call: &'static str,
        sent: impl std::future::Future<Output = Result<(), Status>>,
    ) -> bool {
        if utc_now().timestamp_millis() < self.skip_until.load(Ordering::Relaxed) {
            count_write(call, "skipped");
            return false;
        }
        let reason = match tokio::time::timeout(self.timeout, sent).await {
            Ok(Ok(())) => {
                count_write(call, "ok");
                return true;
            }
            Ok(Err(status)) => format!("{:?}", status.code()),
            Err(_) => "timed out".to_owned(),
        };
        count_write(call, "error");
        tracing::warn!(call, reason, "writing to the data service failed");
        false
    }

    fn failed<T>(&self, reason: &str) -> Option<T> {
        count("error");
        metrics::counter!("data_service_errors_total", "reason" => reason.to_owned()).increment(1);
        metrics::gauge!("data_service_up").set(0.0);
        let until = utc_now().timestamp_millis() + i64::try_from(BACKOFF.as_millis()).unwrap_or(0);
        self.skip_until.store(until, Ordering::Relaxed);
        if self.healthy.swap(false, Ordering::Relaxed) {
            tracing::warn!(
                reason,
                "the data service didn't answer; reading clubs from Redis"
            );
        }
        None
    }
}

/// Medians or priors, as the data service keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Numbers {
    /// Clubs' exact median paces.
    Medians,
    /// Trainers' paces kept as priors.
    Priors,
}

impl Numbers {
    fn call(self, op: &'static str) -> &'static str {
        match (self, op) {
            (Self::Medians, "get") => "get_medians",
            (Self::Medians, _) => "put_medians",
            (Self::Priors, "get") => "get_priors",
            (Self::Priors, _) => "put_priors",
        }
    }
}

fn count(outcome: &'static str) {
    metrics::counter!("data_service_requests_total", "outcome" => outcome).increment(1);
}

// A failed read that, unlike a club read, doesn't make club reads back off.
fn count_read(call: &'static str, reason: &str) {
    metrics::counter!("data_service_read_errors_total", "call" => call, "reason" => reason.to_owned())
        .increment(1);
}

fn count_write(call: &'static str, outcome: &'static str) {
    metrics::counter!("data_service_writes_total", "call" => call, "outcome" => outcome)
        .increment(1);
}

fn scan_request(scan: &str) -> proto::ScanRequest {
    proto::ScanRequest {
        scan: scan.to_owned(),
    }
}

fn circle(club: proto::ListedClub) -> Circle {
    Circle {
        circle_id: club.circle_id,
        name: club.name,
        comment: club.comment,
        leader_viewer_id: club.leader_viewer_id,
        leader_name: club.leader_name,
        member_count: club.member_count,
        join_style: club.join_style,
        policy: club.policy,
        created_at: club.created_at,
        last_updated: club.last_updated,
        monthly_rank: club.monthly_rank,
        monthly_point: club.monthly_point,
        last_month_rank: club.last_month_rank,
        last_month_point: club.last_month_point,
        archived: club.archived,
        yesterday_updated: club.yesterday_updated,
        yesterday_points: club.yesterday_points,
        yesterday_rank: club.yesterday_rank,
        live_points: club.live_points,
        live_rank: club.live_rank,
        last_live_update: club.last_live_update,
    }
}

fn proto_period(period: Option<Period>) -> Option<proto::Period> {
    period.map(|(year, month)| proto::Period { year, month })
}

// A stored club in its gRPC form, the reverse of `stored_club`.
fn club_details(stored: StoredClub) -> proto::ClubDetails {
    let club = stored.club;
    let join_style = match club.join_style {
        Some(JoinStyle::Open) => proto::JoinStyle::Open,
        Some(JoinStyle::Approval) => proto::JoinStyle::Approval,
        Some(JoinStyle::Closed) => proto::JoinStyle::Closed,
        // A style added later goes as unknown until the proto has it.
        _ => proto::JoinStyle::Unspecified,
    };
    proto::ClubDetails {
        club: Some(proto::Club {
            circle_id: club.circle_id,
            name: club.name,
            member_count: club.member_count,
            monthly_rank: club.monthly_rank,
            last_month_rank: club.last_month_rank,
            join_style: join_style.into(),
            policy: club.policy,
            club_rank: club.club_rank.map(u32::from),
            comment: club.comment,
            members: club
                .members
                .into_iter()
                .map(|member| proto::Member {
                    viewer_id: member.viewer_id,
                    year: member.year,
                    month: member.month,
                    daily_fans: member.daily_fans,
                    prior: member.prior,
                    name: member.name,
                })
                .collect(),
        }),
        last_updated: stored.last_updated,
        due_ms: stored.due_ms,
    }
}

// A club from its gRPC form. One without its club part is left out.
fn stored_club(details: proto::ClubDetails) -> Option<StoredClub> {
    let join_style = details.club.as_ref()?.join_style();
    let club = details.club?;
    let mut out = Club::new(club.circle_id, club.name);
    out.member_count = club.member_count;
    out.monthly_rank = club.monthly_rank;
    out.last_month_rank = club.last_month_rank;
    out.join_style = match join_style {
        proto::JoinStyle::Open => Some(JoinStyle::Open),
        proto::JoinStyle::Approval => Some(JoinStyle::Approval),
        proto::JoinStyle::Closed => Some(JoinStyle::Closed),
        proto::JoinStyle::Unspecified => None,
    };
    out.policy = club.policy;
    out.club_rank = club.club_rank.and_then(|rank| u8::try_from(rank).ok());
    out.comment = club.comment;
    out.members = club
        .members
        .into_iter()
        .map(|member| {
            let mut snapshot = MemberSnapshot::new(member.viewer_id, member.daily_fans);
            snapshot.year = member.year;
            snapshot.month = member.month;
            snapshot.prior = member.prior;
            snapshot.name = member.name;
            snapshot
        })
        .collect();
    Some(StoredClub {
        club: out,
        last_updated: details.last_updated,
        due_ms: details.due_ms,
    })
}

// The Deck Planner's calls don't back off or count as club reads: a failure is answered as
// unavailable, and the caller retries.
impl PublishedStore for DataService {
    fn publish(
        &self,
        parts: [Published; 2],
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<[bool; 2], StoreError>> + Send + '_>,
    > {
        Box::pin(async move {
            let [card_pool, tier_list] = parts.map(deck_planner_part);
            let request = proto::PublishDeckPlannerRequest {
                card_pool: Some(card_pool),
                tier_list: Some(tier_list),
            };
            let mut client = self.client.clone();
            match tokio::time::timeout(self.timeout, client.publish_deck_planner(request)).await {
                Ok(Ok(response)) => {
                    count_write("publish_deck_planner", "ok");
                    let response = response.into_inner();
                    Ok([response.card_pool_changed, response.tier_list_changed])
                }
                Ok(Err(status)) if status.code() == tonic::Code::AlreadyExists => {
                    count_write("publish_deck_planner", "version_reused");
                    let part = if status.message().starts_with("tier_list") {
                        Part::TierList
                    } else {
                        Part::CardPool
                    };
                    Err(StoreError::VersionReused(part))
                }
                Ok(Err(status)) => {
                    count_write("publish_deck_planner", "error");
                    Err(StoreError::Unavailable(format!("{:?}", status.code())))
                }
                Err(_) => {
                    count_write("publish_deck_planner", "error");
                    Err(StoreError::Unavailable("timed out".into()))
                }
            }
        })
    }

    fn latest(
        &self,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<[Option<Published>; 2], StoreError>>
                + Send
                + '_,
        >,
    > {
        Box::pin(async move {
            let mut client = self.client.clone();
            let request = proto::GetDeckPlannerRequest {};
            match tokio::time::timeout(self.timeout, client.get_deck_planner(request)).await {
                Ok(Ok(response)) => {
                    let response = response.into_inner();
                    Ok([response.card_pool, response.tier_list].map(|part| part.map(published)))
                }
                Ok(Err(status)) => {
                    let reason = format!("{:?}", status.code());
                    count_read("get_deck_planner", &reason);
                    Err(StoreError::Unavailable(reason))
                }
                Err(_) => {
                    count_read("get_deck_planner", "timed out");
                    Err(StoreError::Unavailable("timed out".into()))
                }
            }
        })
    }
}

// Saved collections are small: the usual timeout, no backoff, and a failure is answered as
// unavailable.
impl CollectionStore for DataService {
    fn get(
        &self,
        player: String,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Option<Saved>, Unavailable>> + Send + '_>,
    > {
        Box::pin(async move {
            let request = proto::DeckCollectionRequest { player };
            let response = self
                .collection_call("get_deck_collection", |mut client| async move {
                    client.get_deck_collection(request).await
                })
                .await?;
            Ok(response.json.map(|json| Saved {
                json,
                updated_ms: response.updated_ms,
            }))
        })
    }

    fn put(
        &self,
        player: String,
        json: String,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<i64, Unavailable>> + Send + '_>>
    {
        Box::pin(async move {
            let request = proto::PutDeckCollectionRequest { player, json };
            let response = self
                .collection_call("put_deck_collection", |mut client| async move {
                    client.put_deck_collection(request).await
                })
                .await?;
            Ok(response.updated_ms)
        })
    }

    fn delete(
        &self,
        player: String,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<bool, Unavailable>> + Send + '_>>
    {
        Box::pin(async move {
            let request = proto::DeckCollectionRequest { player };
            let response = self
                .collection_call("delete_deck_collection", |mut client| async move {
                    client.delete_deck_collection(request).await
                })
                .await?;
            Ok(response.deleted)
        })
    }
}

impl DataService {
    async fn collection_call<T, F>(
        &self,
        call: &'static str,
        send: impl FnOnce(ServeClient<InterceptedService<Channel, AddToken>>) -> F,
    ) -> Result<T, Unavailable>
    where
        F: std::future::Future<Output = Result<tonic::Response<T>, Status>>,
    {
        match tokio::time::timeout(self.timeout, send(self.client.clone())).await {
            Ok(Ok(response)) => Ok(response.into_inner()),
            Ok(Err(status)) => {
                let reason = format!("{:?}", status.code());
                count_read(call, &reason);
                Err(Unavailable(reason))
            }
            Err(_) => {
                count_read(call, "timed out");
                Err(Unavailable("timed out".into()))
            }
        }
    }
}

fn deck_planner_part(part: Published) -> proto::DeckPlannerPart {
    proto::DeckPlannerPart {
        version: part.version,
        json: String::from_utf8_lossy(&part.body).into_owned(),
    }
}

fn published(part: proto::DeckPlannerPart) -> Published {
    Published {
        version: part.version,
        body: part.json.into_bytes().into(),
    }
}

#[cfg(test)]
mod tests;
