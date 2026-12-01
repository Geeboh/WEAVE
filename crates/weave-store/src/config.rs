use std::net::IpAddr;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{unix_timestamp, Store, StoreError};

pub const DEFAULT_LISTEN_HOST: &str = "0.0.0.0";
pub const DEFAULT_PORT: u16 = 8767;
pub const DEFAULT_SETUP_TTL_SECONDS: u64 = 600;
pub const DEFAULT_SESSION_TTL_SECONDS: u64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    Installation,
    Project(String),
    Source(String),
    Operation(String),
}

impl Scope {
    pub fn project(id: impl Into<String>) -> Self {
        Self::Project(id.into())
    }

    pub fn source(id: impl Into<String>) -> Self {
        Self::Source(id.into())
    }

    pub fn operation(id: impl Into<String>) -> Self {
        Self::Operation(id.into())
    }

    pub(crate) fn validate(&self) -> Result<(), StoreError> {
        match self {
            Self::Installation => Ok(()),
            Self::Project(id) | Self::Source(id) | Self::Operation(id) => {
                if id.trim().is_empty() || id.contains('\0') {
                    Err(StoreError::InvalidScope(
                        "scope identifier is empty or invalid".to_owned(),
                    ))
                } else {
                    Ok(())
                }
            }
        }
    }

    pub(crate) fn storage_key(&self) -> Result<String, StoreError> {
        self.validate()?;
        Ok(match self {
            Self::Installation => "installation".to_owned(),
            Self::Project(id) => format!("project:{id}"),
            Self::Source(id) => format!("source:{id}"),
            Self::Operation(id) => format!("operation:{id}"),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingKey {
    ListenHost,
    Port,
    AdvertisedHost,
    SetupTtlSeconds,
    SessionTtlSeconds,
}

impl SettingKey {
    pub(crate) fn storage_name(self) -> &'static str {
        match self {
            Self::ListenHost => "listen_host",
            Self::Port => "port",
            Self::AdvertisedHost => "advertised_host",
            Self::SetupTtlSeconds => "setup_ttl_seconds",
            Self::SessionTtlSeconds => "session_ttl_seconds",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingValue {
    String(String),
    Port(u16),
    Seconds(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfigOrigin {
    Default,
    Scope(Scope),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveConfig {
    pub listen_host: String,
    pub port: u16,
    pub advertised_host: Option<String>,
    pub setup_ttl_seconds: u64,
    pub session_ttl_seconds: u64,
    pub listen_host_origin: ConfigOrigin,
    pub port_origin: ConfigOrigin,
    pub advertised_host_origin: ConfigOrigin,
    pub setup_ttl_seconds_origin: ConfigOrigin,
    pub session_ttl_seconds_origin: ConfigOrigin,
}

impl EffectiveConfig {
    pub(crate) fn defaults() -> Self {
        Self {
            listen_host: DEFAULT_LISTEN_HOST.to_owned(),
            port: DEFAULT_PORT,
            advertised_host: None,
            setup_ttl_seconds: DEFAULT_SETUP_TTL_SECONDS,
            session_ttl_seconds: DEFAULT_SESSION_TTL_SECONDS,
            listen_host_origin: ConfigOrigin::Default,
            port_origin: ConfigOrigin::Default,
            advertised_host_origin: ConfigOrigin::Default,
            setup_ttl_seconds_origin: ConfigOrigin::Default,
            session_ttl_seconds_origin: ConfigOrigin::Default,
        }
    }
}

impl Default for EffectiveConfig {
    fn default() -> Self {
        Self::defaults()
    }
}

impl Store {
    pub fn set_setting(
        &mut self,
        scope: Scope,
        key: SettingKey,
        value: SettingValue,
    ) -> Result<(), StoreError> {
        scope.validate()?;
        validate_value(key, &value)?;
        let scope_key = scope.storage_key()?;
        let value_json = value_json(&value)?;
        let created_at = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO settings_overrides(scope, key, value_json) VALUES (?1, ?2, ?3)
             ON CONFLICT(scope, key) DO UPDATE SET value_json = excluded.value_json",
            params![scope_key, key.storage_name(), value_json],
        )?;
        let event_json = serde_json::json!({
            "scope": scope_key,
            "key": key.storage_name(),
            "value": value_json,
        })
        .to_string();
        transaction.execute(
            "INSERT INTO audit_events(event_type, revision_id, event_json, created_at)
             VALUES (?1, NULL, ?2, ?3)",
            params!["setting_set", event_json, created_at],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn reset_setting(&mut self, scope: Scope, key: SettingKey) -> Result<bool, StoreError> {
        scope.validate()?;
        let scope_key = scope.storage_key()?;
        let created_at = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        let deleted = transaction.execute(
            "DELETE FROM settings_overrides WHERE scope = ?1 AND key = ?2",
            params![scope_key, key.storage_name()],
        )?;
        let event_json = serde_json::json!({
            "scope": scope_key,
            "key": key.storage_name(),
            "deleted": deleted != 0,
        })
        .to_string();
        transaction.execute(
            "INSERT INTO audit_events(event_type, revision_id, event_json, created_at)
             VALUES (?1, NULL, ?2, ?3)",
            params!["setting_reset", event_json, created_at],
        )?;
        transaction.commit()?;
        Ok(deleted != 0)
    }

    pub fn effective_config(
        &self,
        project: Option<&str>,
        source: Option<&str>,
        operation: Option<&str>,
    ) -> Result<EffectiveConfig, StoreError> {
        let mut scopes = Vec::with_capacity(4);
        scopes.push(Scope::Installation);
        if let Some(project) = project {
            scopes.push(Scope::Project(project.to_owned()));
        }
        if let Some(source) = source {
            scopes.push(Scope::Source(source.to_owned()));
        }
        if let Some(operation) = operation {
            scopes.push(Scope::Operation(operation.to_owned()));
        }
        self.effective_config_for(&scopes)
    }

    pub fn effective_config_for(&self, scopes: &[Scope]) -> Result<EffectiveConfig, StoreError> {
        for scope in scopes {
            scope.validate()?;
        }
        let mut ordered = vec![Scope::Installation];
        for expected_rank in 1..=3 {
            if let Some(scope) = scopes
                .iter()
                .find(|scope| scope_rank(scope) == expected_rank)
            {
                ordered.push((*scope).clone());
            }
        }

        let mut effective = EffectiveConfig::defaults();
        for scope in &ordered {
            let scope_key = scope.storage_key()?;
            let unknown_key: Option<String> = self
                .connection
                .query_row(
                    "SELECT key FROM settings_overrides
                     WHERE scope = ?1
                       AND key NOT IN (
                           'listen_host', 'port', 'advertised_host',
                           'setup_ttl_seconds', 'session_ttl_seconds'
                       )
                     LIMIT 1",
                    params![scope_key],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(unknown_key) = unknown_key {
                return Err(StoreError::CorruptStore(format!(
                    "unknown setting key {unknown_key} in {scope_key}"
                )));
            }
            for key in [
                SettingKey::ListenHost,
                SettingKey::Port,
                SettingKey::AdvertisedHost,
                SettingKey::SetupTtlSeconds,
                SettingKey::SessionTtlSeconds,
            ] {
                let value_json = self
                    .connection
                    .query_row(
                        "SELECT value_json FROM settings_overrides WHERE scope = ?1 AND key = ?2",
                        params![scope_key, key.storage_name()],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()?;
                let Some(value_json) = value_json else {
                    continue;
                };
                let value = parse_value(key, &value_json).map_err(|_| {
                    StoreError::CorruptStore(format!(
                        "invalid setting value for {} in {scope_key}",
                        key.storage_name()
                    ))
                })?;
                apply_value(&mut effective, scope, key, value)?;
            }
        }
        Ok(effective)
    }
}

fn scope_rank(scope: &Scope) -> u8 {
    match scope {
        Scope::Installation => 0,
        Scope::Project(_) => 1,
        Scope::Source(_) => 2,
        Scope::Operation(_) => 3,
    }
}

fn validate_value(key: SettingKey, value: &SettingValue) -> Result<(), StoreError> {
    let valid = match (key, value) {
        (SettingKey::ListenHost, SettingValue::String(host)) => {
            validate_host(host) && !is_loopback_host(host)
        }
        (SettingKey::AdvertisedHost, SettingValue::String(host)) => validate_host(host),
        (SettingKey::Port, SettingValue::Port(port)) => *port != 0,
        (
            SettingKey::SetupTtlSeconds | SettingKey::SessionTtlSeconds,
            SettingValue::Seconds(seconds),
        ) => *seconds > 0 && i64::try_from(*seconds).is_ok(),
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(StoreError::InvalidSetting {
            key: key.storage_name().to_owned(),
            reason: "value has wrong type or is outside the allowed range",
        })
    }
}

fn validate_host(host: &str) -> bool {
    !host.trim().is_empty()
        && host.len() <= 255
        && host
            .bytes()
            .all(|byte| !byte.is_ascii_whitespace() && !byte.is_ascii_control())
}

fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<IpAddr>()
            .map(|address| address.is_loopback())
            .unwrap_or(false)
}

fn value_json(value: &SettingValue) -> Result<String, StoreError> {
    Ok(match value {
        SettingValue::String(value) => serde_json::to_string(value)?,
        SettingValue::Port(value) => value.to_string(),
        SettingValue::Seconds(value) => value.to_string(),
    })
}

fn parse_value(key: SettingKey, value_json: &str) -> Result<SettingValue, StoreError> {
    let value = match key {
        SettingKey::ListenHost | SettingKey::AdvertisedHost => {
            SettingValue::String(serde_json::from_str(value_json)?)
        }
        SettingKey::Port => SettingValue::Port(
            u64::from(serde_json::from_str::<u16>(value_json)?)
                .try_into()
                .map_err(|_| StoreError::CorruptStore("port is out of range".to_owned()))?,
        ),
        SettingKey::SetupTtlSeconds | SettingKey::SessionTtlSeconds => {
            SettingValue::Seconds(serde_json::from_str(value_json)?)
        }
    };
    validate_value(key, &value)?;
    Ok(value)
}

fn apply_value(
    effective: &mut EffectiveConfig,
    scope: &Scope,
    key: SettingKey,
    value: SettingValue,
) -> Result<(), StoreError> {
    validate_value(key, &value)?;
    let origin = ConfigOrigin::Scope(scope.clone());
    match (key, value) {
        (SettingKey::ListenHost, SettingValue::String(value)) => {
            effective.listen_host = value;
            effective.listen_host_origin = origin;
        }
        (SettingKey::Port, SettingValue::Port(value)) => {
            effective.port = value;
            effective.port_origin = origin;
        }
        (SettingKey::AdvertisedHost, SettingValue::String(value)) => {
            effective.advertised_host = Some(value);
            effective.advertised_host_origin = origin;
        }
        (SettingKey::SetupTtlSeconds, SettingValue::Seconds(value)) => {
            effective.setup_ttl_seconds = value;
            effective.setup_ttl_seconds_origin = origin;
        }
        (SettingKey::SessionTtlSeconds, SettingValue::Seconds(value)) => {
            effective.session_ttl_seconds = value;
            effective.session_ttl_seconds_origin = origin;
        }
        _ => {
            return Err(StoreError::CorruptStore(
                "setting type did not match key".to_owned(),
            ))
        }
    }
    Ok(())
}
