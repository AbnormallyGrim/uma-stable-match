//! Optional cache shared between server instances.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};

use hmac::{Hmac, KeyInit, Mac};
use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Cmd, FromRedisValue, Script, ScriptInvocation};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::time::timeout;
use tracing::{Instrument, Span};
use uma_stable_match_umamoe_client::Circle;

use crate::data_service::proto::scan_turn_response::Turn as ScanTurnReply;
use crate::data_service::{DataService, Numbers};
use crate::pool::{game_month, Period};
use crate::scanner::ScanConfig;
use crate::traces::in_trace;

const KEY_PREFIX: &str = "usm:v1";
const MIN_SECRET_LEN: usize = 32;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const OP_TIMEOUT: Duration = Duration::from_millis(500);
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(5);

/// A `redis://` or `rediss://` URL. `Debug` output hides it, since it can hold a password.
#[derive(Clone, PartialEq, Eq)]
pub struct RedisUrl(String);

impl RedisUrl {
    /// The URL, or `None` without a `redis://` or `rediss://` scheme and a host.
    pub fn parse(value: &str) -> Option<Self> {
        let rest = value
            .strip_prefix("redis://")
            .or_else(|| value.strip_prefix("rediss://"))?;
        (!rest.is_empty()).then(|| Self(value.to_owned()))
    }

    /// The URL as given, credentials included.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RedisUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RedisUrl(<redacted>)")
    }
}

/// Secret that keys the trainer ID hash in shared-cache keys. `Debug` output hides it.
#[derive(Clone, PartialEq, Eq)]
pub struct KeySecret(String);

impl KeySecret {
    /// The secret, or `None` if it's shorter than 32 characters.
    pub fn parse(value: &str) -> Option<Self> {
        (value.chars().count() >= MIN_SECRET_LEN).then(|| Self(value.to_owned()))
    }

    /// The secret, for handing to another keyed hash
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for KeySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeySecret(<redacted>)")
    }
}

/// Why the shared cache couldn't start. Messages never include the URL.
#[derive(Debug, thiserror::Error)]
pub enum SharedCacheError {
    /// Redis couldn't be reached or didn't answer `PING`, with the kind of failure.
    #[error("could not connect to Redis ({0})")]
    Connect(String),
}

/// A cache shared between server instances, behind each instance's own cache. The default
/// stores nothing.
#[derive(Debug, Clone, Default)]
pub struct SharedCache {
    backend: Backend,
    // The data service, when it keeps the site's club data (`TABLES=clubs`):
    // medians, priors and paces go there, and to Redis only when it doesn't answer.
    tables: Option<DataService>,
    // The data service, when it keeps the published scans (`TABLES=scans`): they're read there,
    // and from Redis only when it doesn't answer.
    scans: Option<DataService>,
    // The key secret without Redis, so trainer IDs are still hashed for the data service.
    secret: Option<Arc<KeySecret>>,
}

#[derive(Debug, Clone, Default)]
enum Backend {
    #[default]
    None,
    Redis(RedisBackend),
}

#[derive(Clone)]
struct RedisBackend {
    conn: ConnectionManager,
    secret: Arc<KeySecret>,
    healthy: Arc<AtomicBool>,
}

impl fmt::Debug for RedisBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RedisBackend").finish_non_exhaustive()
    }
}

impl RedisBackend {
    fn up(&self) {
        metrics::gauge!("redis_up").set(1.0);
        if !self.healthy.swap(true, Ordering::Relaxed) {
            tracing::info!("Redis is available again");
        }
    }

    fn down(&self, reason: &str) {
        metrics::gauge!("redis_up").set(0.0);
        metrics::counter!("redis_errors_total", "reason" => reason.to_owned()).increment(1);
        if self.healthy.swap(false, Ordering::Relaxed) {
            tracing::warn!(reason, "Redis is unavailable; using the local cache only");
        }
    }

    async fn invoke<T: FromRedisValue>(
        &self,
        invocation: &ScriptInvocation<'_>,
        limit: Duration,
    ) -> Option<T> {
        let mut conn = self.conn.clone();
        let started = Instant::now();
        let reply = timeout(limit, invocation.invoke_async(&mut conn))
            .instrument(redis_span("script"))
            .await;
        observe("script", started);
        match reply {
            Ok(Ok(value)) => {
                self.up();
                Some(value)
            }
            Ok(Err(error)) => {
                self.down(&kind(&error));
                None
            }
            Err(_) => {
                self.down("timed out");
                None
            }
        }
    }

    async fn query_as<T: FromRedisValue>(
        &self,
        op: &'static str,
        cmd: &Cmd,
        limit: Duration,
    ) -> Option<T> {
        let mut conn = self.conn.clone();
        let started = Instant::now();
        let reply = timeout(limit, cmd.query_async(&mut conn))
            .instrument(redis_span(op))
            .await;
        observe(op, started);
        match reply {
            Ok(Ok(value)) => {
                self.up();
                Some(value)
            }
            Ok(Err(error)) => {
                self.down(&kind(&error));
                None
            }
            Err(_) => {
                self.down("timed out");
                None
            }
        }
    }
}

impl SharedCache {
    /// A shared cache that stores nothing.
    pub fn none() -> Self {
        Self::default()
    }

    /// A shared cache with no Redis, for when the data service keeps everything: values go only
    /// where [`SharedCache::with_club_tables`] and [`SharedCache::with_scan_tables`] send them,
    /// and trainer IDs are hashed with `secret` as with Redis.
    pub fn without_redis(secret: KeySecret) -> Self {
        Self {
            secret: Some(Arc::new(secret)),
            ..Self::default()
        }
    }

    /// Connects to Redis and checks it answers, within 5 seconds. Later failures don't end the
    /// connection: calls count as misses while it reconnects.
    pub async fn connect(url: &RedisUrl, secret: KeySecret) -> Result<Self, SharedCacheError> {
        let client =
            redis::Client::open(url.expose()).map_err(|e| SharedCacheError::Connect(kind(&e)))?;
        let mut conn = timeout(CONNECT_TIMEOUT, ConnectionManager::new(client))
            .await
            .map_err(|_| SharedCacheError::Connect("timed out".into()))?
            .map_err(|e| SharedCacheError::Connect(kind(&e)))?;
        timeout(
            CONNECT_TIMEOUT,
            redis::cmd("PING").query_async::<String>(&mut conn),
        )
        .await
        .map_err(|_| SharedCacheError::Connect("timed out".into()))?
        .map_err(|e| SharedCacheError::Connect(kind(&e)))?;
        metrics::gauge!("redis_up").set(1.0);
        Ok(Self {
            backend: Backend::Redis(RedisBackend {
                conn,
                secret: Arc::new(secret),
                healthy: Arc::new(AtomicBool::new(true)),
            }),
            tables: None,
            scans: None,
            secret: None,
        })
    }

    /// Keeps the site's club data (clubs, medians, priors, paces) in the data service,
    /// for `TABLES=clubs`: reads and writes go there, and to Redis only when it doesn't answer.
    pub fn with_club_tables(self, data: DataService) -> Self {
        Self {
            tables: Some(data),
            ..self
        }
    }

    /// Reads the published scans from the data service, for `TABLES=scans`, and from Redis only
    /// when it doesn't answer.
    pub fn with_scan_tables(self, data: DataService) -> Self {
        Self {
            scans: Some(data),
            ..self
        }
    }

    /// The data service, if it keeps the club data. See [`SharedCache::with_club_tables`].
    pub(crate) fn club_tables(&self) -> Option<&DataService> {
        self.tables.as_ref()
    }

    /// The keyed hash standing in for a trainer ID, or `None` without Redis's key secret.
    pub(crate) fn trainer_hash(&self, viewer_id: u64) -> Option<String> {
        match &self.backend {
            Backend::None => self
                .secret
                .as_ref()
                .map(|secret| trainer_digest(secret, viewer_id)),
            Backend::Redis(redis) => Some(trainer_digest(&redis.secret, viewer_id)),
        }
    }

    /// Whether values are actually shared.
    pub fn is_enabled(&self) -> bool {
        match self.backend {
            Backend::None => false,
            Backend::Redis(_) => true,
        }
    }

    /// Shared-cache key for a trainer's pace in a month. With Redis, a keyed hash stands in for the
    /// trainer ID.
    pub fn pace_key(&self, viewer_id: u64, period: Option<Period>) -> String {
        let id = match &self.backend {
            Backend::None => viewer_id.to_string(),
            Backend::Redis(redis) => trainer_digest(&redis.secret, viewer_id),
        };
        format!("{KEY_PREFIX}:pace:{id}:{}", period_part(period))
    }

    /// The stored value, or `None` when it's missing, expired or unreadable.
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.get_within(key, OP_TIMEOUT).await
    }

    async fn get_within<T: DeserializeOwned>(&self, key: &str, limit: Duration) -> Option<T> {
        let Backend::Redis(redis) = &self.backend else {
            return None;
        };
        let mut conn = redis.conn.clone();
        let started = Instant::now();
        let reply = timeout(limit, conn.get::<_, Option<Vec<u8>>>(key))
            .instrument(redis_span("get"))
            .await;
        observe("get", started);
        match reply {
            Ok(Ok(value)) => {
                redis.up();
                serde_json::from_slice(&value?).ok()
            }
            Ok(Err(error)) => {
                redis.down(&kind(&error));
                None
            }
            Err(_) => {
                redis.down("timed out");
                None
            }
        }
    }

    /// The stored values for `keys`, in order, read in one round trip. Misses are `None`, as with
    /// [`SharedCache::get`].
    pub async fn get_many<T: DeserializeOwned>(&self, keys: &[String]) -> Vec<Option<T>> {
        let misses = || keys.iter().map(|_| None).collect();
        let Backend::Redis(redis) = &self.backend else {
            return misses();
        };
        if keys.is_empty() {
            return Vec::new();
        }
        let mut mget = redis::cmd("MGET");
        mget.arg(keys);
        let mut conn = redis.conn.clone();
        let started = Instant::now();
        let span = redis_span("mget");
        span.record("db.operation.batch.size", keys.len());
        let reply = timeout(
            OP_TIMEOUT,
            mget.query_async::<Vec<Option<Vec<u8>>>>(&mut conn),
        )
        .instrument(span)
        .await;
        observe("mget", started);
        match reply {
            Ok(Ok(values)) if values.len() == keys.len() => {
                redis.up();
                values
                    .into_iter()
                    .map(|value| serde_json::from_slice(&value?).ok())
                    .collect()
            }
            Ok(Ok(_)) => {
                redis.up();
                misses()
            }
            Ok(Err(error)) => {
                redis.down(&kind(&error));
                misses()
            }
            Err(_) => {
                redis.down("timed out");
                misses()
            }
        }
    }

    /// Redis's key, TTL, memory and eviction figures from one `INFO` call, or `None` without Redis
    /// or if it doesn't answer.
    pub(crate) async fn stats(&self) -> Option<RedisStats> {
        let Backend::Redis(redis) = &self.backend else {
            return None;
        };
        let mut info = redis::cmd("INFO");
        info.arg("memory").arg("stats").arg("keyspace");
        let mut conn = redis.conn.clone();
        let started = Instant::now();
        let reply = timeout(OP_TIMEOUT, info.query_async::<String>(&mut conn)).await;
        observe("info", started);
        match reply {
            Ok(Ok(text)) => {
                redis.up();
                Some(RedisStats::parse(&text))
            }
            Ok(Err(error)) => {
                redis.down(&kind(&error));
                None
            }
            Err(_) => {
                redis.down("timed out");
                None
            }
        }
    }

    /// Adds one to the search total, which never expires. Failures are ignored.
    pub async fn count_search(&self) {
        let Backend::Redis(redis) = &self.backend else {
            return;
        };
        let mut incr = redis::cmd("INCR");
        incr.arg(searches_key());
        redis.query_as::<i64>("incr", &incr, OP_TIMEOUT).await;
    }

    /// The search total, `0` before the first search, or `None` without Redis or if it doesn't
    /// answer.
    pub async fn searches(&self) -> Option<u64> {
        let Backend::Redis(redis) = &self.backend else {
            return None;
        };
        let mut get = redis::cmd("GET");
        get.arg(searches_key());
        redis
            .query_as::<Option<u64>>("get", &get, OP_TIMEOUT)
            .await
            .map(Option::unwrap_or_default)
    }

    /// Stores a value until `ttl` passes. Failures are ignored, as the value can be fetched again.
    pub async fn set<T: Serialize + Sync>(&self, key: &str, value: &T, ttl: Duration) {
        let Backend::Redis(redis) = &self.backend else {
            return;
        };
        let Ok(bytes) = serde_json::to_vec(value) else {
            return;
        };
        let mut conn = redis.conn.clone();
        let started = Instant::now();
        let reply = timeout(
            OP_TIMEOUT,
            conn.pset_ex::<_, _, ()>(key, bytes, millis(ttl)),
        )
        .instrument(redis_span("set"))
        .await;
        observe("set", started);
        match reply {
            Ok(Ok(())) => redis.up(),
            Ok(Err(error)) => redis.down(&kind(&error)),
            Err(_) => redis.down("timed out"),
        }
    }

    /// Deletes a value. Failures are ignored.
    pub async fn delete(&self, key: &str) {
        let Backend::Redis(redis) = &self.backend else {
            return;
        };
        let mut conn = redis.conn.clone();
        let started = Instant::now();
        let reply = timeout(OP_TIMEOUT, conn.del::<_, ()>(key))
            .instrument(redis_span("del"))
            .await;
        observe("del", started);
        match reply {
            Ok(Ok(())) => redis.up(),
            Ok(Err(error)) => redis.down(&kind(&error)),
            Err(_) => redis.down("timed out"),
        }
    }

    /// Records clubs' exact medians for a game month (`YYYY-MM`), keeping them for `ttl` after the
    /// last write. Failures are ignored.
    pub(crate) async fn store_medians(&self, month: &str, medians: &[(u64, f64)], ttl: Duration) {
        if self
            .put_numbers(Numbers::Medians, month, medians, ttl)
            .await
        {
            return;
        }
        self.store_hash(&medians_key(month), medians, ttl).await;
    }

    // Whether the data service, keeping the club data, stored them.
    async fn put_numbers(
        &self,
        kind: Numbers,
        month: &str,
        values: &[(u64, f64)],
        ttl: Duration,
    ) -> bool {
        match &self.tables {
            Some(data) if !values.is_empty() => data.put_numbers(kind, month, values, ttl).await,
            Some(_) => true,
            None => false,
        }
    }

    // The data service's numbers for `ids`, in order, if it keeps the club data and answered.
    async fn numbers_of(
        &self,
        kind: Numbers,
        month: &str,
        ids: &[u64],
    ) -> Option<Vec<Option<f64>>> {
        let data = self.tables.as_ref()?;
        if ids.is_empty() {
            return Some(Vec::new());
        }
        let found = data.numbers(kind, month, ids).await?;
        Some(ids.iter().map(|id| found.get(id).copied()).collect())
    }

    /// Records trainers' paces in a game month (`YYYY-MM`), as priors for the next month, keeping
    /// them for `ttl` after the last write. Failures are ignored.
    pub(crate) async fn store_priors(&self, month: &str, paces: &[(u64, f64)], ttl: Duration) {
        if self.put_numbers(Numbers::Priors, month, paces, ttl).await {
            return;
        }
        self.store_hash(&priors_key(month), paces, ttl).await;
    }

    /// The paces stored by [`SharedCache::store_priors`] for these trainers, in order.
    pub(crate) async fn priors(&self, month: &str, viewer_ids: &[u64]) -> Vec<Option<f64>> {
        if let Some(found) = self.numbers_of(Numbers::Priors, month, viewer_ids).await {
            return found;
        }
        self.hash_values(&priors_key(month), viewer_ids).await
    }

    /// The exact medians stored for these clubs in a game month (`YYYY-MM`), in order.
    pub(crate) async fn medians_of(&self, month: &str, circle_ids: &[u64]) -> Vec<Option<f64>> {
        if let Some(found) = self.numbers_of(Numbers::Medians, month, circle_ids).await {
            return found;
        }
        self.hash_values(&medians_key(month), circle_ids).await
    }

    async fn store_hash(&self, key: &str, values: &[(u64, f64)], ttl: Duration) {
        let Backend::Redis(redis) = &self.backend else {
            return;
        };
        if values.is_empty() {
            return;
        }
        let script = Script::new(MEDIANS_SCRIPT);
        let mut invocation = script.prepare_invoke();
        invocation.key(key).arg(millis(ttl));
        for (id, value) in values {
            invocation.arg(id).arg(value);
        }
        redis.invoke::<i64>(&invocation, OP_TIMEOUT).await;
    }

    async fn hash_values(&self, key: &str, ids: &[u64]) -> Vec<Option<f64>> {
        let misses = || ids.iter().map(|_| None).collect();
        let Backend::Redis(redis) = &self.backend else {
            return misses();
        };
        if ids.is_empty() {
            return Vec::new();
        }
        let mut hmget = redis::cmd("HMGET");
        hmget.arg(key).arg(ids);
        match redis
            .query_as::<Vec<Option<String>>>("hmget", &hmget, OP_TIMEOUT)
            .await
        {
            Some(values) if values.len() == ids.len() => values
                .into_iter()
                .map(|value| value?.parse().ok())
                .collect(),
            _ => misses(),
        }
    }

    /// The exact medians stored for a game month (`YYYY-MM`), or none without Redis or if it
    /// doesn't answer.
    pub(crate) async fn medians(&self, month: &str) -> Vec<(u64, f64)> {
        if let Some(data) = &self.tables {
            if let Some(found) = data.numbers(Numbers::Medians, month, &[]).await {
                return found.into_iter().collect();
            }
        }
        let Backend::Redis(redis) = &self.backend else {
            return Vec::new();
        };
        let mut all = redis::cmd("HGETALL");
        all.arg(medians_key(month));
        redis
            .query_as::<Vec<(String, String)>>("hgetall", &all, SNAPSHOT_TIMEOUT)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, median)| Some((id.parse().ok()?, median.parse().ok()?)))
            .collect()
    }

    /// Whether a scan is published and current, or one is still being made.
    pub(crate) async fn scan_turn(&self, config: &ScanConfig) -> ScanTurn {
        if let Some(data) = &self.scans {
            if let Some(turn) = data.scan_turn(ScanKeys::new(config).name()).await {
                return match turn {
                    ScanTurnReply::Fresh(fresh) => ScanTurn::Fresh {
                        id: fresh.id,
                        remaining: Duration::from_millis(fresh.remaining_ms),
                    },
                    ScanTurnReply::Wait(wait) => ScanTurn::Wait {
                        progress: wait.progress.filter(|id| !id.is_empty()),
                    },
                };
            }
        }
        let Backend::Redis(redis) = &self.backend else {
            return ScanTurn::Unavailable;
        };
        let keys = ScanKeys::new(config);
        let script = Script::new(TURN_SCRIPT);
        let mut invocation = script.prepare_invoke();
        invocation.key(&keys.fresh).key(&keys.progress_id);
        let Some(reply) = redis.invoke::<Vec<String>>(&invocation, OP_TIMEOUT).await else {
            return ScanTurn::Unavailable;
        };
        match reply.as_slice() {
            [state, ttl, id] if state == "fresh" => ScanTurn::Fresh {
                id: id.clone(),
                remaining: Duration::from_millis(ttl.parse().unwrap_or(0)),
            },
            [state, progress] if state == "wait" => ScanTurn::Wait {
                progress: non_empty(progress),
            },
            _ => ScanTurn::Wait { progress: None },
        }
    }

    /// The club list saved by the scan in progress for this scan window.
    pub(crate) async fn scan_in_progress(&self, config: &ScanConfig) -> Option<ScanInProgress> {
        if let Some(data) = &self.scans {
            if let Some(found) = data.scan_in_progress(ScanKeys::new(config).name()).await {
                return found;
            }
        }
        self.get_within(&ScanKeys::new(config).progress, SNAPSHOT_TIMEOUT)
            .await
    }

    /// The scan last published for this scan window.
    pub(crate) async fn published_scan(&self, config: &ScanConfig) -> Option<PublishedScan> {
        if let Some(data) = &self.scans {
            if let Some(found) = data.published_scan(ScanKeys::new(config).name()).await {
                return found;
            }
        }
        self.get_within(&ScanKeys::new(config).latest, SNAPSHOT_TIMEOUT)
            .await
    }
}

/// Where the published scan stands, for an instance that follows it.
pub(crate) enum ScanTurn {
    /// No Redis, or it didn't answer: keep the current pool.
    Unavailable,
    /// A scan is being made: check again shortly. `progress` names its saved club list once it
    /// has one.
    Wait { progress: Option<String> },
    /// A scan was published and is current for `remaining`: load it if `id` is new.
    Fresh { id: String, remaining: Duration },
}

/// A scan's outcome as published under [`ScanKeys::latest`]: the listed clubs, or a message
/// that's safe to show visitors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishedScan {
    /// The listed clubs, or why the scan failed.
    pub outcome: Result<Vec<Circle>, String>,
}

/// The club list of a scan still being made, saved under [`ScanKeys::progress`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanInProgress {
    /// When the clubs were listed, in Unix milliseconds.
    pub listed_at_ms: u64,
    /// When the scan started, in Unix milliseconds; 0 for the listing time.
    #[serde(default)]
    pub started_at_ms: u64,
    /// The listed clubs.
    pub rows: Vec<Circle>,
}

impl ScanInProgress {
    /// A scan that started at `started` and listed `rows` at `at`.
    pub fn new(rows: Vec<Circle>, started: SystemTime, at: SystemTime) -> Self {
        Self {
            listed_at_ms: unix_millis(at),
            started_at_ms: unix_millis(started),
            rows,
        }
    }

    /// When the scan started.
    pub fn started(&self) -> SystemTime {
        let millis = match self.started_at_ms {
            0 => self.listed_at_ms,
            started => started,
        };
        UNIX_EPOCH + Duration::from_millis(millis)
    }

    /// Whether the list is less than `interval` old and from the same game month as `now`.
    pub fn is_current(&self, now: SystemTime, interval: Duration) -> bool {
        let listed = UNIX_EPOCH + Duration::from_millis(self.listed_at_ms);
        let Ok(age) = now.duration_since(listed) else {
            return false;
        };
        age < interval
            && game_month(DateTime::<Utc>::from(listed)) == game_month(DateTime::<Utc>::from(now))
    }
}

fn unix_millis(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Shared-cache keys for a scan window's published scan. See the crate README.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanKeys {
    /// Prefix of every key for this scan window.
    pub base: String,
    /// Held by the instance making the scan.
    pub lock: String,
    /// The current scan's ID, until the next scan is due.
    pub fresh: String,
    /// The last published [`PublishedScan`].
    pub latest: String,
    /// The [`ScanInProgress`] of the scan being made.
    pub progress: String,
    /// The ID of the scan in progress.
    pub progress_id: String,
}

impl ScanKeys {
    /// The keys for `config`'s scan window.
    pub fn new(config: &ScanConfig) -> Self {
        let mut base = format!(
            "{KEY_PREFIX}:scan:{}-{}-{}",
            config.rank_from, config.rank_to, config.max_details
        );
        if config.last_rank() > config.rank_to {
            base.push_str(&format!("-{}", config.last_rank()));
        }
        Self {
            lock: format!("{base}:lock"),
            fresh: format!("{base}:fresh"),
            latest: format!("{base}:latest"),
            progress: format!("{base}:progress"),
            progress_id: format!("{base}:progress-id"),
            base,
        }
    }

    /// The scan window's name: [`ScanKeys::base`] without the key prefix.
    pub fn name(&self) -> &str {
        self.base
            .strip_prefix(KEY_PREFIX)
            .and_then(|rest| rest.strip_prefix(":scan:"))
            .unwrap_or(&self.base)
    }
}

const TURN_SCRIPT: &str = r"
local ttl = redis.call('PTTL', KEYS[1])
if ttl > 0 then
  return {'fresh', tostring(ttl), redis.call('GET', KEYS[1])}
end
return {'wait', redis.call('GET', KEYS[2]) or ''}
";

const MEDIANS_SCRIPT: &str = r"
for i = 2, #ARGV, 2 do
  redis.call('HSET', KEYS[1], ARGV[i], ARGV[i + 1])
end
redis.call('PEXPIRE', KEYS[1], ARGV[1])
return 1
";

/// Figures from `INFO memory stats keyspace`, summed over every database.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RedisStats {
    pub(crate) keys: u64,
    pub(crate) expiring: u64,
    pub(crate) average_ttl: Duration,
    pub(crate) used_memory: u64,
    pub(crate) max_memory: u64,
    pub(crate) evicted: u64,
    pub(crate) expired: u64,
}

impl RedisStats {
    /// Reads `INFO` output. Missing fields count as zero; `average_ttl` is weighted by each
    /// database's keys with a TTL.
    pub(crate) fn parse(info: &str) -> Self {
        let mut stats = Self::default();
        let mut ttl_weighted = 0u128;
        for line in info.lines() {
            let Some((name, value)) = line.trim().split_once(':') else {
                continue;
            };
            let number = || value.parse::<u64>().unwrap_or(0);
            match name {
                "used_memory" => stats.used_memory = number(),
                "maxmemory" => stats.max_memory = number(),
                "evicted_keys" => stats.evicted = number(),
                "expired_keys" => stats.expired = number(),
                db if db.starts_with("db") => {
                    let field = |key: &str| {
                        value
                            .split(',')
                            .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
                            .and_then(|n| n.parse::<u64>().ok())
                            .unwrap_or(0)
                    };
                    let (keys, expires, avg_ttl) =
                        (field("keys"), field("expires"), field("avg_ttl"));
                    stats.keys += keys;
                    stats.expiring += expires;
                    ttl_weighted += u128::from(avg_ttl) * u128::from(expires);
                }
                _ => {}
            }
        }
        if stats.expiring > 0 {
            let average = ttl_weighted / u128::from(stats.expiring);
            stats.average_ttl = Duration::from_millis(u64::try_from(average).unwrap_or(u64::MAX));
        }
        stats
    }
}

fn redis_span(op: &'static str) -> Span {
    in_trace(|| {
        tracing::info_span!(
            "redis",
            otel.name = format!("redis {op}"),
            otel.kind = "client",
            db.system.name = "redis",
            db.operation.name = op,
            db.operation.batch.size = tracing::field::Empty,
        )
    })
}

fn observe(op: &'static str, started: Instant) {
    metrics::histogram!("redis_op_duration_seconds", "op" => op)
        .record(started.elapsed().as_secs_f64());
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis())
        .unwrap_or(u64::MAX)
        .max(1)
}

/// Shared-cache key for a club's details in a month (`None` = the current game month).
pub fn club_key(circle_id: u64, period: Option<Period>) -> String {
    format!("{KEY_PREFIX}:club:{circle_id}:{}", period_part(period))
}

/// Shared-cache key for the search total, which never expires.
pub fn searches_key() -> String {
    format!("{KEY_PREFIX}:searches")
}

fn medians_key(month: &str) -> String {
    format!("{KEY_PREFIX}:medians:{month}")
}

fn priors_key(month: &str) -> String {
    format!("{KEY_PREFIX}:priors:{month}")
}

fn period_part(period: Option<Period>) -> String {
    match period {
        None => "current".to_owned(),
        Some((year, month)) => format!("{year:04}-{month:02}"),
    }
}

fn kind(error: &redis::RedisError) -> String {
    format!("{:?}", error.kind())
}

// The first 128 bits of HMAC-SHA256: enough to avoid collisions, short enough for keys.
pub(crate) fn trainer_digest(secret: &KeySecret, viewer_id: u64) -> String {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.0.as_bytes()).expect("HMAC accepts any key length");
    mac.update(viewer_id.to_string().as_bytes());
    mac.finalize()
        .into_bytes()
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests;
