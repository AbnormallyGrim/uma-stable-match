//! Starts the server with a data source and runs it until shutdown.

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use metrics_exporter_prometheus::BuildError;
use redis::aio::ConnectionManager;
use tokio::net::TcpListener;
use tokio::sync::watch;
use uma_stable_match_discord::{
    AdStore, ApplicationStore, Applying, ClubStore, Discord, DiscordData,
    KeySecret as DiscordKeySecret, OptIn, SessionStore, TrainerLinks, TrainerStore,
};

use crate::app::{app_with_routes, AppState};
use crate::applicants::applicant_lookup;
use crate::applications::Applications;
use crate::cache::Cache;
use crate::config::Config;
use crate::data_service::{DataService, DataServiceError};
use crate::deck_collection::DeckCollections;
use crate::deck_planner::DeckPlanner;
use crate::deck_service::DeckService;
use crate::details::{ClubDetails, DetailConfig, SharedPool};
use crate::discord_clubs::club_lookup;
use crate::feedback::{router as feedback_router, Feedback, FeedbackLimits};
use crate::limits::{limit_discord, RateLimits};
use crate::pace::PaceLookup;
use crate::scheduler::follow_scans;
use crate::shared::{SharedCache, SharedCacheError};
use crate::source::Source;
use crate::telemetry::{install_metrics, metrics_router};
use crate::timing::RefreshConfig;
use crate::trainers::trainer_lookup;

/// Why the server couldn't start or stopped with an error.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The metrics recorder couldn't be installed.
    #[error("could not start metrics: {0}")]
    Metrics(#[source] BuildError),
    /// The metrics address couldn't be bound.
    #[error("could not serve metrics on {addr}: {source}")]
    MetricsAddr {
        /// `METRICS_ADDR`.
        addr: SocketAddr,
        /// The bind error.
        source: io::Error,
    },
    /// Redis couldn't be reached.
    #[error(transparent)]
    Redis(#[from] SharedCacheError),
    /// The Discord client couldn't be set up.
    #[error("could not set up Discord: {0}")]
    Discord(#[source] uma_stable_match_discord::Error),
    /// Redis couldn't be reached for Discord's club links, with the kind of failure.
    #[error("could not connect Discord's club links to Redis ({0})")]
    DiscordStore(String),
    /// The listen address couldn't be bound.
    #[error("could not listen on {addr}: {source}")]
    Listen {
        /// `HOST` and `PORT`.
        addr: SocketAddr,
        /// The bind error.
        source: io::Error,
    },
    /// Serving failed.
    #[error("server error: {0}")]
    Serve(#[source] io::Error),
    /// The private address couldn't be bound.
    #[error("could not listen on PRIVATE_ADDR {addr}: {source}")]
    PrivateAddr {
        /// `PRIVATE_ADDR`.
        addr: SocketAddr,
        /// The bind error.
        source: io::Error,
    },
    /// The data service client couldn't be made.
    #[error(transparent)]
    DataService(#[from] DataServiceError),
}

/// Serves the API, and the frontend if configured, until Ctrl-C or SIGTERM. Clubs come from the
/// scans and club details stored in Redis; `source` answers trainer lookups and a
/// visitor's own club. Logging and trace export are the caller's to set up and shut down.
pub async fn run(config: &Config, source: impl Into<Source>) -> Result<(), RunError> {
    let source = source.into();
    let profile_source = source.clone();
    let club_source = source.clone();
    let applicant_source = source.clone();
    let metrics = match config.metrics_addr {
        None => None,
        Some(addr) => {
            let handle = install_metrics().map_err(RunError::Metrics)?;
            let listener = TcpListener::bind(addr)
                .await
                .map_err(|source| RunError::MetricsAddr { addr, source })?;
            tracing::info!("serving metrics on {addr}");
            Some((handle, listener))
        }
    };

    let shared = match (&config.redis_url, &config.redis_key_secret) {
        (Some(url), Some(secret)) => {
            let shared = SharedCache::connect(url, secret.clone()).await?;
            tracing::info!("using Redis as a shared cache");
            shared
        }
        // The data service keeps everything: trainer IDs are still hashed with the key secret.
        (None, Some(secret)) if config.data_service.is_some() => {
            tracing::info!("no Redis: using the data service alone");
            SharedCache::without_redis(secret.clone())
        }
        _ => {
            tracing::warn!("REDIS_URL isn't set, so there are no clubs to serve");
            SharedCache::none()
        }
    };
    let data_service = config
        .data_service
        .as_ref()
        .map(DataService::connect_lazy)
        .transpose()?;
    let shared = with_club_tables(shared, data_service.as_ref(), config.club_tables);
    let shared = match &config.data_service {
        Some(data) if config.scan_tables => {
            tracing::info!("reading the published scans from the data service");
            shared.with_scan_tables(DataService::for_scans(data)?)
        }
        _ => shared,
    };

    let listener = TcpListener::bind(config.bind_addr)
        .await
        .map_err(|source| RunError::Listen {
            addr: config.bind_addr,
            source,
        })?;
    tracing::info!("listening on {}", config.bind_addr);

    let cache = Cache::new();
    let (stop, stopped) = watch::channel(false);
    let paces = PaceLookup::new(&source, config.trainer_cache)
        .with_shared(shared.clone())
        .with_excluded(config.excluded_trainers.clone());
    if !config.excluded_trainers.is_empty() {
        tracing::info!(
            count = config.excluded_trainers.len(),
            "leaving trainer IDs out of search metrics"
        );
    }
    let limits = RateLimits::new(
        config.rate_limit_per_minute,
        config.trainer_lookups_per_minute,
        config.trust_forwarded_for,
    )
    .with_discord(
        config.discord_requests_per_minute,
        config.discord_sign_ins_per_hour,
    );
    let refresh = RefreshConfig {
        every: config.detail_cache,
        ..RefreshConfig::default()
    };
    let details = ClubDetails::with_shared(
        &source,
        SharedPool::default(),
        DetailConfig {
            max_bytes: u64::from(config.detail_cache_mb) * 1024 * 1024,
            refresh,
            scan: config.scan,
        },
        shared,
    );
    let details = match data_service {
        Some(data) => {
            tracing::info!("asking the data service for clubs before Redis");
            details.with_data_service(data)
        }
        None => details,
    };
    let scheduler = tokio::spawn(follow_scans(
        details.clone(),
        config.scan,
        config.scan_interval,
        cache.clone(),
        stopped,
    ));

    if let Some(dir) = &config.frontend_dir {
        tracing::info!("serving the frontend from {}", dir.display());
    }
    if let Some(site) = &config.website {
        tracing::info!(
            "serving the website for {} from {}",
            site.host,
            site.dir.display()
        );
    }
    let applicant_paces = paces.clone();
    let state = AppState {
        cache,
        paces: paces.with_details(details.clone()),
        limits,
        details,
        matching: config.matching,
        human: config.human_check(),
    };
    if let Some((handle, listener)) = metrics {
        let mut stopped = stop.subscribe();
        let router = metrics_router(handle, state.clone());
        tokio::spawn(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async move {
                    stopped.wait_for(|stop| *stop).await.ok();
                })
                .await
                .ok();
        });
    }
    let planner = deck_planner(config)?;
    let collections = deck_collections(config, planner.as_ref())?;
    let (discord_routes, applications, bot) = match &config.discord {
        Some(discord) => {
            // Without Redis, the data service keeps the bot's data (the config checks `TABLES`).
            let conn = match &config.redis_url {
                Some(url) => Some(
                    tokio::time::timeout(Duration::from_secs(5), async {
                        ConnectionManager::new(redis::Client::open(url.expose())?).await
                    })
                    .await
                    .map_err(|_| RunError::DiscordStore("timed out".into()))?
                    .map_err(|e| RunError::DiscordStore(format!("{:?}", e.kind())))?,
                ),
                None => None,
            };
            let secret = config
                .redis_key_secret
                .as_ref()
                .and_then(|secret| DiscordKeySecret::parse(secret.expose()))
                .expect("Discord settings need REDIS_KEY_SECRET");
            // With `TABLES` having `discord`, the bot's data is kept in the data service, and Redis
            // for the calls it refuses, if there is Redis.
            let data = match (&config.data_service, config.discord_tables) {
                (Some(data), true) => {
                    tracing::info!("keeping the Discord bot's data in the data service");
                    Some(
                        DiscordData::connect_lazy(data.url.as_str(), data.token.expose())
                            .map_err(|_| RunError::DiscordStore("invalid data service".into()))?,
                    )
                }
                _ => None,
            };
            let with_data = |store: TrainerStore| match &data {
                Some(data) => store.with_data(data.clone()),
                None => store,
            };
            let trainers = TrainerLinks::new(
                with_data(TrainerStore::new(conn.clone(), secret.clone())),
                trainer_lookup(profile_source),
            );
            // Checks for profile keys keep going in the background, and pick up after a restart.
            tokio::spawn(trainers.clone().run_checks());
            let store = match config.discord_dev_guild {
                Some(guild) => {
                    tracing::warn!(
                        guild,
                        "DISCORD_DEV_GUILD is set: every club takes applications in that server"
                    );
                    ClubStore::new(conn.clone(), &secret).with_dev_guild(guild)
                }
                None => ClubStore::new(conn.clone(), &secret),
            };
            let store = match &data {
                Some(data) => store.with_data(data.clone()),
                None => store,
            };
            // Sign-out and account deletion end sessions early.
            let mut sessions = SessionStore::new(conn.clone(), secret.clone());
            let mut applications = ApplicationStore::new(conn.clone(), secret.clone());
            let mut ads = AdStore::new(conn, secret);
            if let Some(data) = &data {
                sessions = sessions.with_data(data.clone());
                applications = applications.with_data(data.clone());
                ads = ads.with_data(data.clone());
            }
            let applying = Applying::new(
                applications,
                applicant_lookup(applicant_source, applicant_paces),
            )
            .with_ads(ads);
            let discord = Discord::new(discord.clone())
                .map_err(RunError::Discord)?
                .with_opt_in(OptIn::new(store.clone(), club_lookup(club_source)))
                .with_trainer_links(trainers)
                .with_sessions(sessions)
                .with_applications(applying);
            // Deleting an account deletes the saved collection too.
            let discord = match &collections {
                Some(collections) => discord.with_account_data(collections.account_data()),
                None => discord,
            };
            // Keeps the bot showing as online.
            let gateway = discord.clone();
            let bot = discord.clone();
            tokio::spawn(async move { gateway.run_gateway().await });
            tracing::info!(
                "serving Discord interactions, club opt-in, settings, trainer links and applications"
            );
            (
                limit_discord(
                    uma_stable_match_discord::router(discord),
                    state.limits.clone(),
                ),
                Some(Applications::new(store)),
                Some(bot),
            )
        }
        None => (axum::Router::new(), None, None),
    };
    let routes = match &config.feedback_webhooks {
        Some(webhooks) => {
            let feedback = Feedback::new(webhooks.clone(), FeedbackLimits::default());
            let mut feedback = feedback_router(state.clone(), feedback);
            // Signed-in senders are named in the message.
            if let Some(bot) = &bot {
                feedback = feedback.layer(axum::Extension(bot.clone()));
            }
            tracing::info!("taking feedback");
            discord_routes.merge(feedback)
        }
        None => discord_routes,
    };
    let routes = match planner {
        Some(planner) => {
            tokio::spawn(planner.clone().load_until_answered(DECK_PLANNER_LOAD_RETRY));
            if let Some(addr) = config.private_addr {
                serve_private(addr, planner.clone().publish_router(), &stop).await?;
            }
            routes.merge(planner.router())
        }
        None => routes,
    };
    // Saving a collection needs Discord sign-in.
    let routes = match (collections, &bot) {
        (Some(collections), Some(bot)) => {
            tracing::info!("saving signed-in players' Deck Planner collections");
            routes.merge(collections.router(bot.clone(), state.clone()))
        }
        _ => routes,
    };
    let routes = match deck_service(config) {
        Some(service) => routes.merge(service.router(state.clone())),
        None => routes,
    };
    let app = app_with_routes(
        state,
        config.frontend_dir.as_deref(),
        config.features.clone(),
        routes,
    );
    // Handlers that mark the clubs open to Discord applications read this.
    let app = match applications {
        Some(applications) => app.layer(axum::Extension(applications)),
        None => app,
    };
    let app = match &config.website {
        Some(site) => site.wrap(app),
        None => app,
    };
    let served = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        shutdown_signal().await;
        stop.send(true).ok();
    })
    .await;
    scheduler.await.ok();
    served.map_err(RunError::Serve)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutting down");
}

/// How often the published data is read again until the data service first answers.
const DECK_PLANNER_LOAD_RETRY: Duration = Duration::from_secs(30);

/// The Deck Planner's published data, kept in the data service, when the Deck Planner is on and
/// there is a data service.
fn deck_planner(config: &Config) -> Result<Option<DeckPlanner>, RunError> {
    if !config.features.deck_planner {
        return Ok(None);
    }
    let Some(data) = &config.data_service else {
        tracing::warn!("ENABLE_DECK_PLANNER is set without DATA_SERVICE_URL: nothing is published");
        return Ok(None);
    };
    let token = config.deck_planner_publish_token.clone();
    if token.is_none() {
        tracing::warn!("PRIVATE_ADDR and DECK_PLANNER_PUBLISH_TOKEN aren't set: publishing is off");
    }
    tracing::info!("serving the Deck Planner's published data from the data service");
    Ok(Some(DeckPlanner::new(
        DataService::for_deck_planner(data)?,
        token,
    )))
}

/// Saved collections, when the Deck Planner is on with a data service and Discord sign-in, which
/// keys them by a hash made with `REDIS_KEY_SECRET`.
fn deck_collections(
    config: &Config,
    planner: Option<&DeckPlanner>,
) -> Result<Option<DeckCollections>, RunError> {
    let (Some(planner), Some(data), Some(_), Some(secret)) = (
        planner,
        &config.data_service,
        &config.discord,
        &config.redis_key_secret,
    ) else {
        return Ok(None);
    };
    Ok(Some(DeckCollections::new(
        DataService::for_collections(data)?,
        secret.clone(),
        planner.clone(),
    )))
}

/// Where deck requests go, when the Deck Planner is on and `DECK_PLANNER_URL` is set.
fn deck_service(config: &Config) -> Option<DeckService> {
    if !config.features.deck_planner {
        return None;
    }
    let Some(service) = &config.deck_service else {
        tracing::warn!("DECK_PLANNER_URL and DECK_PLANNER_TOKEN aren't set: deck requests are off");
        return None;
    };
    tracing::info!("passing deck requests on to DECK_PLANNER_URL");
    Some(DeckService::new(service.clone()))
}

/// Serves `router` on the private address until the server stops.
async fn serve_private(
    addr: SocketAddr,
    router: axum::Router,
    stop: &watch::Sender<bool>,
) -> Result<(), RunError> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|source| RunError::PrivateAddr { addr, source })?;
    tracing::info!("taking Deck Planner publishes on {addr}");
    let mut stopped = stop.subscribe();
    tokio::spawn(async move {
        axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                stopped.wait_for(|stop| *stop).await.ok();
            })
            .await
            .ok();
    });
    Ok(())
}

/// `shared`, keeping the club data in the data service when `club_tables` is set
/// (`TABLES=clubs`) and there is a data service.
pub fn with_club_tables(
    shared: SharedCache,
    data: Option<&DataService>,
    club_tables: bool,
) -> SharedCache {
    match data {
        Some(data) if club_tables => {
            tracing::info!("keeping clubs, medians, priors and paces in the data service");
            shared.with_club_tables(data.clone())
        }
        _ => shared,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(settings: &[(&str, &str)]) -> Config {
        let settings: Vec<(String, String)> = settings
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .chain([("UMAMOE_API_KEY".into(), "test-key".into())])
            .collect();
        Config::from_lookup(|name| {
            settings
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        })
        .unwrap()
    }

    const DATA: [(&str, &str); 2] = [
        ("DATA_SERVICE_URL", "http://127.0.0.1:9"),
        ("DATA_SERVICE_TOKEN", "made-up-token-made-up-token-0003"),
    ];

    #[tokio::test]
    async fn the_deck_planner_is_served_only_when_it_is_on_with_a_data_service() {
        let off = config(&DATA);
        assert!(deck_planner(&off).unwrap().is_none());
        let no_data = config(&[("ENABLE_DECK_PLANNER", "true")]);
        assert!(deck_planner(&no_data).unwrap().is_none());
        let on = config(&[("ENABLE_DECK_PLANNER", "true"), DATA[0], DATA[1]]);
        assert!(deck_planner(&on).unwrap().is_some());
    }

    #[tokio::test]
    async fn collections_are_saved_only_with_the_deck_planner_and_discord_sign_in() {
        const DISCORD: [(&str, &str); 7] = [
            ("REDIS_KEY_SECRET", "made-up-redis-key-secret-of-32-chars"),
            ("DISCORD_APP_ID", "1000"),
            (
                "DISCORD_PUBLIC_KEY",
                "5866666666666666666666666666666666666666666666666666666666666666",
            ),
            ("DISCORD_BOT_TOKEN", "made-up-bot-token"),
            ("DISCORD_CLIENT_SECRET", "made-up-client-secret"),
            ("TOKEN_SIGNING_KEY", "made-up-signing-key-of-32-chars!"),
            ("PUBLIC_URL", "https://example.test"),
        ];
        let with = |extra: &[(&'static str, &'static str)]| {
            let mut settings = vec![DATA[0], DATA[1], ("TABLES", "clubs,discord,scans")];
            settings.extend_from_slice(extra);
            config(&settings)
        };
        let collections = |config: &Config| {
            let planner = deck_planner(config).unwrap();
            deck_collections(config, planner.as_ref()).unwrap()
        };
        assert!(collections(&with(&DISCORD)).is_none());
        assert!(collections(&with(&[("ENABLE_DECK_PLANNER", "true")])).is_none());
        let mut on = DISCORD.to_vec();
        on.push(("ENABLE_DECK_PLANNER", "true"));
        assert!(collections(&with(&on)).is_some());
    }

    #[test]
    fn deck_requests_are_passed_on_only_when_the_deck_planner_is_on_with_a_url() {
        const SERVICE: [(&str, &str); 2] = [
            ("DECK_PLANNER_URL", "http://127.0.0.1:9"),
            ("DECK_PLANNER_TOKEN", "made-up-token-made-up-token-0004"),
        ];
        assert!(deck_service(&config(&SERVICE)).is_none());
        assert!(deck_service(&config(&[("ENABLE_DECK_PLANNER", "true")])).is_none());
        let on = config(&[("ENABLE_DECK_PLANNER", "true"), SERVICE[0], SERVICE[1]]);
        assert!(deck_service(&on).is_some());
    }
}
