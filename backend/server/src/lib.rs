#![doc = include_str!("../README.md")]

mod api_error;
mod app;
mod applicants;
mod applications;
mod cache;
mod calibration;
mod club;
mod config;
mod data_service;
mod deck_collection;
mod deck_planner;
mod deck_service;
mod details;
mod discord_clubs;
mod features;
mod feedback;
mod frontend;
mod human;
mod limits;
mod logging;
mod pace;
mod pool;
mod preload;
mod priors;
mod recommendations;
mod run;
mod scanner;
mod scheduler;
mod sentry_setup;
mod shared;
mod source;
mod telemetry;
mod timing;
mod traces;
mod trainers;
mod website;

pub use app::{app, app_with_features, app_with_routes, router, status_router, AppState};
pub use applications::Applications;
pub use cache::{Cache, CacheStatus, ScanFailure, ScanPhase, ScanProgress, Snapshot};
pub use calibration::{club_median, Calibration, MIN_CALIBRATION_SAMPLES};
pub use config::{
    Config, ConfigError, UmaMoeConfig, DEFAULT_DETAIL_CACHE_MB,
    DEFAULT_DISCORD_REQUESTS_PER_MINUTE, DEFAULT_DISCORD_SIGN_INS_PER_HOUR, DEFAULT_HOST,
    DEFAULT_PORT, DEFAULT_RATE_LIMIT_PER_MINUTE, DEFAULT_SCAN_INTERVAL_MINUTES,
    DEFAULT_TRAINER_LOOKUPS_PER_MINUTE,
};
pub use data_service::{
    DataService, DataServiceConfig, DataServiceError, DataServiceToken, DataServiceUrl,
};
pub use deck_collection::{DeckCollections, COLLECTION_MAX_BYTES, COLLECTION_PATH};
pub use deck_planner::{DeckPlanner, PublishToken, PUBLISH_MAX_BYTES, PUBLISH_PATH};
pub use deck_service::{
    DeckService, DeckServiceConfig, DeckServiceToken, DeckServiceUrl, CMS_PATH, DECK_MAX_BYTES,
    DECK_PATH,
};
pub use details::{club_weight, ClubDetails, DetailConfig, SharedPool, StoredClub};
pub use discord_clubs::club_lookup;
pub use features::Features;
pub use feedback::{
    router as feedback_router, Feedback, FeedbackLimits, FeedbackWebhooks, WebhookUrl,
    FEEDBACK_PATH, MESSAGE_MAX,
};
pub use frontend::{CONTENT_SECURITY, CONTENT_SECURITY_WITH_ANALYTICS};
pub use human::{HumanCheck, SigningKey, TurnstileSecret, TOKEN_COOKIE, TOKEN_LIFETIME};
pub use limits::{limit_discord, RateLimits};
pub use logging::{init_logging, InvalidLogFormat, LogFormat};
pub use pace::{
    ExcludedTrainers, PaceError, PaceLookup, TrainerPace, DEFAULT_PACE_TTL, MAX_PRIOR_RATIO,
    TRAINER_BLEND_DAYS, TRAINER_PRIOR_K,
};
pub use pool::{
    elapsed_days, game_month, game_month_start, is_early_month, join_style_bit, jst,
    last_month_rate, mentions_discord, previous_game_month, previous_game_month_days, raw_rate,
    ClubPool, ListedClub, Period, ShortlistFilter, DEFAULT_SHORTLIST_SIZE, EARLY_MONTH_DAYS,
    TARGET_MEDIAN_RATIO,
};
pub use priors::{CLUB_BLEND_DAYS, CLUB_PRIOR_K};
pub use recommendations::MatchSettings;
pub use run::{run, with_club_tables, RunError};
pub use scanner::{install, load_scan, Installed, Scan, ScanConfig, ScanError};
pub use scheduler::follow_scans;
pub use sentry_setup::init_sentry;
pub use shared::{
    club_key, searches_key, KeySecret, PublishedScan, RedisUrl, ScanInProgress, ScanKeys,
    SharedCache, SharedCacheError,
};
pub use source::{ClubSource, Source, SourceError, SourceFuture, UmaMoeSource};
pub use telemetry::{install_metrics, metrics_router, record_background};
pub use timing::{utc_now, RefreshConfig};
pub use traces::{TraceExport, TraceExportError};
pub use trainers::trainer_lookup;
pub use website::{content_security as website_content_security, Website};
