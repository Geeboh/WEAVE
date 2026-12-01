use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{random_hex, sha256_hex, StoreError};

const DIAGNOSTIC_SCHEMA_VERSION: &str = "1.0";
const REDACTION_POLICY_VERSION: &str = "1.0";
const MAX_EVENT_ID: usize = 128;
const MAX_OPERATION_ID: usize = 128;
const MAX_CORRELATION_ID: usize = 128;
const MAX_STAGE: usize = 80;
const MAX_EVENT: usize = 100;
const MAX_MESSAGE: usize = 800;
const MAX_CONTEXT_KEY: usize = 80;
const MAX_CONTEXT_VALUE: usize = 800;
const MAX_ERROR_CODE: usize = 80;
const MAX_REMEDIATION: usize = 500;
const MAX_COUNTERS: usize = 64;
const MAX_CONTEXT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticLevel {
    Debug,
    Info,
    Warning,
    Error,
}

impl Default for DiagnosticLevel {
    fn default() -> Self {
        Self::Info
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiagnosticResource {
    pub rss_bytes: Option<u64>,
    pub cpu_ms: Option<u64>,
}

impl Default for DiagnosticResource {
    fn default() -> Self {
        Self {
            rss_bytes: None,
            cpu_ms: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiagnosticError {
    pub code: String,
    pub retryable: bool,
    pub safe_detail: String,
    pub remediation_hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiagnosticRedaction {
    pub policy_version: String,
    pub applied: bool,
    pub raw_source_included: bool,
    pub secret_values_included: bool,
}

impl Default for DiagnosticRedaction {
    fn default() -> Self {
        Self {
            policy_version: REDACTION_POLICY_VERSION.to_owned(),
            applied: true,
            raw_source_included: false,
            secret_values_included: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiagnosticEvent {
    pub schema_version: String,
    pub event_id: String,
    pub timestamp: String,
    pub level: DiagnosticLevel,
    pub operation_id: String,
    pub correlation_id: String,
    pub stage: String,
    pub event: String,
    pub message: String,
    pub duration_ms: u64,
    pub counters: BTreeMap<String, f64>,
    pub resource: DiagnosticResource,
    pub context: BTreeMap<String, String>,
    pub error: Option<DiagnosticError>,
    pub redaction: DiagnosticRedaction,
}

impl DiagnosticEvent {
    pub fn new(
        level: DiagnosticLevel,
        operation_id: impl Into<String>,
        correlation_id: impl Into<String>,
        stage: impl Into<String>,
        event: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            schema_version: DIAGNOSTIC_SCHEMA_VERSION.to_owned(),
            event_id: random_hex(16).unwrap_or_else(|_| sha256_hex(b"diagnostic-event")),
            timestamp: crate::recovery::utc_timestamp(),
            level,
            operation_id: operation_id.into(),
            correlation_id: correlation_id.into(),
            stage: stage.into(),
            event: event.into(),
            message: message.into(),
            duration_ms: 0,
            counters: BTreeMap::new(),
            resource: DiagnosticResource::default(),
            context: BTreeMap::new(),
            error: None,
            redaction: DiagnosticRedaction::default(),
        }
    }

    pub fn info(
        operation_id: impl Into<String>,
        correlation_id: impl Into<String>,
        stage: impl Into<String>,
        event: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(
            DiagnosticLevel::Info,
            operation_id,
            correlation_id,
            stage,
            event,
            message,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagnosticLimits {
    pub max_events: usize,
    pub max_bytes: usize,
    pub max_message_bytes: usize,
    pub max_context_entries: usize,
    pub max_context_value_bytes: usize,
    pub max_counter_entries: usize,
}

impl Default for DiagnosticLimits {
    fn default() -> Self {
        Self {
            max_events: 2_000,
            max_bytes: 2 * 1024 * 1024,
            max_message_bytes: MAX_MESSAGE,
            max_context_entries: MAX_CONTEXT,
            max_context_value_bytes: MAX_CONTEXT_VALUE,
            max_counter_entries: MAX_COUNTERS,
        }
    }
}

pub struct DiagnosticWriter {
    path: PathBuf,
    file: File,
    limits: DiagnosticLimits,
    events_written: usize,
    bytes_written: usize,
}

impl std::fmt::Debug for DiagnosticWriter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DiagnosticWriter")
            .field("limits", &self.limits)
            .field("events_written", &self.events_written)
            .field("bytes_written", &self.bytes_written)
            .finish()
    }
}

impl DiagnosticWriter {
    pub fn new(path: impl AsRef<Path>, limits: DiagnosticLimits) -> Result<Self, StoreError> {
        if limits.max_events == 0 || limits.max_bytes == 0 {
            return Err(StoreError::DiagnosticLimitExceeded { resource: "limits" });
        }
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let existing = match fs::metadata(&path) {
            Ok(metadata) => {
                let bytes = usize::try_from(metadata.len()).map_err(|_| {
                    StoreError::DiagnosticLimitExceeded {
                        resource: "file_bytes",
                    }
                })?;
                if bytes > limits.max_bytes {
                    return Err(StoreError::DiagnosticLimitExceeded {
                        resource: "file_bytes",
                    });
                }
                bytes
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
            Err(error) => return Err(StoreError::Io(error)),
        };
        let events_written = if existing == 0 {
            0
        } else {
            let mut bytes = Vec::with_capacity(existing);
            File::open(&path)?.read_to_end(&mut bytes)?;
            bytes.iter().filter(|byte| **byte == b'\n').count()
        };
        if events_written > limits.max_events {
            return Err(StoreError::DiagnosticLimitExceeded { resource: "events" });
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            path,
            file,
            limits,
            events_written,
            bytes_written: existing,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append(&mut self, event: DiagnosticEvent) -> Result<(), StoreError> {
        if self.events_written >= self.limits.max_events {
            return Err(StoreError::DiagnosticLimitExceeded { resource: "events" });
        }
        let event = redact_event(event, self.limits);
        let mut line = serde_json::to_vec(&event)?;
        line.push(b'\n');
        if self.bytes_written.saturating_add(line.len()) > self.limits.max_bytes {
            return Err(StoreError::DiagnosticLimitExceeded {
                resource: "file_bytes",
            });
        }
        self.file.write_all(&line)?;
        self.file.sync_data()?;
        self.events_written += 1;
        self.bytes_written += line.len();
        Ok(())
    }

    pub fn write_event(&mut self, event: DiagnosticEvent) -> Result<(), StoreError> {
        self.append(event)
    }

    pub fn event_count(&self) -> usize {
        self.events_written
    }

    pub fn byte_count(&self) -> usize {
        self.bytes_written
    }
}

fn redact_event(mut event: DiagnosticEvent, limits: DiagnosticLimits) -> DiagnosticEvent {
    let mut secrets = Vec::new();
    for (key, value) in &event.context {
        if is_sensitive_key(key) && !value.is_empty() {
            secrets.push(value.clone());
        }
    }
    if let Some(error) = &event.error {
        if !error.safe_detail.is_empty() && is_sensitive_text(&error.safe_detail) {
            secrets.push(error.safe_detail.clone());
        }
    }
    event.schema_version = DIAGNOSTIC_SCHEMA_VERSION.to_owned();
    event.event_id = bounded_identifier(redact_text(&event.event_id, &secrets), MAX_EVENT_ID);
    event.timestamp = bounded(event.timestamp, 64);
    event.operation_id =
        bounded_identifier(redact_text(&event.operation_id, &secrets), MAX_OPERATION_ID);
    event.correlation_id = bounded_identifier(
        redact_text(&event.correlation_id, &secrets),
        MAX_CORRELATION_ID,
    );
    event.stage = bounded(redact_text(&event.stage, &secrets), MAX_STAGE);
    event.event = bounded(redact_text(&event.event, &secrets), MAX_EVENT);
    event.message = bounded(
        redact_text(&event.message, &secrets),
        limits.max_message_bytes.min(MAX_MESSAGE),
    );

    let mut counters = BTreeMap::new();
    for (key, value) in event.counters {
        if counters.len() >= limits.max_counter_entries || !value.is_finite() {
            break;
        }
        let key = bounded(redact_text(&key, &secrets), MAX_CONTEXT_KEY);
        if !key.is_empty() {
            counters.insert(key, value);
        }
    }
    event.counters = counters;

    let mut context = BTreeMap::new();
    for (key, value) in event.context {
        if context.len() >= limits.max_context_entries {
            break;
        }
        let key = bounded(redact_text(&key, &secrets), MAX_CONTEXT_KEY);
        if key.is_empty() {
            continue;
        }
        let value = if is_sensitive_key(&key) {
            "[REDACTED]".to_owned()
        } else {
            bounded(
                redact_text(&value, &secrets),
                limits.max_context_value_bytes.min(MAX_CONTEXT_VALUE),
            )
        };
        context.insert(key, value);
    }
    event.context = context;

    event.error = event.error.map(|mut error| {
        error.code = bounded(redact_text(&error.code, &secrets), MAX_ERROR_CODE);
        error.safe_detail = bounded(redact_text(&error.safe_detail, &secrets), MAX_MESSAGE);
        error.remediation_hint = bounded(
            redact_text(&error.remediation_hint, &secrets),
            MAX_REMEDIATION,
        );
        error
    });
    event.redaction = DiagnosticRedaction::default();
    event
}

fn is_sensitive_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    [
        "token",
        "secret",
        "password",
        "credential",
        "authorization",
        "source_body",
        "source_content",
        "canonical_path",
        "source_path",
        "file_path",
        "query",
    ]
    .iter()
    .any(|part| key.contains(part))
        || key == "body"
        || key == "content"
        || key.ends_with("_path")
}

fn is_sensitive_text(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "token=",
        "secret=",
        "password=",
        "credential=",
        "authorization:",
        "bearer ",
        "path=",
    ]
    .iter()
    .any(|part| lower.contains(part))
}
fn redact_text(value: &str, secrets: &[String]) -> String {
    let mut output = value.to_owned();
    for secret in secrets {
        if !secret.is_empty() {
            output = output.replace(secret, "[REDACTED]");
        }
    }
    let mut redacted = String::with_capacity(output.len());
    let mut index = 0;
    let bytes = output.as_bytes();
    while index < bytes.len() {
        let rest = &output[index..];
        let lower = rest.to_ascii_lowercase();
        let key = [
            "token=",
            "secret=",
            "password=",
            "credential=",
            "authorization:",
            "bearer ",
            "path=",
        ]
        .iter()
        .find(|marker| lower.starts_with(**marker));
        let Some(marker) = key else {
            let character = rest.chars().next().expect("nonempty rest");
            redacted.push(character);
            index += character.len_utf8();
            continue;
        };
        redacted.push_str(&rest[..marker.len()]);
        index += marker.len();
        while index < bytes.len() {
            let character = output[index..].chars().next().expect("nonempty secret");
            if character.is_whitespace() || matches!(character, ',' | ';' | '"' | '\'') {
                break;
            }
            index += character.len_utf8();
        }
        redacted.push_str("[REDACTED]");
    }
    redacted
}

fn bounded(value: String, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value;
    }
    if max_chars <= 14 {
        return value.chars().take(max_chars).collect();
    }
    let keep = max_chars - 14;
    let mut output: String = value.chars().take(keep).collect();
    output.push_str("...[truncated]");
    output
}

fn bounded_identifier(value: String, max_chars: usize) -> String {
    let mut output: String = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | ':' | '/' | '-')
            {
                character
            } else {
                '_'
            }
        })
        .take(max_chars)
        .collect();
    if output.is_empty() {
        output.push_str("unknown");
    } else if !output
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphanumeric())
    {
        output.insert(0, 'x');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn writer_redacts_secrets_and_bounds_events() {
        let path = std::env::temp_dir().join(format!(
            "weave-diagnostic-{}-{}",
            std::process::id(),
            NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let mut writer = DiagnosticWriter::new(
            &path,
            DiagnosticLimits {
                max_events: 1,
                max_bytes: 4096,
                ..DiagnosticLimits::default()
            },
        )
        .expect("writer");
        let mut event =
            DiagnosticEvent::info("op", "corr", "backup", "failed", "secret=synthetic-secret");
        event
            .context
            .insert("token".to_owned(), "synthetic-secret".to_owned());
        writer.append(event).expect("append");
        let text = fs::read_to_string(&path).expect("read");
        assert!(!text.contains("synthetic-secret"));
        assert!(text.contains("[REDACTED]"));
        assert!(writer
            .append(DiagnosticEvent::info("op", "corr", "backup", "again", "x"))
            .is_err());
        fs::remove_file(path).expect("remove");
    }
}
