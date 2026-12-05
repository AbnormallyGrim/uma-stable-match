//! Club detail cache, read from the shared cache and stored by whoever fetches a club.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Utc};
use moka::future::Cache;
use moka::Expiry;
use serde::{Deserialize, Serialize};
use tracing::field::Empty;
use tracing::{Instrument, Span};
use uma_stable_match_scoring::{Club, MemberSnapshot};
use uma_stable_match_umamoe_client::{Circle, CircleRequest, CircleResponse, Priority};

use crate::calibration::club_median;
use crate::data_service::DataService;
use crate::pool::{last_month_rate, ClubPool, Period};
use crate::priors::{data_days, data_period, month_label, Priors, CLUB_BLEND_DAYS};
use crate::scanner::ScanConfig;
use crate::shared::{club_key, SharedCache};
use crate::source::{Source, SourceError};
use crate::timing::{utc_now, RefreshConfig};
use crate::traces::in_trace;

/// The club pool, shared between requests and the detail cache.
pub type SharedPool = Arc<RwLock<ClubPool>>;

/// How long a club's previous month, fetched for the club page, is kept.
pub const PREVIOUS_MONTH_TTL: Duration = Duration::from_secs(10 * 60);

// Most previous months kept at once.
const PREVIOUS_MONTH_CLUBS: u64 = 500;

const KEEP_AFTER_DUE: Duration = Duration::from_secs(24 * 60 * 60);
// Each load renews the whole month's medians, so they outlast any gap between loads.
const KEEP_MEDIANS: Duration = Duration::from_secs(4 * 24 * 60 * 60);

/// Detail cache settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetailConfig {
    /// Most bytes of club details kept in the cache, as weighed by [`club_weight`].
    pub max_bytes: u64,
    /// When each stored club is next due. Details stay in the shared cache a day longer.
    pub refresh: RefreshConfig,
    /// The scan window, which marks the lower-range clubs.
    pub scan: ScanConfig,
}

impl Default for DetailConfig {
    fn default() -> Self {
        Self {
            max_bytes: 32 * 1024 * 1024,
            refresh: RefreshConfig::default(),
            scan: ScanConfig::default(),
        }
    }
}

/// Shared, single-flight cache of club details. Clones share one cache.
#[derive(Clone)]
pub struct ClubDetails {
    inner: Arc<Inner>,
}

struct Inner {
    source: Source,
    cache: Cache<(u64, Option<Period>), Entry>,
    previous: Cache<(u64, Period), Arc<Club>>,
    period: RwLock<Option<Period>>,
    prior_period: RwLock<Option<Period>>,
    priors: Priors,
    pool: SharedPool,
    listed: RwLock<HashMap<u64, Circle>>,
    listing: RwLock<Option<(SystemTime, Option<String>)>>,
    shared: SharedCache,
    data: OnceLock<DataService>,
    timing: RefreshConfig,
    scan: ScanConfig,
}

#[derive(Clone)]
struct Entry {
    club: Arc<Club>,
    last_updated: Option<i64>,
    due_ms: i64,
}

/// Approximate bytes a club's details take in memory.
pub fn club_weight(club: &Club) -> u32 {
    let members: usize = club
        .members
        .iter()
        .map(|m| {
            m.daily_fans.capacity() * size_of::<i64>() + m.name.as_ref().map_or(0, String::capacity)
        })
        .sum();
    let bytes = size_of::<Entry>()
        + size_of::<Club>()
        + club.name.capacity()
        + club.comment.as_ref().map_or(0, String::capacity)
        + club.members.capacity() * size_of::<MemberSnapshot>()
        + members;
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

/// A club's details as stored in the shared cache under [`club_key`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredClub {
    /// The club and its members.
    pub club: Club,
    /// When uma.moe last updated it, in Unix seconds.
    pub last_updated: Option<i64>,
    /// When it's next due for a refresh, in Unix milliseconds.
    #[serde(default)]
    pub due_ms: Option<i64>,
}

impl StoredClub {
    /// When the shared cache drops it, in Unix milliseconds: a day past when it's next due. `None`
    /// if it doesn't say when it's due.
    pub fn expires_ms(&self) -> Option<i64> {
        let keep = i64::try_from(KEEP_AFTER_DUE.as_millis()).unwrap_or(i64::MAX);
        self.due_ms.map(|due| due.saturating_add(keep))
    }

    /// Whether it isn't due yet at `now`.
    pub fn is_current(&self, now: DateTime<Utc>) -> bool {
        self.due_ms.is_some_and(|due| due > now.timestamp_millis())
    }

    /// When it's next due, if it says.
    pub fn due(&self) -> Option<DateTime<Utc>> {
        DateTime::from_timestamp_millis(self.due_ms?)
    }
}

impl From<StoredClub> for Entry {
    fn from(stored: StoredClub) -> Self {
        Self {
            club: Arc::new(stored.club),
            last_updated: stored.last_updated,
            due_ms: stored.due_ms.unwrap_or(0),
        }
    }
}

struct UntilDue;

impl UntilDue {
    fn remaining(&self, entry: &Entry) -> Option<Duration> {
        let left = entry.due_ms - utc_now().timestamp_millis();
        Some(Duration::from_millis(u64::try_from(left).unwrap_or(0)))
    }
}

impl Expiry<(u64, Option<Period>), Entry> for UntilDue {
    fn expire_after_create(
        &self,
        _: &(u64, Option<Period>),
        entry: &Entry,
        _: Instant,
    ) -> Option<Duration> {
        self.remaining(entry)
    }

    fn expire_after_update(
        &self,
        _: &(u64, Option<Period>),
        entry: &Entry,
        _: Instant,
        _: Option<Duration>,
    ) -> Option<Duration> {
        self.remaining(entry)
    }
}

impl std::fmt::Debug for ClubDetails {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClubDetails")
            .field("cached", &self.cached_clubs())
            .finish_non_exhaustive()
    }
}

impl ClubDetails {
    /// Builds the cache.
    pub fn new(source: impl Into<Source>, pool: SharedPool, config: DetailConfig) -> Self {
        Self::with_shared(source, pool, config, SharedCache::none())
    }

    /// Like [`ClubDetails::new`], reading clubs from `shared` before the source and storing each
    /// fetched club in it.
    pub fn with_shared(
        source: impl Into<Source>,
        pool: SharedPool,
        config: DetailConfig,
        shared: SharedCache,
    ) -> Self {
        let cache = Cache::builder()
            .max_capacity(config.max_bytes)
            .weigher(|_, entry: &Entry| club_weight(&entry.club))
            .expire_after(UntilDue)
            .build();
        Self {
            inner: Arc::new(Inner {
                source: source.into(),
                cache,
                period: RwLock::new(None),
                prior_period: RwLock::new(None),
                priors: Priors::default(),
                pool,
                listed: RwLock::new(HashMap::new()),
                listing: RwLock::new(None),
                timing: config.refresh,
                scan: config.scan,
                previous: Cache::builder()
                    .max_capacity(PREVIOUS_MONTH_CLUBS)
                    .time_to_live(PREVIOUS_MONTH_TTL)
                    .build(),
                shared,
                data: OnceLock::new(),
            }),
        }
    }

    /// Asks `data` for clubs before the shared cache. Whatever it doesn't answer, or every club
    /// while it's failing, is read from the shared cache as before. Has no effect once set.
    pub fn with_data_service(self, data: DataService) -> Self {
        self.inner.data.set(data).ok();
        self
    }

    /// A club's details, from memory, else the shared cache whatever their age, else fetched in
    /// the given lane. Concurrent calls for one club share a single fetch. Failed fetches aren't
    /// cached.
    pub async fn get(
        &self,
        circle_id: u64,
        priority: Priority,
    ) -> Result<Arc<Club>, Arc<SourceError>> {
        let span = in_trace(|| tracing::info_span!("club details", circle_id, source = Empty));
        self.load(circle_id, priority).instrument(span).await
    }

    async fn load(
        &self,
        circle_id: u64,
        priority: Priority,
    ) -> Result<Arc<Club>, Arc<SourceError>> {
        let inner = &self.inner;
        let period = self.period();
        if let Some(entry) = inner.cache.get(&(circle_id, period)).await {
            count_detail("memory");
            return Ok(entry.club);
        }
        inner
            .cache
            .try_get_with((circle_id, period), async {
                let answer = match data(inner) {
                    Some(data) => data.clubs(&[circle_id], period).await,
                    None => None,
                };
                // With the club data in the data service, its answer is the one: a club it
                // doesn't have is fetched, not read from Redis.
                let authoritative = answer.is_some() && in_tables(inner);
                let from_data = answer
                    .and_then(|mut found| found.remove(&circle_id))
                    .map(|stored| (stored, "data_service"));
                let found = match from_data {
                    Some(found) => Some(found),
                    None if authoritative => None,
                    None => inner
                        .shared
                        .get::<StoredClub>(&club_key(circle_id, period))
                        .await
                        .map(|stored| (stored, "redis")),
                };
                if let Some((mut stored, from)) = found {
                    count_detail(from);
                    record_median(inner, &stored.club, circle_id, period).await;
                    let now = utc_now();
                    if !stored.is_current(now) {
                        stored.due_ms = Some(recheck_at(inner, now));
                    }
                    return Ok(Entry::from(stored));
                }
                fetch(inner, circle_id, period, priority).await
            })
            .await
            .map(|entry| entry.club)
    }

    /// When the source last updated a cached club, if it said.
    pub async fn last_updated(&self, circle_id: u64) -> Option<DateTime<Utc>> {
        let entry = self.inner.cache.get(&(circle_id, self.period())).await?;
        DateTime::from_timestamp(entry.last_updated?, 0)
    }

    /// Stores a club fetched from the source: fills in missing club information from the listing,
    /// blends in priors early in the month, records its exact median, and keeps it in memory and
    /// the shared cache until a day past its next refresh. Returns the club and when it's due.
    pub async fn store_fetched(
        &self,
        circle_id: u64,
        response: CircleResponse,
    ) -> (Arc<Club>, DateTime<Utc>) {
        let inner = &self.inner;
        let period = self.period();
        count_detail(inner.source.name());
        let entry = store(inner, circle_id, period, response).await;
        let due = DateTime::from_timestamp_millis(entry.due_ms).unwrap_or_else(utc_now);
        inner.cache.insert((circle_id, period), entry.clone()).await;
        (entry.club, due)
    }

    /// Drops a club from memory, the shared cache and the data service, such as one the source no
    /// longer has.
    pub async fn forget(&self, circle_id: u64) {
        let period = self.period();
        self.inner.cache.invalidate(&(circle_id, period)).await;
        self.inner.shared.delete(&club_key(circle_id, period)).await;
        if let Some(data) = data(&self.inner) {
            data.delete_clubs(period, &[circle_id]).await;
        }
    }

    /// When a club is next due: from memory, else from the shared cache.
    pub async fn due(&self, circle_id: u64) -> Option<DateTime<Utc>> {
        let period = self.period();
        let due_ms = match self.inner.cache.get(&(circle_id, period)).await {
            Some(entry) => entry.due_ms,
            None => {
                let kept = match self.inner.shared.club_tables() {
                    Some(data) => data
                        .clubs(&[circle_id], period)
                        .await
                        .map(|mut found| found.remove(&circle_id)),
                    None => None,
                };
                match kept {
                    Some(stored) => stored?.due_ms?,
                    None => {
                        let key = club_key(circle_id, period);
                        self.inner.shared.get::<StoredClub>(&key).await?.due_ms?
                    }
                }
            }
        };
        DateTime::from_timestamp_millis(due_ms)
    }

    /// A club's monthly rank in the listing, if it's listed.
    pub fn listed_rank(&self, circle_id: u64) -> Option<u32> {
        read(&self.inner.listed)
            .get(&circle_id)
            .and_then(|c| c.monthly_rank)
            .and_then(|r| u32::try_from(r).ok())
    }

    /// A club's details, only if they're cached.
    pub async fn cached(&self, circle_id: u64) -> Option<Arc<Club>> {
        self.inner
            .cache
            .get(&(circle_id, self.period()))
            .await
            .map(|entry| entry.club)
    }

    /// A club's details if they're cached or current in the shared cache. Never calls the source.
    pub async fn loaded(&self, circle_id: u64) -> Option<Arc<Club>> {
        match self.cached(circle_id).await {
            Some(club) => Some(club),
            None => self.load_shared(&[circle_id]).await.pop(),
        }
    }

    /// Whether a club's details for `period`, an earlier month, are kept from
    /// [`ClubDetails::previous_month`].
    pub fn has_previous_month(&self, circle_id: u64, period: Period) -> bool {
        self.inner.previous.contains_key(&(circle_id, period))
    }

    /// A club's details for `period`, an earlier month, fetched in the interactive lane and kept
    /// in memory for [`PREVIOUS_MONTH_TTL`]. Concurrent calls share one fetch, and failures aren't
    /// kept.
    pub async fn previous_month(
        &self,
        circle_id: u64,
        period: Period,
    ) -> Result<Arc<Club>, Arc<SourceError>> {
        let source = &self.inner.source;
        self.inner
            .previous
            .try_get_with((circle_id, period), async {
                let (year, month) = period;
                let request = CircleRequest::by_circle_id(circle_id).for_month(year, month);
                let response = source.club(&request, Priority::Interactive).await?;
                Ok(Arc::new(Club::from(response)))
            })
            .await
    }

    pub(crate) async fn load_shared(&self, ids: &[u64]) -> Vec<Arc<Club>> {
        let inner = &self.inner;
        let period = self.period();
        let answer = match data(inner) {
            Some(data) => data.clubs(ids, period).await,
            None => None,
        };
        // With the club data in the data service, clubs it doesn't have aren't read from Redis.
        let authoritative = answer.is_some() && in_tables(inner);
        let mut from_data = answer.unwrap_or_default();
        let rest: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| !authoritative && !from_data.contains_key(id))
            .collect();
        let keys: Vec<String> = rest.iter().map(|&id| club_key(id, period)).collect();
        let mut from_redis: HashMap<u64, StoredClub> = rest
            .into_iter()
            .zip(inner.shared.get_many::<StoredClub>(&keys).await)
            .filter_map(|(id, stored)| Some((id, stored?)))
            .collect();
        let now = utc_now();
        let mut clubs = Vec::new();
        let mut medians = Vec::new();
        for &circle_id in ids {
            let (mut stored, from) = match from_data.remove(&circle_id) {
                Some(stored) => (stored, "data_service"),
                None => match from_redis.remove(&circle_id) {
                    Some(stored) => (stored, "redis"),
                    None => continue,
                },
            };
            if !stored.is_current(now) {
                stored.due_ms = Some(recheck_at(inner, now));
            }
            count_detail(from);
            if let Some(median) =
                club_median(&stored.club).filter(|_| is_listed_month(inner, &stored.club))
            {
                medians.push((circle_id, median));
            }
            let entry = inner
                .cache
                .entry((circle_id, period))
                .or_insert(Entry::from(stored))
                .await
                .into_value();
            clubs.push(entry.club);
        }
        // One batch, as each update recalibrates and re-sorts the whole pool.
        record_medians(inner, medians, period).await;
        clubs
    }

    /// The month whose details are fetched and served: `None` for the current game month.
    pub fn period(&self) -> Option<Period> {
        *read(&self.inner.period)
    }

    /// Switches to another month's details. Details cached for other months are ignored.
    pub fn set_period(&self, period: Option<Period>) {
        *write(&self.inner.period) = period;
    }

    /// The month whose paces stand in while the listed month has too little data: the previous
    /// game month on its first two days, else `None`.
    pub fn prior_period(&self) -> Option<Period> {
        *read(&self.inner.prior_period)
    }

    pub(crate) fn set_prior_period(&self, period: Option<Period>) {
        *write(&self.inner.prior_period) = period;
    }

    /// Keeps the pool's exact medians as last month's club priors, for a pool about to be
    /// replaced by one for the month after `period`.
    pub(crate) fn keep_club_priors(&self, period: Period) {
        let medians: Vec<(u64, f64)> = read(&self.inner.pool).known_exact_medians().collect();
        self.inner.priors.set_club_medians(period, medians);
    }

    pub(crate) async fn settle(&self) {
        self.inner.cache.run_pending_tasks().await;
    }

    /// Approximate number of cached clubs.
    pub fn cached_clubs(&self) -> u64 {
        self.inner.cache.entry_count()
    }

    /// Approximate bytes of cached club details, as weighed by [`club_weight`].
    pub fn cached_bytes(&self) -> u64 {
        self.inner.cache.weighted_size()
    }

    /// The data service, if clubs are asked for there first.
    pub(crate) fn data_service(&self) -> Option<&DataService> {
        self.inner.data.get()
    }

    /// The shared cache clubs are read from and stored in.
    pub fn shared(&self) -> &SharedCache {
        &self.inner.shared
    }

    /// The pool that loads write exact medians into.
    pub fn pool(&self) -> &SharedPool {
        &self.inner.pool
    }

    /// Replaces the shared pool, such as after a scan.
    pub fn replace_pool(&self, pool: ClubPool) {
        *write(&self.inner.pool) = pool;
    }

    pub(crate) fn listing(&self) -> Option<(SystemTime, Option<String>)> {
        read(&self.inner.listing).clone()
    }

    pub(crate) fn set_listing(&self, at: SystemTime, month: Option<String>) {
        *write(&self.inner.listing) = Some((at, month));
    }

    /// Replaces the listed rows used when a club's details come back without club information.
    pub fn set_listed(&self, rows: impl IntoIterator<Item = (u64, Circle)>) {
        *write(&self.inner.listed) = rows.into_iter().collect();
    }

    /// Cached clubs that are still in the pool, best rank first.
    pub fn cached_in_pool(&self) -> Vec<Arc<Club>> {
        let period = self.period();
        let pool = read(&self.inner.pool);
        let mut clubs: Vec<Arc<Club>> = self
            .inner
            .cache
            .iter()
            .filter(|(key, _)| key.1 == period && pool.contains(key.0))
            .map(|(_, entry)| entry.club)
            .collect();
        clubs.sort_by_key(|c| (c.monthly_rank.unwrap_or(u32::MAX), c.circle_id));
        clubs
    }

    /// Copies the current pool's exact medians into `pool`, such as a freshly scanned one for the
    /// same month. Returns how many were set.
    pub fn carry_exact_medians(&self, pool: &mut ClubPool) -> usize {
        let medians: Vec<(u64, f64)> = read(&self.inner.pool).known_exact_medians().collect();
        pool.set_exact_medians(medians)
    }

    /// Copies the exact medians stored in the shared cache for the listed month into the pool,
    /// for clubs it has none for, such as after a restart. Returns how many were set.
    pub async fn restore_shared_medians(&self) -> usize {
        let Some(month) = listed_month(&self.inner) else {
            return 0;
        };
        let stored = self.inner.shared.medians(&month).await;
        if stored.is_empty() || listed_month(&self.inner).as_ref() != Some(&month) {
            return 0;
        }
        let mut pool = write(&self.inner.pool);
        let missing: Vec<(u64, f64)> = stored
            .into_iter()
            .filter(|(id, _)| pool.contains(*id) && !pool.has_exact_median(*id))
            .collect();
        pool.set_exact_medians(missing)
    }

    /// Copies the exact medians of cached clubs into `pool`, such as a freshly scanned one.
    /// Returns how many were set.
    pub fn restore_exact_medians(&self, pool: &mut ClubPool) -> usize {
        let period = self.period();
        pool.set_exact_medians(
            self.inner
                .cache
                .iter()
                .filter(|(key, entry)| key.1 == period && is_listed_month(&self.inner, &entry.club))
                .filter_map(|(key, entry)| club_median(&entry.club).map(|m| (key.0, m))),
        )
    }
}

async fn fetch(
    inner: &Inner,
    circle_id: u64,
    period: Option<Period>,
    priority: Priority,
) -> Result<Entry, SourceError> {
    let mut request = CircleRequest::by_circle_id(circle_id);
    if let Some((year, month)) = period {
        request = request.for_month(year, month);
    }
    let response = inner
        .source
        .club(&request, priority)
        .await
        .inspect_err(|_| {
            count_detail("error");
        })?;
    count_detail(inner.source.name());
    Ok(store(inner, circle_id, period, response).await)
}

async fn store(
    inner: &Inner,
    circle_id: u64,
    period: Option<Period>,
    mut response: CircleResponse,
) -> Entry {
    if response.circle.circle_id == 0 {
        if let Some(listed) = read(&inner.listed).get(&circle_id) {
            response.circle = listed.clone();
        }
    }
    let last_updated = response
        .circle
        .last_updated
        .as_deref()
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.timestamp());
    let mut club = Club::from(response);
    if club.circle_id == 0 {
        club.circle_id = circle_id;
    }
    if data_days(&club) < CLUB_BLEND_DAYS {
        blend_in_priors(inner, circle_id, period, &mut club).await;
    }
    record_median(inner, &club, circle_id, period).await;
    let now = utc_now();
    let mut due = inner.timing.next_refresh(
        last_updated.and_then(|t| DateTime::from_timestamp(t, 0)),
        now,
    );
    if inner.scan.is_lower(listed_rank(inner, circle_id)) {
        due += inner.timing.lower_delay;
    }
    let keep = due.signed_duration_since(now).to_std().unwrap_or_default() + KEEP_AFTER_DUE;
    let stored = StoredClub {
        club,
        last_updated,
        due_ms: Some(due.timestamp_millis()),
    };
    let kept = match data(inner) {
        Some(data) => data.put_clubs(period, std::slice::from_ref(&stored)).await,
        None => false,
    };
    // With the club data in the data service, Redis is written only when it didn't take it.
    if !(kept && in_tables(inner)) {
        inner
            .shared
            .set(&club_key(circle_id, period), &stored, keep)
            .await;
    }
    Entry::from(stored)
}

// Early in a month a club's details roll over from last month's: keeps those members' paces as
// priors, then gives this month's members theirs.
async fn blend_in_priors(inner: &Inner, circle_id: u64, period: Option<Period>, club: &mut Club) {
    let previous = match inner.cache.get(&(circle_id, period)).await {
        Some(entry) => Some(entry.club),
        None => inner
            .shared
            .get::<StoredClub>(&club_key(circle_id, period))
            .await
            .map(|stored| Arc::new(stored.club)),
    };
    if let Some(previous) = previous.filter(|p| data_period(p) < data_period(club)) {
        inner
            .priors
            .capture(&inner.shared, circle_id, &previous)
            .await;
    }
    let fallback = read(&inner.listed).get(&circle_id).and_then(|c| {
        let members = u32::try_from(c.member_count?).ok()?;
        last_month_rate(c.last_month_point?, members, utc_now())
    });
    inner
        .priors
        .attach(&inner.shared, circle_id, club, fallback)
        .await;
}

// The data service clubs are read from and written to, if any.
fn data(inner: &Inner) -> Option<&DataService> {
    inner.data.get().or_else(|| inner.shared.club_tables())
}

// Whether the data service keeps the club data (`TABLES=clubs`), so its answers are the only ones.
fn in_tables(inner: &Inner) -> bool {
    inner.shared.club_tables().is_some()
}

fn listed_rank(inner: &Inner, circle_id: u64) -> u32 {
    read(&inner.listed)
        .get(&circle_id)
        .and_then(|c| c.monthly_rank)
        .and_then(|r| u32::try_from(r).ok())
        .unwrap_or(u32::MAX)
}

// When a due copy served from the shared cache leaves memory, so a newer one is read.
fn recheck_at(inner: &Inner, now: DateTime<Utc>) -> i64 {
    (now + inner.timing.retry).timestamp_millis()
}

fn count_detail(source: &'static str) {
    metrics::counter!("club_detail_lookups_total", "source" => source).increment(1);
    Span::current().record("source", source);
}

async fn record_median(inner: &Inner, club: &Club, circle_id: u64, period: Option<Period>) {
    if !is_listed_month(inner, club) {
        return;
    }
    if let Some(median) = club_median(club) {
        record_medians(inner, vec![(circle_id, median)], period).await;
    }
}

// Into the pool and the shared cache, so a restarted instance starts with them.
async fn record_medians(inner: &Inner, medians: Vec<(u64, f64)>, period: Option<Period>) {
    if *read(&inner.period) != period {
        return;
    }
    write(&inner.pool).set_exact_medians(medians.iter().copied());
    if let Some(month) = listed_month(inner) {
        inner
            .shared
            .store_medians(&month, &medians, KEEP_MEDIANS)
            .await;
    }
}

fn listed_month(inner: &Inner) -> Option<String> {
    read(&inner.listing).as_ref()?.1.clone()
}

// Details still from last month don't give this month's pool a median.
fn is_listed_month(inner: &Inner, club: &Club) -> bool {
    match (listed_month(inner), data_period(club)) {
        (Some(listed), Some(period)) => listed == month_label(period),
        _ => true,
    }
}

fn read<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|e| e.into_inner())
}

fn write<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests;
