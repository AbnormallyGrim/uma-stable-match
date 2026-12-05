//! The data service's Discord calls (`proto/discord.proto`), which the stores use when the data
//! service keeps the bot's data (`TABLES` has `discord`). When it answers FAILED_PRECONDITION,
//! it doesn't keep it, and the stores use Redis. Any other failure is a [`StoreError`]: unlike a
//! cache, the bot's data can't be read from one store and written to another.

use std::time::Duration;

use tonic::metadata::{Ascii, MetadataValue};
use tonic::service::interceptor::InterceptedService;
use tonic::transport::{Channel, Endpoint};
use tonic::{Request, Status};

use crate::store::StoreError;

/// gRPC code generated from `proto/discord.proto`.
#[allow(missing_docs, dead_code, clippy::all, clippy::pedantic)]
pub(crate) mod proto {
    tonic::include_proto!("discord.v1");
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
const LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(crate) struct AddToken(MetadataValue<Ascii>);

impl tonic::service::Interceptor for AddToken {
    fn call(&mut self, mut request: Request<()>) -> Result<Request<()>, Status> {
        request
            .metadata_mut()
            .insert("authorization", self.0.clone());
        Ok(request)
    }
}

pub(crate) type Client =
    proto::discord_client::DiscordClient<InterceptedService<Channel, AddToken>>;

/// The data service's Discord calls. Clones share one connection.
#[derive(Clone)]
pub struct DiscordData {
    client: Client,
}

impl std::fmt::Debug for DiscordData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscordData").finish_non_exhaustive()
    }
}

/// The data service's URL or token couldn't be used.
#[derive(Debug, thiserror::Error)]
#[error("invalid data service URL or token")]
pub struct DiscordDataError;

impl DiscordData {
    /// A client for the data service at `url`, sending `token`, that connects on its first call.
    pub fn connect_lazy(url: &str, token: &str) -> Result<Self, DiscordDataError> {
        let channel = Endpoint::from_shared(url.to_owned())
            .map_err(|_| DiscordDataError)?
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(LIMIT)
            .connect_lazy();
        let token = format!("Bearer {token}")
            .parse()
            .map_err(|_| DiscordDataError)?;
        Ok(Self {
            client: proto::discord_client::DiscordClient::with_interceptor(
                channel,
                AddToken(token),
            ),
        })
    }

    pub(crate) fn client(&self) -> Client {
        self.client.clone()
    }
}

/// Why the data service gave no answer.
pub(crate) enum Unanswered {
    /// It doesn't keep the bot's data yet: use Redis.
    NotKept,
    /// It failed.
    Failed(StoreError),
}

/// The answer to a call, within the store's time limit.
pub(crate) async fn answer<T>(
    call: &'static str,
    sent: impl std::future::Future<Output = Result<tonic::Response<T>, Status>>,
) -> Result<T, Unanswered> {
    let outcome = match tokio::time::timeout(LIMIT, sent).await {
        Ok(Ok(response)) => Ok(response.into_inner()),
        Ok(Err(status)) if status.code() == tonic::Code::FailedPrecondition => {
            Err(Unanswered::NotKept)
        }
        Ok(Err(status)) => Err(Unanswered::Failed(StoreError::DataService(format!(
            "{:?}",
            status.code()
        )))),
        Err(_) => Err(Unanswered::Failed(StoreError::TimedOut)),
    };
    let label = match &outcome {
        Ok(_) => "ok",
        Err(Unanswered::NotKept) => "not_kept",
        Err(Unanswered::Failed(_)) => "error",
    };
    metrics::counter!("discord_data_requests_total", "call" => call, "outcome" => label)
        .increment(1);
    outcome
}

/// Returns from the enclosing store method with the data service's answer, converted by
/// `convert`, or its error; carries on to Redis if it doesn't keep the data or isn't set.
macro_rules! from_data {
    ($store:expr, $call:ident($request:expr), |$reply:ident| $convert:expr) => {
        if let Some(data) = &$store.data {
            let mut client = data.client();
            match $crate::data::answer(stringify!($call), client.$call($request)).await {
                Ok($reply) => return Ok($convert),
                Err($crate::data::Unanswered::Failed(error)) => return Err(error),
                Err($crate::data::Unanswered::NotKept) => {}
            }
        }
    };
}

pub(crate) use from_data;
