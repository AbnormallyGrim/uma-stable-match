//! Optional client for the private data service, asked for clubs before Redis, and sent every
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

use crate::details::StoredClub;
use crate::pool::Period;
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

    /// Stores `clubs` for `period`, alongside Redis. Best effort: a failure is logged and
    /// counted, and doesn't stop reads, since Redis has the clubs. Skipped while reads are.
    pub(crate) async fn put_clubs(&self, period: Option<Period>, clubs: &[StoredClub]) {
        for chunk in clubs.chunks(MAX_CLUBS_PER_CALL) {
            let request = proto::PutClubsRequest {
                period: proto_period(period),
                clubs: chunk.iter().cloned().map(club_details).collect(),
            };
            let mut client = self.client.clone();
            self.write(
                "put",
                async move { client.put_clubs(request).await.map(drop) },
            )
            .await;
        }
    }

    /// Drops `ids` for `period`, alongside Redis. Best effort, like [`Self::put_clubs`].
    pub(crate) async fn delete_clubs(&self, period: Option<Period>, ids: &[u64]) {
        for chunk in ids.chunks(MAX_CLUBS_PER_CALL) {
            let request = proto::DeleteClubsRequest {
                period: proto_period(period),
                circle_ids: chunk.to_vec(),
            };
            let mut client = self.client.clone();
            self.write("delete", async move {
                client.delete_clubs(request).await.map(drop)
            })
            .await;
        }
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

    async fn write(
        &self,
        call: &'static str,
        sent: impl std::future::Future<Output = Result<(), Status>>,
    ) {
        if utc_now().timestamp_millis() < self.skip_until.load(Ordering::Relaxed) {
            count_write(call, "skipped");
            return;
        }
        let reason = match tokio::time::timeout(self.timeout, sent).await {
            Ok(Ok(())) => return count_write(call, "ok"),
            Ok(Err(status)) => format!("{:?}", status.code()),
            Err(_) => "timed out".to_owned(),
        };
        count_write(call, "error");
        tracing::warn!(
            call,
            reason,
            "writing clubs to the data service failed; Redis has them"
        );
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

#[cfg(test)]
mod tests;
