//! Starts the server with a data source and runs it until shutdown.

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use metrics_exporter_prometheus::BuildError;
use redis::aio::ConnectionManager;
use tokio::net::TcpListener;
use tokio::sync::watch;
use uma_stable_match_discord::{
    AdStore, ApplicationStore, Applying, ClubStore, Discord, KeySecret as DiscordKeySecret, OptIn,
    SessionStore, TrainerLinks, TrainerStore,
};

use crate::app::{app_with_routes, AppState};
use crate::applicants::applicant_lookup;
use crate::applications::Applications;
use crate::cache::Cache;
use crate::config::Config;
use crate::details::{ClubDetails, DetailConfig, SharedPool};
use crate::discord_clubs::club_lookup;
use crate::limits::{limit_discord, RateLimits};
use crate::pace::PaceLookup;
use crate::refresher::RefreshConfig;
use crate::scheduler::{follow_scans, run_scheduler};
use crate::shared::{SharedCache, SharedCacheError};
use crate::source::Source;
use crate::telemetry::{install_metrics, metrics_router};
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
}

/// Serves the API, and the frontend if configured, with club data from `source`, until Ctrl-C or
/// SIGTERM. Logging and trace export are the caller's to set up and shut down.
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
        _ => SharedCache::none(),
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
    let window = u64::from(config.scan.rank_to - config.scan.rank_from + 1);
    let refresh = RefreshConfig {
        every: config.detail_cache,
        ..RefreshConfig::default()
    };
    let (details, loader) = ClubDetails::with_shared(
        &source,
        SharedPool::default(),
        DetailConfig {
            max_bytes: u64::from(config.detail_cache_mb) * 1024 * 1024,
            queue_size: window as usize,
            refresh,
            refresher: true,
            scan: config.scan,
            serve_stored: config.serve_only,
        },
        shared,
    );
    tokio::spawn(loader.run());
    // A serve-only instance leaves scans and refreshes to another one, through Redis.
    let scheduler = if config.serve_only {
        tracing::info!("serve-only: scans and refreshes are left to another instance");
        tokio::spawn(follow_scans(
            details.clone(),
            config.scan,
            config.scan_interval,
            cache.clone(),
            stopped,
        ))
    } else {
        if let Some(refresher) = details.refresher() {
            tokio::spawn(refresher.run());
        }
        tokio::spawn(run_scheduler(
            source,
            details.clone(),
            config.scan,
            config.scan_interval,
            cache.clone(),
            stopped,
        ))
    };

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
    let (discord_routes, applications) = match &config.discord {
        Some(discord) => {
            let url = config
                .redis_url
                .as_ref()
                .expect("Discord settings need REDIS_URL");
            let conn = tokio::time::timeout(Duration::from_secs(5), async {
                ConnectionManager::new(redis::Client::open(url.expose())?).await
            })
            .await
            .map_err(|_| RunError::DiscordStore("timed out".into()))?
            .map_err(|e| RunError::DiscordStore(format!("{:?}", e.kind())))?;
            let secret = config
                .redis_key_secret
                .as_ref()
                .and_then(|secret| DiscordKeySecret::parse(secret.expose()))
                .expect("Discord settings need REDIS_KEY_SECRET");
            let trainers = TrainerLinks::new(
                TrainerStore::new(conn.clone(), secret.clone()),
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
            // Sign-out and account deletion end sessions early.
            let sessions = SessionStore::new(conn.clone(), secret.clone());
            let applying = Applying::new(
                ApplicationStore::new(conn.clone(), secret.clone()),
                applicant_lookup(applicant_source, applicant_paces),
            )
            .with_ads(AdStore::new(conn, secret));
            let discord = Discord::new(discord.clone())
                .map_err(RunError::Discord)?
                .with_opt_in(OptIn::new(store.clone(), club_lookup(club_source)))
                .with_trainer_links(trainers)
                .with_sessions(sessions)
                .with_applications(applying);
            // Keeps the bot showing as online.
            let gateway = discord.clone();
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
            )
        }
        None => (axum::Router::new(), None),
    };
    let app = app_with_routes(
        state,
        config.frontend_dir.as_deref(),
        config.features.clone(),
        discord_routes,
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
