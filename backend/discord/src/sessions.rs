//! Ending sessions before they expire, kept in Redis.
//!
//! - `discord:session:revoked:{token}`: a session that signed out, with `{token}` a hash of its
//!   cookie, until it would have expired.
//! - `discord:session:ended:{hash}`: when the person with that hash of their Discord ID had every
//!   session ended, in Unix seconds, for as long as a session lasts. Sessions they started before
//!   then no longer count.

use std::time::Duration;

use redis::aio::ConnectionManager;
use sha2::{Digest, Sha256};
use tokio::time::timeout;

use crate::auth::MAX_SESSION_AGE;
use crate::config::KeySecret;
use crate::data::{from_data, proto, DiscordData};
use crate::store::{redis, StoreError};
use crate::trainer_store::applicant_hash;

const REVOKED_PREFIX: &str = "discord:session:revoked:";
const ENDED_PREFIX: &str = "discord:session:ended:";
const LIMIT: Duration = Duration::from_secs(5);

/// Sessions ended before they expire. Cheap to clone.
#[derive(Clone)]
pub struct SessionStore {
    conn: Option<ConnectionManager>,
    secret: KeySecret,
    data: Option<DiscordData>,
}

impl std::fmt::Debug for SessionStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionStore").finish_non_exhaustive()
    }
}

impl SessionStore {
    /// A store using this Redis connection, or none when the data service keeps everything, hashing Discord IDs with `secret`.
    pub fn new(conn: impl Into<Option<ConnectionManager>>, secret: KeySecret) -> Self {
        Self {
            conn: conn.into(),
            secret,
            data: None,
        }
    }

    /// The same store, kept in the data service once it has the bot's data.
    pub fn with_data(mut self, data: DiscordData) -> Self {
        self.data = Some(data);
        self
    }

    /// Ends the session in `token`, which expires at `expires` (Unix seconds).
    pub async fn revoke(&self, token: &str, expires: u64, now: u64) -> Result<(), StoreError> {
        from_data!(
            self,
            revoke_session(proto::RevokeSessionRequest {
                token_hash: token_hash(token),
                expires_s: expires.max(now + 1),
            }),
            |_reply| ()
        );
        let left = expires.saturating_sub(now).max(1);
        self.run(
            redis::cmd("SET")
                .arg(revoked_key(token))
                .arg(1)
                .arg("EX")
                .arg(left)
                .query_async::<()>(&mut redis(&self.conn)?),
        )
        .await
    }

    /// Ends every session `user` started before `now` (Unix seconds). One started in the same
    /// second is kept, so signing in again straight away works.
    pub async fn end_all(&self, user: u64, now: u64) -> Result<(), StoreError> {
        from_data!(
            self,
            end_sessions(proto::EndSessionsRequest {
                owner: applicant_hash(&self.secret, user),
                now_s: now,
                keep_s: MAX_SESSION_AGE.as_secs(),
            }),
            |_reply| ()
        );
        self.run(
            redis::cmd("SET")
                .arg(self.ended_key(user))
                .arg(now)
                .arg("EX")
                .arg(MAX_SESSION_AGE.as_secs())
                .query_async::<()>(&mut redis(&self.conn)?),
        )
        .await
    }

    /// Whether the session in `token`, which `user` started at `started` (Unix seconds), hasn't
    /// been ended.
    pub async fn valid(&self, token: &str, user: u64, started: u64) -> Result<bool, StoreError> {
        from_data!(
            self,
            session_valid(proto::SessionValidRequest {
                token_hash: token_hash(token),
                owner: applicant_hash(&self.secret, user),
                started_s: started,
            }),
            |reply| reply.done
        );
        let (revoked, ended): (Option<String>, Option<u64>) = self
            .run(
                redis::cmd("MGET")
                    .arg(revoked_key(token))
                    .arg(self.ended_key(user))
                    .query_async(&mut redis(&self.conn)?),
            )
            .await?;
        Ok(revoked.is_none() && ended.is_none_or(|ended| started >= ended))
    }

    fn ended_key(&self, user: u64) -> String {
        format!("{ENDED_PREFIX}{}", applicant_hash(&self.secret, user))
    }

    async fn run<T>(
        &self,
        call: impl std::future::Future<Output = redis::RedisResult<T>>,
    ) -> Result<T, StoreError> {
        timeout(LIMIT, call)
            .await
            .map_err(|_| StoreError::TimedOut)?
            .map_err(StoreError::from)
    }
}

fn revoked_key(token: &str) -> String {
    format!("{REVOKED_PREFIX}{}", token_hash(token))
}

/// A hash of a session's cookie, which is what's kept of it.
fn token_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
