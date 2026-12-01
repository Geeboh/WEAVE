use std::fmt;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{constant_time_equal, random_hex, unix_timestamp, Store, StoreError};

const AUTH_ROW_ID: i64 = 1;
const MAX_FAILED_ATTEMPTS: i64 = 5;
const LOCK_SECONDS: i64 = 60;
const SETUP_CODE_BYTES: usize = 16;
const SESSION_TOKEN_BYTES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Actor {
    Owner,
}

impl Actor {
    pub(crate) fn storage_name(self) -> &'static str {
        match self {
            Self::Owner => "owner",
        }
    }

    pub(crate) fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "owner" => Ok(Self::Owner),
            _ => Err(StoreError::CorruptStore(format!("unknown actor {value}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionScope {
    Installation,
}

pub struct SessionCredentials {
    pub token: String,
    pub actor: Actor,
    pub issued_at: i64,
    pub expires_at: i64,
}

impl fmt::Debug for SessionCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SessionCredentials")
            .field("token", &"<redacted>")
            .field("actor", &self.actor)
            .field("issued_at", &self.issued_at)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorizedSession {
    pub actor: Actor,
    pub scope: SessionScope,
    pub expires_at: i64,
}

impl Store {
    pub(crate) fn initialize_auth(&mut self) -> Result<(), StoreError> {
        let config = self.effective_config(None, None, None)?;
        let ttl =
            i64::try_from(config.setup_ttl_seconds).map_err(|_| StoreError::InvalidSetting {
                key: "setup_ttl_seconds".to_owned(),
                reason: "value is out of range",
            })?;
        let now = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT OR IGNORE INTO auth_state(
                id, owner_digest, setup_digest, setup_expires_at, failed_attempts, locked_until
             ) VALUES (1, NULL, NULL, NULL, 0, NULL)",
            [],
        )?;
        let (owner_digest, _setup_digest, _setup_expires_at): (
            Option<Vec<u8>>,
            Option<Vec<u8>>,
            Option<i64>,
        ) = transaction.query_row(
            "SELECT owner_digest, setup_digest, setup_expires_at FROM auth_state WHERE id = ?1",
            params![AUTH_ROW_ID],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        if owner_digest.is_some() {
            transaction.commit()?;
            return Ok(());
        }

        let expires_at = now.checked_add(ttl).ok_or(StoreError::Clock)?;
        let setup_code = random_hex(SETUP_CODE_BYTES)?;
        let setup_digest = digest_bytes(setup_code.as_bytes()).to_vec();
        transaction.execute(
            "UPDATE auth_state
             SET setup_digest = ?1, setup_expires_at = ?2, failed_attempts = 0, locked_until = NULL
             WHERE id = ?3",
            params![setup_digest, expires_at, AUTH_ROW_ID],
        )?;
        transaction.commit()?;
        self.setup_code = Some(setup_code);
        Ok(())
    }

    pub fn take_setup_code(&mut self) -> Option<String> {
        self.setup_code.take()
    }

    pub fn has_owner(&self) -> Result<bool, StoreError> {
        let owner_digest: Option<Vec<u8>> = self.connection.query_row(
            "SELECT owner_digest FROM auth_state WHERE id = ?1",
            params![AUTH_ROW_ID],
            |row| row.get(0),
        )?;
        Ok(owner_digest.is_some())
    }

    pub fn claim_owner(&mut self, code: &str, now: i64) -> Result<SessionCredentials, StoreError> {
        if code.is_empty() || code.len() > 128 {
            return Err(StoreError::InvalidSetupCode);
        }
        let config = self.effective_config(None, None, None)?;
        let session_ttl =
            i64::try_from(config.session_ttl_seconds).map_err(|_| StoreError::InvalidSetting {
                key: "session_ttl_seconds".to_owned(),
                reason: "value is out of range",
            })?;
        let expires_at = now.checked_add(session_ttl).ok_or(StoreError::Clock)?;
        let code_digest = digest_bytes(code.as_bytes());
        let transaction = self.connection.transaction()?;
        let (owner_digest, setup_digest, setup_expires_at, failed_attempts, locked_until): (
            Option<Vec<u8>>,
            Option<Vec<u8>>,
            Option<i64>,
            i64,
            Option<i64>,
        ) = transaction.query_row(
            "SELECT owner_digest, setup_digest, setup_expires_at, failed_attempts, locked_until
             FROM auth_state WHERE id = ?1",
            params![AUTH_ROW_ID],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )?;

        if owner_digest.is_some() {
            return Err(StoreError::AlreadyClaimed);
        }
        if locked_until.is_some_and(|until| until > now) {
            return Err(StoreError::AuthLocked);
        }
        let Some(expected_digest) = setup_digest else {
            return Err(StoreError::SetupExpired);
        };
        if setup_expires_at.is_none_or(|expires| expires <= now) {
            return Err(StoreError::SetupExpired);
        }
        if !constant_time_equal(&expected_digest, &code_digest) {
            let failed_attempts = failed_attempts.saturating_add(1);
            let new_locked_until = if failed_attempts >= MAX_FAILED_ATTEMPTS {
                Some(now.checked_add(LOCK_SECONDS).ok_or(StoreError::Clock)?)
            } else {
                locked_until
            };
            transaction.execute(
                "UPDATE auth_state SET failed_attempts = ?1, locked_until = ?2 WHERE id = ?3",
                params![failed_attempts, new_locked_until, AUTH_ROW_ID],
            )?;
            transaction.commit()?;
            return Err(if new_locked_until.is_some_and(|until| until > now) {
                StoreError::AuthLocked
            } else {
                StoreError::InvalidSetupCode
            });
        }

        let token = random_hex(SESSION_TOKEN_BYTES)?;
        let token_digest = digest_bytes(token.as_bytes()).to_vec();
        transaction.execute(
            "UPDATE auth_state
             SET owner_digest = ?1, setup_digest = NULL, setup_expires_at = NULL,
                 failed_attempts = 0, locked_until = NULL
             WHERE id = ?2",
            params![expected_digest, AUTH_ROW_ID],
        )?;
        transaction.execute(
            "INSERT INTO sessions(token_digest, actor, issued_at, expires_at, revoked)
             VALUES (?1, ?2, ?3, ?4, 0)",
            params![token_digest, Actor::Owner.storage_name(), now, expires_at],
        )?;
        transaction.execute(
            "INSERT INTO audit_events(event_type, revision_id, event_json, created_at)
             VALUES (?1, NULL, ?2, ?3)",
            params!["owner_claimed", "{\"actor\":\"owner\"}", now],
        )?;
        transaction.commit()?;
        Ok(SessionCredentials {
            token,
            actor: Actor::Owner,
            issued_at: now,
            expires_at,
        })
    }

    pub fn authorize(&self, token: &str, now: i64) -> Result<AuthorizedSession, StoreError> {
        let owner_digest: Option<Vec<u8>> = self.connection.query_row(
            "SELECT owner_digest FROM auth_state WHERE id = ?1",
            params![AUTH_ROW_ID],
            |row| row.get(0),
        )?;
        if owner_digest.is_none() {
            return Err(StoreError::AuthRequired);
        }
        if token.is_empty() || token.len() > 256 {
            return Err(StoreError::InvalidSession);
        }
        let token_digest = digest_bytes(token.as_bytes());
        let row: Option<(String, i64, i64, i64)> = self
            .connection
            .query_row(
                "SELECT actor, issued_at, expires_at, revoked FROM sessions WHERE token_digest = ?1",
                params![token_digest.as_slice()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((actor, _issued_at, expires_at, revoked)) = row else {
            return Err(StoreError::InvalidSession);
        };
        if revoked != 0 {
            return Err(StoreError::SessionRevoked);
        }
        if expires_at <= now {
            return Err(StoreError::SessionExpired);
        }
        let actor = Actor::from_storage(&actor)?;
        Ok(AuthorizedSession {
            actor,
            scope: SessionScope::Installation,
            expires_at,
        })
    }
}

fn digest_bytes(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
