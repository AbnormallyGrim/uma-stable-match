//! The Discord application: its settings and clients.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::apply::Applying;
use crate::config::DiscordConfig;
use crate::error::Error;
use crate::names::Names;
use crate::opt_in::OptIn;
use crate::rest::Rest;
use crate::sessions::SessionStore;
use crate::store::StoreError;
use crate::trainers::TrainerLinks;

/// Data kept about a person somewhere else, by their Discord ID, deleted with their account.
pub trait AccountData: std::fmt::Debug + Send + Sync + 'static {
    /// Deletes everything kept about `user`. Deleting nothing is a success.
    fn forget(
        &self,
        user: u64,
    ) -> Pin<Box<dyn Future<Output = Result<(), StoreError>> + Send + '_>>;
}

/// The Discord application, shared by every route. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Discord {
    inner: Arc<Inner>,
}

#[derive(Debug, Clone)]
struct Inner {
    config: DiscordConfig,
    rest: Rest,
    http: reqwest::Client,
    opt_in: Option<OptIn>,
    trainer_links: Option<TrainerLinks>,
    applying: Option<Applying>,
    names: Arc<Names>,
    sessions: Option<SessionStore>,
    account_data: Vec<Arc<dyn AccountData>>,
}

impl Discord {
    /// The application with these settings.
    pub fn new(config: DiscordConfig) -> Result<Self, Error> {
        let rest = Rest::new(&config)?;
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        Ok(Self {
            inner: Arc::new(Inner {
                config,
                rest,
                http,
                opt_in: None,
                trainer_links: None,
                applying: None,
                names: Arc::default(),
                sessions: None,
                account_data: Vec::new(),
            }),
        })
    }

    /// The application's settings.
    pub fn config(&self) -> &DiscordConfig {
        &self.inner.config
    }

    /// The REST client, authenticated as the bot.
    pub fn rest(&self) -> &Rest {
        &self.inner.rest
    }

    /// The HTTP client for calls made as the signed-in user.
    pub(crate) fn http(&self) -> &reqwest::Client {
        &self.inner.http
    }

    /// The same application, also serving the opt-in routes with `opt_in`.
    pub fn with_opt_in(self, opt_in: OptIn) -> Self {
        self.with(|inner| inner.opt_in = Some(opt_in))
    }

    /// The same application, also serving the trainer-link routes with `trainer_links`.
    pub fn with_trainer_links(self, trainer_links: TrainerLinks) -> Self {
        self.with(|inner| inner.trainer_links = Some(trainer_links))
    }

    /// The same application, also taking applications to clubs with `applying`.
    pub fn with_applications(self, applying: Applying) -> Self {
        self.with(|inner| inner.applying = Some(applying))
    }

    /// The same application, ending sessions early in `sessions` when people sign out or delete
    /// their account.
    pub fn with_sessions(self, sessions: SessionStore) -> Self {
        self.with(|inner| inner.sessions = Some(sessions))
    }

    /// The same application, also deleting what `data` keeps about a person when they delete
    /// their account.
    pub fn with_account_data(self, data: Arc<dyn AccountData>) -> Self {
        self.with(|inner| inner.account_data.push(data))
    }

    fn with(self, change: impl FnOnce(&mut Inner)) -> Self {
        let mut inner = Inner::clone(&self.inner);
        change(&mut inner);
        Self {
            inner: Arc::new(inner),
        }
    }

    pub(crate) fn sessions(&self) -> Option<&SessionStore> {
        self.inner.sessions.as_ref()
    }

    pub(crate) fn applying(&self) -> Option<&Applying> {
        self.inner.applying.as_ref()
    }

    pub(crate) fn opt_in(&self) -> Option<&OptIn> {
        self.inner.opt_in.as_ref()
    }

    pub(crate) fn trainer_links(&self) -> Option<&TrainerLinks> {
        self.inner.trainer_links.as_ref()
    }

    pub(crate) fn account_data(&self) -> &[Arc<dyn AccountData>] {
        &self.inner.account_data
    }

    pub(crate) fn names(&self) -> &Names {
        &self.inner.names
    }
}
