//! Server settings.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use uma_stable_match_discord::{
    ApplicationId, BotToken, ClientSecret, DiscordConfig, PublicKey, PublicUrl,
    SigningKey as DiscordSigningKey,
};
use uma_stable_match_umamoe_client::{ApiKey, ClientConfig};

use crate::data_service::{DataServiceConfig, DataServiceToken, DataServiceUrl};
use crate::deck_planner::PublishToken;
use crate::deck_service::{DeckServiceConfig, DeckServiceToken, DeckServiceUrl};
use crate::features::Features;
use crate::feedback::{FeedbackWebhooks, WebhookUrl};
use crate::human::{HumanCheck, SigningKey, TurnstileSecret};
use crate::pace::{ExcludedTrainers, DEFAULT_PACE_TTL};
use crate::recommendations::MatchSettings;
use crate::scanner::ScanConfig;
use crate::shared::{KeySecret, RedisUrl};
use crate::website::Website;

/// Address the server listens on when `HOST` isn't set.
pub const DEFAULT_HOST: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// Port the server listens on when `PORT` isn't set.
pub const DEFAULT_PORT: u16 = 8080;

/// Recommendation requests per visitor per minute when `RATE_LIMIT_PER_MINUTE` isn't set.
pub const DEFAULT_RATE_LIMIT_PER_MINUTE: u32 = 30;

/// Uncached trainer lookups per visitor per minute when `TRAINER_LOOKUPS_PER_MINUTE` isn't set.
pub const DEFAULT_TRAINER_LOOKUPS_PER_MINUTE: u32 = 10;

/// Discord route requests per visitor per minute when `DISCORD_REQUESTS_PER_MINUTE` isn't set.
pub const DEFAULT_DISCORD_REQUESTS_PER_MINUTE: u32 = 30;

/// Trips to and from Discord per visitor per hour when `DISCORD_SIGN_INS_PER_HOUR` isn't set.
pub const DEFAULT_DISCORD_SIGN_INS_PER_HOUR: u32 = 10;

/// How long a saved scan in progress stays usable, in minutes, when `SCAN_INTERVAL_MINUTES` isn't
/// set.
pub const DEFAULT_SCAN_INTERVAL_MINUTES: u32 = 180;

/// Megabytes of club details kept in memory when `DETAIL_CACHE_MB` isn't set.
pub const DEFAULT_DETAIL_CACHE_MB: u32 = 256;

/// uma.moe settings, for [`UmaMoeSource`](crate::UmaMoeSource). `Debug` output redacts the API key.
#[derive(Debug, Clone)]
pub struct UmaMoeConfig {
    /// uma.moe API key, from `UMAMOE_API_KEY`.
    pub api_key: ApiKey,
    /// uma.moe base URL override, from `UMAMOE_BASE_URL`.
    pub base_url: Option<String>,
}

impl UmaMoeConfig {
    /// Reads settings from environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads settings through `lookup`. Blank values count as unset.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = trimmed(lookup);
        Ok(Self {
            api_key: get("UMAMOE_API_KEY")
                .map(ApiKey::new)
                .ok_or(ConfigError::MissingApiKey)?,
            base_url: get("UMAMOE_BASE_URL"),
        })
    }

    /// Client settings with this key and base URL.
    pub fn client_config(&self) -> ClientConfig {
        let mut config = ClientConfig::new(self.api_key.clone());
        if let Some(base_url) = &self.base_url {
            config.base_url = base_url.clone();
        }
        config
    }
}

/// Server settings that don't depend on the data source.
#[derive(Debug, Clone)]
pub struct Config {
    /// Listen address, from `HOST` and `PORT`.
    pub bind_addr: SocketAddr,
    /// Scan settings, from `SCAN_RANK_FROM`, `SCAN_RANK_TO` and `SCAN_MAX_DETAILS`.
    pub scan: ScanConfig,
    /// How long a saved scan in progress stays usable, from `SCAN_INTERVAL_MINUTES`.
    pub scan_interval: Option<Duration>,
    /// When a club this server fetches is due again, from `DETAIL_CACHE_MINUTES`. `None` follows
    /// uma.moe's daily update.
    pub detail_cache: Option<Duration>,
    /// Most megabytes of club details kept in memory, from `DETAIL_CACHE_MB`.
    pub detail_cache_mb: u32,
    /// Shortlist settings, from `SHORTLIST_SIZE`.
    pub matching: MatchSettings,
    /// How long a trainer's pace is reused, from `TRAINER_CACHE_MINUTES`.
    pub trainer_cache: Duration,
    /// Recommendation requests per visitor per minute, from `RATE_LIMIT_PER_MINUTE`.
    pub rate_limit_per_minute: u32,
    /// Uncached trainer lookups per visitor per minute, from `TRAINER_LOOKUPS_PER_MINUTE`.
    pub trainer_lookups_per_minute: u32,
    /// Discord route requests per visitor per minute, from `DISCORD_REQUESTS_PER_MINUTE`.
    pub discord_requests_per_minute: u32,
    /// Trips to and from Discord per visitor per hour, from `DISCORD_SIGN_INS_PER_HOUR`.
    pub discord_sign_ins_per_hour: u32,
    /// Whether to identify visitors by `X-Forwarded-For`, from `TRUST_FORWARDED_FOR`.
    pub trust_forwarded_for: bool,
    /// Features that are switched on, from `ENABLE_JAPANESE`, `WEB_ANALYTICS_TOKEN` and
    /// `ENABLE_DECK_PLANNER`.
    pub features: Features,
    /// Built frontend to serve, from `FRONTEND_DIR`. `None` serves only the API.
    pub frontend_dir: Option<PathBuf>,
    /// Website to serve on its own host name, from `SITE_HOST` and `SITE_DIR`. `None` serves none.
    pub website: Option<Website>,
    /// Redis to share caches with other instances, from `REDIS_URL`. `None` keeps everything local.
    pub redis_url: Option<RedisUrl>,
    /// Secret for hashing trainer IDs and Discord IDs, from `REDIS_KEY_SECRET`. Set whenever
    /// `redis_url` is, and without it when the data service keeps the data.
    pub redis_key_secret: Option<KeySecret>,
    /// The data service, asked for clubs before Redis, from `DATA_SERVICE_URL` and
    /// `DATA_SERVICE_TOKEN`. `None` reads Redis only.
    pub data_service: Option<DataServiceConfig>,
    /// Whether the data service keeps the club data (clubs, medians, priors, paces),
    /// from `TABLES` (a comma-separated list of `clubs`, `discord` and `scans`). Then that data
    /// is read from and written to the data service, and Redis only when it doesn't answer. Needs
    /// `DATA_SERVICE_URL`.
    pub club_tables: bool,
    /// Whether the data service keeps the Discord bot's data, from `TABLES` having `discord`.
    /// Then the bot's stores use it, and Redis for the calls it refuses. Needs
    /// `DATA_SERVICE_URL`.
    pub discord_tables: bool,
    /// Whether the data service keeps the published scans, from `TABLES` having `scans`. Then
    /// they're read there, and from Redis only when it doesn't answer. Needs `DATA_SERVICE_URL`.
    pub scan_tables: bool,
    /// Turnstile's site and secret keys and the token signing key, from `TURNSTILE_SITE_KEY`,
    /// `TURNSTILE_SECRET_KEY` and `TOKEN_SIGNING_KEY`. `None` turns the human check off.
    pub human: Option<(String, TurnstileSecret, SigningKey)>,
    /// Address to serve Prometheus metrics on, from `METRICS_ADDR`. `None` records no metrics.
    pub metrics_addr: Option<SocketAddr>,
    /// Trainer IDs left out of search metrics, from `METRICS_EXCLUDED_TRAINER_IDS`.
    pub excluded_trainers: ExcludedTrainers,
    /// The Discord application for club applications, from `DISCORD_APP_ID`,
    /// `DISCORD_PUBLIC_KEY`, `DISCORD_BOT_TOKEN` and `DISCORD_CLIENT_SECRET`, with
    /// `TOKEN_SIGNING_KEY` and `PUBLIC_URL`. `None` turns them off.
    pub discord: Option<DiscordConfig>,
    /// A Discord server that takes every club's applications, from `DISCORD_DEV_GUILD`, for
    /// trying them on one's own machine. Only allowed when `PUBLIC_URL` is a local address.
    pub discord_dev_guild: Option<u64>,
    /// The Discord webhooks the feedback form posts to, from `DISCORD_FEEDBACK_WEBHOOK_URL` and
    /// the optional `DISCORD_BUGS_WEBHOOK_URL` and `DISCORD_IDEAS_WEBHOOK_URL`. Needs the human check. `None` turns the form off.
    pub feedback_webhooks: Option<FeedbackWebhooks>,
    /// Address for calls from other services on the private network, from `PRIVATE_ADDR`: the
    /// Deck Planner's publish. Set with `deck_planner_publish_token`.
    pub private_addr: Option<SocketAddr>,
    /// Token a Deck Planner publish needs, from `DECK_PLANNER_PUBLISH_TOKEN`. Needs
    /// `PRIVATE_ADDR` and `DATA_SERVICE_URL`, which keeps what's published. `None` turns
    /// publishing off.
    pub deck_planner_publish_token: Option<PublishToken>,
    /// Where deck requests are sent, from `DECK_PLANNER_URL` and
    /// `DECK_PLANNER_TOKEN`. `None` turns deck requests off.
    pub deck_service: Option<DeckServiceConfig>,
}

const FEEDBACK_WEBHOOK: &str = "DISCORD_FEEDBACK_WEBHOOK_URL";
const BUGS_WEBHOOK: &str = "DISCORD_BUGS_WEBHOOK_URL";
const IDEAS_WEBHOOK: &str = "DISCORD_IDEAS_WEBHOOK_URL";

/// Invalid or missing settings.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// `UMAMOE_API_KEY` is missing or blank.
    #[error("UMAMOE_API_KEY is not set")]
    MissingApiKey,
    /// `HOST` isn't an IP address.
    #[error("HOST must be an IP address, got {0:?}")]
    InvalidHost(String),
    /// `PORT` isn't a port number from 1 to 65535.
    #[error("PORT must be a port number from 1 to 65535, got {0:?}")]
    InvalidPort(String),
    /// `FRONTEND_DIR` isn't a directory containing `index.html`.
    #[error("FRONTEND_DIR must be a directory containing index.html, got {0:?}")]
    InvalidFrontendDir(String),
    /// `SITE_HOST` and `SITE_DIR` aren't set together.
    #[error("SITE_HOST and SITE_DIR must be set together")]
    IncompleteWebsite,
    /// `SITE_HOST` isn't a host name.
    #[error("SITE_HOST must be a host name, such as example.com, got {0:?}")]
    InvalidSiteHost(String),
    /// `SITE_DIR` isn't a directory containing `index.html`.
    #[error("SITE_DIR must be a directory containing index.html, got {0:?}")]
    InvalidSiteDir(String),
    /// `REDIS_URL` isn't a `redis://` or `rediss://` URL. The value isn't shown, as it can hold a
    /// password.
    #[error("REDIS_URL must be a redis:// or rediss:// URL")]
    InvalidRedisUrl,
    /// `REDIS_URL` is set without `REDIS_KEY_SECRET`.
    #[error("REDIS_KEY_SECRET is required when REDIS_URL is set")]
    MissingRedisKeySecret,
    /// `DATA_SERVICE_URL` isn't an `http://` or `https://` URL.
    #[error("DATA_SERVICE_URL must be an http:// or https:// URL, got {0:?}")]
    InvalidDataServiceUrl(String),
    /// `DATA_SERVICE_URL` is set without a `DATA_SERVICE_TOKEN` of at least 32 characters, or the
    /// other way round. The token isn't shown.
    #[error(
        "DATA_SERVICE_URL and DATA_SERVICE_TOKEN (at least 32 characters) must be set together"
    )]
    IncompleteDataService,
    /// `TABLES` names a domain this doesn't know, or has `clubs` without `DATA_SERVICE_URL`.
    #[error("TABLES must be a comma-separated list of domains (clubs, discord and scans), and needs DATA_SERVICE_URL, got {0:?}")]
    InvalidTables(String),
    /// `REDIS_KEY_SECRET` is shorter than 32 characters. The value isn't shown.
    #[error("REDIS_KEY_SECRET must be at least 32 characters")]
    InvalidRedisKeySecret,
    /// `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` and `TOKEN_SIGNING_KEY` aren't set together.
    #[error("TURNSTILE_SITE_KEY, TURNSTILE_SECRET_KEY and TOKEN_SIGNING_KEY must be set together")]
    IncompleteHumanCheck,
    /// `TOKEN_SIGNING_KEY` is shorter than 32 characters. The value isn't shown.
    #[error("TOKEN_SIGNING_KEY must be at least 32 characters")]
    InvalidTokenSigningKey,
    /// `DISCORD_APP_ID`, `DISCORD_PUBLIC_KEY`, `DISCORD_BOT_TOKEN` and `DISCORD_CLIENT_SECRET`
    /// aren't set together.
    #[error(
        "DISCORD_APP_ID, DISCORD_PUBLIC_KEY, DISCORD_BOT_TOKEN and DISCORD_CLIENT_SECRET must be set together"
    )]
    IncompleteDiscord,
    /// `DISCORD_APP_ID` isn't a positive whole number.
    #[error("DISCORD_APP_ID must be a positive whole number, got {0:?}")]
    InvalidDiscordAppId(String),
    /// `DISCORD_PUBLIC_KEY` isn't a valid Ed25519 public key in hex.
    #[error(
        "DISCORD_PUBLIC_KEY must be the application's public key: 64 hex characters, got {0:?}"
    )]
    InvalidDiscordPublicKey(String),
    /// Discord is configured with nowhere to keep its data: neither `REDIS_URL` nor `TABLES`
    /// having `discord`, or without `REDIS_KEY_SECRET`.
    #[error("Discord applications need REDIS_URL, or TABLES with discord, and REDIS_KEY_SECRET: their data is kept there")]
    DiscordNeedsRedis,
    /// Discord is configured without `TOKEN_SIGNING_KEY`, which signs its sign-in cookies.
    #[error("Discord applications need TOKEN_SIGNING_KEY: it signs the sign-in cookies")]
    DiscordNeedsSigningKey,
    /// Discord is configured without `PUBLIC_URL`, which its sign-in redirects back to.
    #[error(
        "Discord applications need PUBLIC_URL, the site's address such as https://example.com"
    )]
    MissingPublicUrl,
    /// `PUBLIC_URL` isn't an `http` or `https` address without a path.
    #[error("PUBLIC_URL must be an address such as https://example.com, with no path, got {0:?}")]
    InvalidPublicUrl(String),
    /// `DISCORD_DEV_GUILD` isn't a positive whole number.
    #[error("DISCORD_DEV_GUILD must be a Discord server ID, got {0:?}")]
    InvalidDiscordDevGuild(String),
    /// `DISCORD_DEV_GUILD` is set without Discord, or with a `PUBLIC_URL` that isn't local.
    #[error("DISCORD_DEV_GUILD needs Discord set up and a PUBLIC_URL on localhost or 127.0.0.1")]
    DiscordDevGuildNeedsLocal,
    /// `METRICS_ADDR` isn't an IP address with a port from 1 to 65535.
    #[error("METRICS_ADDR must be an IP address and port, such as 127.0.0.1:9464, got {0:?}")]
    InvalidMetricsAddr(String),
    /// `METRICS_EXCLUDED_TRAINER_IDS` isn't a comma-separated list of trainer IDs. The value isn't
    /// shown, as it holds trainer IDs.
    #[error("METRICS_EXCLUDED_TRAINER_IDS must be a comma-separated list of trainer IDs")]
    InvalidExcludedTrainers,
    /// `WEB_ANALYTICS_TOKEN` has characters other than letters and digits. The value isn't shown.
    #[error("WEB_ANALYTICS_TOKEN must contain only letters and digits")]
    InvalidWebAnalyticsToken,
    /// A feedback webhook setting, named here, isn't a Discord webhook URL. The value isn't shown.
    #[error("{0} must be a https://discord.com/api/webhooks/ URL")]
    InvalidFeedbackWebhook(&'static str),
    /// `DISCORD_BUGS_WEBHOOK_URL` or `DISCORD_IDEAS_WEBHOOK_URL`, named here, is set without `DISCORD_FEEDBACK_WEBHOOK_URL`.
    #[error("{0} needs DISCORD_FEEDBACK_WEBHOOK_URL")]
    FeedbackOverrideWithoutWebhook(&'static str),
    /// `DISCORD_FEEDBACK_WEBHOOK_URL` is set without the human check.
    #[error("DISCORD_FEEDBACK_WEBHOOK_URL needs TURNSTILE_SITE_KEY, TURNSTILE_SECRET_KEY and TOKEN_SIGNING_KEY")]
    FeedbackNeedsHumanCheck,
    /// `DECK_PLANNER_PUBLISH_TOKEN` is shorter than 32 characters. The value isn't shown.
    #[error("DECK_PLANNER_PUBLISH_TOKEN must be at least 32 characters")]
    InvalidPublishToken,
    /// `DECK_PLANNER_PUBLISH_TOKEN` is set without `DATA_SERVICE_URL`.
    #[error("DECK_PLANNER_PUBLISH_TOKEN needs DATA_SERVICE_URL: published data is kept there")]
    PublishNeedsDataService,
    /// `PRIVATE_ADDR` and `DECK_PLANNER_PUBLISH_TOKEN` aren't set together.
    #[error("PRIVATE_ADDR and DECK_PLANNER_PUBLISH_TOKEN must be set together")]
    IncompletePublish,
    /// `PRIVATE_ADDR` isn't an IP address with a port from 1 to 65535.
    #[error("PRIVATE_ADDR must be an IP address and port, such as [::]:9465, got {0:?}")]
    InvalidPrivateAddr(String),
    /// `DECK_PLANNER_URL` isn't an `http://` or `https://` URL.
    #[error("DECK_PLANNER_URL must be an http:// or https:// URL, got {0:?}")]
    InvalidDeckServiceUrl(String),
    /// `DECK_PLANNER_TOKEN` is shorter than 32 characters. The value isn't shown.
    #[error("DECK_PLANNER_TOKEN must be at least 32 characters")]
    InvalidDeckServiceToken,
    /// `DECK_PLANNER_URL` and `DECK_PLANNER_TOKEN` aren't set together.
    #[error("DECK_PLANNER_URL and DECK_PLANNER_TOKEN must be set together")]
    IncompleteDeckService,
    /// A true-or-false setting is something else.
    #[error("{name} must be true or false, got {value:?}")]
    InvalidBool {
        /// Variable name.
        name: &'static str,
        /// Value that was set.
        value: String,
    },
    /// A numeric setting isn't a positive whole number.
    #[error("{name} must be a positive whole number, got {value:?}")]
    InvalidNumber {
        /// Variable name.
        name: &'static str,
        /// Value that was set.
        value: String,
    },
    /// The rank window is inverted.
    #[error("SCAN_RANK_FROM ({from}) must not be above SCAN_RANK_TO ({to})")]
    InvalidRankWindow {
        /// `SCAN_RANK_FROM`.
        from: u32,
        /// `SCAN_RANK_TO`.
        to: u32,
    },
    /// The lower range doesn't reach below the rank window.
    #[error("SCAN_LOWER_RANK_TO ({lower}) must be above SCAN_RANK_TO ({to})")]
    InvalidLowerRange {
        /// `SCAN_LOWER_RANK_TO`.
        lower: u32,
        /// `SCAN_RANK_TO`.
        to: u32,
    },
}

impl Config {
    /// The human check these settings describe.
    pub fn human_check(&self) -> HumanCheck {
        match &self.human {
            Some((site, secret, key)) => HumanCheck::new(site.clone(), secret.clone(), key.clone()),
            None => HumanCheck::default(),
        }
    }

    /// Reads settings from environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads settings through `lookup`. Blank values count as unset.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = trimmed(lookup);

        let host = match get("HOST") {
            None => DEFAULT_HOST,
            Some(value) => value.parse().map_err(|_| ConfigError::InvalidHost(value))?,
        };
        let port = match get("PORT") {
            None => DEFAULT_PORT,
            Some(value) => value
                .parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or(ConfigError::InvalidPort(value))?,
        };
        let bind_addr = SocketAddr::new(host, port);

        let number = |name: &'static str, default: u32| match get(name) {
            None => Ok(default),
            Some(value) => value
                .parse::<u32>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or(ConfigError::InvalidNumber { name, value }),
        };
        let defaults = ScanConfig::default();
        let scan = ScanConfig {
            rank_from: number("SCAN_RANK_FROM", defaults.rank_from)?,
            rank_to: number("SCAN_RANK_TO", defaults.rank_to)?,
            max_details: number("SCAN_MAX_DETAILS", defaults.max_details)?,
            lower_to: match get("SCAN_LOWER_RANK_TO") {
                None => None,
                Some(_) => Some(number("SCAN_LOWER_RANK_TO", 0)?),
            },
            ..defaults
        };
        let scan_interval = match get("SCAN_INTERVAL_MINUTES") {
            None => None,
            Some(_) => Some(Duration::from_secs(
                u64::from(number("SCAN_INTERVAL_MINUTES", 0)?) * 60,
            )),
        };
        let detail_cache = match get("DETAIL_CACHE_MINUTES") {
            None => None,
            Some(_) => Some(Duration::from_secs(
                u64::from(number("DETAIL_CACHE_MINUTES", 0)?) * 60,
            )),
        };
        let detail_cache_mb = number("DETAIL_CACHE_MB", DEFAULT_DETAIL_CACHE_MB)?;
        let match_defaults = MatchSettings::default();
        let matching = MatchSettings {
            shortlist_size: number("SHORTLIST_SIZE", match_defaults.shortlist_size as u32)?
                as usize,
        };
        let trainer_cache = Duration::from_secs(
            u64::from(number(
                "TRAINER_CACHE_MINUTES",
                (DEFAULT_PACE_TTL.as_secs() / 60) as u32,
            )?) * 60,
        );
        let rate_limit_per_minute = number("RATE_LIMIT_PER_MINUTE", DEFAULT_RATE_LIMIT_PER_MINUTE)?;
        let trainer_lookups_per_minute = number(
            "TRAINER_LOOKUPS_PER_MINUTE",
            DEFAULT_TRAINER_LOOKUPS_PER_MINUTE,
        )?;
        let discord_requests_per_minute = number(
            "DISCORD_REQUESTS_PER_MINUTE",
            DEFAULT_DISCORD_REQUESTS_PER_MINUTE,
        )?;
        let discord_sign_ins_per_hour = number(
            "DISCORD_SIGN_INS_PER_HOUR",
            DEFAULT_DISCORD_SIGN_INS_PER_HOUR,
        )?;
        let boolean = |name: &'static str| match get(name).as_deref() {
            None | Some("false") => Ok(false),
            Some("true") => Ok(true),
            Some(value) => Err(ConfigError::InvalidBool {
                name,
                value: value.to_owned(),
            }),
        };
        let trust_forwarded_for = boolean("TRUST_FORWARDED_FOR")?;
        let web_analytics = match get("WEB_ANALYTICS_TOKEN") {
            None => None,
            Some(value) if value.chars().all(|c| c.is_ascii_alphanumeric()) => Some(value),
            Some(_) => return Err(ConfigError::InvalidWebAnalyticsToken),
        };
        let mut features = Features {
            japanese: boolean("ENABLE_JAPANESE")?,
            web_analytics,
            feedback: false,
            deck_planner: boolean("ENABLE_DECK_PLANNER")?,
        };
        let frontend_dir = match get("FRONTEND_DIR") {
            None => None,
            Some(value) => {
                let dir = PathBuf::from(&value);
                if !dir.join("index.html").is_file() {
                    return Err(ConfigError::InvalidFrontendDir(value));
                }
                Some(dir)
            }
        };
        let website = match (get("SITE_HOST"), get("SITE_DIR")) {
            (None, None) => None,
            (Some(host), Some(dir)) => {
                let valid = host
                    .split('.')
                    .all(|label| !label.is_empty() && label.chars().all(is_host_char));
                if !valid {
                    return Err(ConfigError::InvalidSiteHost(host));
                }
                let path = PathBuf::from(&dir);
                if !path.join("index.html").is_file() {
                    return Err(ConfigError::InvalidSiteDir(dir));
                }
                Some(Website {
                    host: host.to_ascii_lowercase(),
                    dir: path,
                })
            }
            _ => return Err(ConfigError::IncompleteWebsite),
        };
        let redis_url = match get("REDIS_URL") {
            None => None,
            Some(value) => Some(RedisUrl::parse(&value).ok_or(ConfigError::InvalidRedisUrl)?),
        };
        let redis_key_secret = match (&redis_url, get("REDIS_KEY_SECRET")) {
            (None, None) => None,
            (Some(_), None) => return Err(ConfigError::MissingRedisKeySecret),
            (_, Some(value)) => {
                Some(KeySecret::parse(&value).ok_or(ConfigError::InvalidRedisKeySecret)?)
            }
        };
        let signing_key = get("TOKEN_SIGNING_KEY");
        let uses_discord = [
            "DISCORD_APP_ID",
            "DISCORD_PUBLIC_KEY",
            "DISCORD_BOT_TOKEN",
            "DISCORD_CLIENT_SECRET",
        ]
        .iter()
        .any(|name| get(name).is_some());
        let human = match (get("TURNSTILE_SITE_KEY"), get("TURNSTILE_SECRET_KEY")) {
            // The signing key alone is for Discord's sign-in.
            (None, None) if signing_key.is_none() || uses_discord => None,
            (Some(site), Some(secret)) => {
                let key = signing_key
                    .as_deref()
                    .ok_or(ConfigError::IncompleteHumanCheck)?;
                Some((
                    site,
                    TurnstileSecret::parse(&secret).ok_or(ConfigError::IncompleteHumanCheck)?,
                    SigningKey::parse(key).ok_or(ConfigError::InvalidTokenSigningKey)?,
                ))
            }
            _ => return Err(ConfigError::IncompleteHumanCheck),
        };
        let webhook = |name: &'static str| {
            get(name)
                .map(|value| {
                    WebhookUrl::parse(&value).ok_or(ConfigError::InvalidFeedbackWebhook(name))
                })
                .transpose()
        };
        let bug = webhook(BUGS_WEBHOOK)?;
        let idea = webhook(IDEAS_WEBHOOK)?;
        let feedback_webhooks = match get(FEEDBACK_WEBHOOK) {
            None => {
                let set = [(BUGS_WEBHOOK, &bug), (IDEAS_WEBHOOK, &idea)]
                    .into_iter()
                    .find(|(_, url)| url.is_some());
                if let Some((name, _)) = set {
                    return Err(ConfigError::FeedbackOverrideWithoutWebhook(name));
                }
                None
            }
            Some(_) if human.is_none() => return Err(ConfigError::FeedbackNeedsHumanCheck),
            Some(value) => Some(FeedbackWebhooks {
                default: WebhookUrl::parse(&value)
                    .ok_or(ConfigError::InvalidFeedbackWebhook(FEEDBACK_WEBHOOK))?,
                bug,
                idea,
            }),
        };
        features.feedback = feedback_webhooks.is_some();
        let discord = match (
            get("DISCORD_APP_ID"),
            get("DISCORD_PUBLIC_KEY"),
            get("DISCORD_BOT_TOKEN"),
            get("DISCORD_CLIENT_SECRET"),
        ) {
            (None, None, None, None) => None,
            (Some(app_id), Some(public_key), Some(token), Some(secret)) => {
                let key = signing_key
                    .as_deref()
                    .ok_or(ConfigError::DiscordNeedsSigningKey)?;
                let public_url = get("PUBLIC_URL").ok_or(ConfigError::MissingPublicUrl)?;
                Some(DiscordConfig::new(
                    ApplicationId::parse(&app_id)
                        .ok_or(ConfigError::InvalidDiscordAppId(app_id))?,
                    PublicKey::parse(&public_key)
                        .ok_or(ConfigError::InvalidDiscordPublicKey(public_key))?,
                    BotToken::parse(&token).ok_or(ConfigError::IncompleteDiscord)?,
                    ClientSecret::parse(&secret).ok_or(ConfigError::IncompleteDiscord)?,
                    DiscordSigningKey::parse(key).ok_or(ConfigError::InvalidTokenSigningKey)?,
                    PublicUrl::parse(&public_url)
                        .ok_or(ConfigError::InvalidPublicUrl(public_url))?,
                ))
            }
            _ => return Err(ConfigError::IncompleteDiscord),
        };
        let discord_dev_guild = match get("DISCORD_DEV_GUILD") {
            None => None,
            Some(value) => {
                let id = value
                    .parse::<u64>()
                    .ok()
                    .filter(|id| *id > 0)
                    .ok_or(ConfigError::InvalidDiscordDevGuild(value))?;
                // Never on a real site: it would send every club's applicants to one server.
                let local = get("PUBLIC_URL").is_some_and(|url| {
                    ["http://localhost", "http://127.0.0.1", "http://[::1]"]
                        .iter()
                        .any(|prefix| {
                            url.strip_prefix(prefix)
                                .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
                        })
                });
                if discord.is_none() || !local {
                    return Err(ConfigError::DiscordDevGuildNeedsLocal);
                }
                Some(id)
            }
        };
        let data_service = match (get("DATA_SERVICE_URL"), get("DATA_SERVICE_TOKEN")) {
            (None, None) => None,
            (Some(url), Some(token)) => Some(DataServiceConfig {
                url: DataServiceUrl::parse(&url).ok_or(ConfigError::InvalidDataServiceUrl(url))?,
                token: DataServiceToken::parse(&token).ok_or(ConfigError::IncompleteDataService)?,
            }),
            _ => return Err(ConfigError::IncompleteDataService),
        };
        let mut club_tables = false;
        let mut discord_tables = false;
        let mut scan_tables = false;
        if let Some(tables) = get("TABLES") {
            for domain in tables.split(',') {
                match domain.trim() {
                    "clubs" if data_service.is_some() => club_tables = true,
                    "discord" if data_service.is_some() => discord_tables = true,
                    "scans" if data_service.is_some() => scan_tables = true,
                    "" => {}
                    _ => return Err(ConfigError::InvalidTables(tables)),
                }
            }
        }
        let discord_kept = redis_url.is_some() || discord_tables;
        if discord.is_some() && (!discord_kept || redis_key_secret.is_none()) {
            return Err(ConfigError::DiscordNeedsRedis);
        }
        let metrics_addr = match get("METRICS_ADDR") {
            None => None,
            Some(value) => Some(
                value
                    .parse::<SocketAddr>()
                    .ok()
                    .filter(|a| a.port() > 0)
                    .ok_or(ConfigError::InvalidMetricsAddr(value))?,
            ),
        };
        let excluded_trainers = match get("METRICS_EXCLUDED_TRAINER_IDS") {
            None => ExcludedTrainers::default(),
            Some(value) => ExcludedTrainers::new(
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(|id| id.parse::<u64>())
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| ConfigError::InvalidExcludedTrainers)?,
            ),
        };
        let deck_planner_publish_token = match get("DECK_PLANNER_PUBLISH_TOKEN") {
            None => None,
            Some(_) if data_service.is_none() => return Err(ConfigError::PublishNeedsDataService),
            Some(value) => {
                Some(PublishToken::parse(&value).ok_or(ConfigError::InvalidPublishToken)?)
            }
        };
        let private_addr = match get("PRIVATE_ADDR") {
            None => None,
            Some(value) => Some(
                value
                    .parse::<SocketAddr>()
                    .ok()
                    .filter(|a| a.port() > 0)
                    .ok_or(ConfigError::InvalidPrivateAddr(value))?,
            ),
        };
        if private_addr.is_some() != deck_planner_publish_token.is_some() {
            return Err(ConfigError::IncompletePublish);
        }
        let deck_service = match (get("DECK_PLANNER_URL"), get("DECK_PLANNER_TOKEN")) {
            (None, None) => None,
            (Some(url), Some(token)) => Some(DeckServiceConfig {
                url: DeckServiceUrl::parse(&url).ok_or(ConfigError::InvalidDeckServiceUrl(url))?,
                token: DeckServiceToken::parse(&token)
                    .ok_or(ConfigError::InvalidDeckServiceToken)?,
            }),
            _ => return Err(ConfigError::IncompleteDeckService),
        };
        if scan.rank_from > scan.rank_to {
            return Err(ConfigError::InvalidRankWindow {
                from: scan.rank_from,
                to: scan.rank_to,
            });
        }
        if let Some(lower) = scan.lower_to.filter(|lower| *lower <= scan.rank_to) {
            return Err(ConfigError::InvalidLowerRange {
                lower,
                to: scan.rank_to,
            });
        }

        Ok(Self {
            bind_addr,
            scan,
            scan_interval,
            detail_cache,
            detail_cache_mb,
            matching,
            trainer_cache,
            rate_limit_per_minute,
            trainer_lookups_per_minute,
            discord_requests_per_minute,
            discord_sign_ins_per_hour,
            trust_forwarded_for,
            features,
            frontend_dir,
            website,
            redis_url,
            redis_key_secret,
            data_service,
            club_tables,
            discord_tables,
            scan_tables,
            human,
            metrics_addr,
            excluded_trainers,
            discord,
            discord_dev_guild,
            feedback_webhooks,
            private_addr,
            deck_planner_publish_token,
            deck_service,
        })
    }
}

fn is_host_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

fn trimmed(lookup: impl Fn(&str) -> Option<String>) -> impl Fn(&str) -> Option<String> {
    move |name| {
        lookup(name)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    }
}

#[cfg(test)]
mod tests;
