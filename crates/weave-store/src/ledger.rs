use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::{sha256_hex, Store, StoreError};

const MAX_OPERATION_ID: usize = 128;
const MAX_STAGE: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsageRecord {
    pub operation_id: String,
    pub stage: String,
    pub payload_bytes: u64,
    pub measured_tokens: Option<u64>,
    pub estimated_tokens: Option<u64>,
    pub tokenizer: Option<String>,
    pub max_payload_bytes: u64,
    pub requested_max_tokens: Option<u64>,
    pub truncated: bool,
    pub backend_model_calls: u32,
    pub tool_calls: u32,
    pub retries: u32,
    pub cache_hits: u32,
    pub cache_misses: u32,
    pub wall_time_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenLedgerEntry {
    pub ledger_id: String,
    pub usage: TokenUsageRecord,
    pub created_at: i64,
}

impl Store {
    pub fn record_token_usage(
        &mut self,
        usage: TokenUsageRecord,
    ) -> Result<TokenLedgerEntry, StoreError> {
        validate_usage(&usage)?;
        let ledger_id = sha256_hex(
            serde_json::to_string(&usage)
                .map_err(StoreError::Serialization)?
                .as_bytes(),
        );
        let created_at = crate::unix_timestamp()?;
        self.connection.execute(
            "INSERT OR IGNORE INTO token_ledger(
                ledger_id, operation_id, stage, payload_bytes, measured_tokens,
                estimated_tokens, tokenizer, max_payload_bytes, requested_max_tokens,
                truncated, backend_model_calls, tool_calls, retries, cache_hits,
                cache_misses, wall_time_ms, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            rusqlite::params![
                ledger_id,
                usage.operation_id,
                usage.stage,
                i64::try_from(usage.payload_bytes)
                    .map_err(|_| StoreError::SizeOutOfRange(usage.payload_bytes))?,
                usage
                    .measured_tokens
                    .map(i64::try_from)
                    .transpose()
                    .map_err(|_| StoreError::SizeOutOfRange(usage.measured_tokens.unwrap_or(0)))?,
                usage
                    .estimated_tokens
                    .map(i64::try_from)
                    .transpose()
                    .map_err(|_| StoreError::SizeOutOfRange(usage.estimated_tokens.unwrap_or(0)))?,
                usage.tokenizer,
                i64::try_from(usage.max_payload_bytes)
                    .map_err(|_| StoreError::SizeOutOfRange(usage.max_payload_bytes))?,
                usage
                    .requested_max_tokens
                    .map(i64::try_from)
                    .transpose()
                    .map_err(|_| StoreError::SizeOutOfRange(
                        usage.requested_max_tokens.unwrap_or(0)
                    ))?,
                usage.truncated,
                usage.backend_model_calls,
                usage.tool_calls,
                usage.retries,
                usage.cache_hits,
                usage.cache_misses,
                i64::try_from(usage.wall_time_ms)
                    .map_err(|_| StoreError::SizeOutOfRange(usage.wall_time_ms))?,
                created_at,
            ],
        )?;
        Ok(TokenLedgerEntry {
            ledger_id,
            usage,
            created_at,
        })
    }

    pub fn get_token_usage(&self, ledger_id: &str) -> Result<Option<TokenLedgerEntry>, StoreError> {
        let Some(values) = self
            .connection
            .query_row(
                "SELECT ledger_id, operation_id, stage, payload_bytes, measured_tokens,
                    estimated_tokens, tokenizer, max_payload_bytes, requested_max_tokens,
                    truncated, backend_model_calls, tool_calls, retries, cache_hits,
                    cache_misses, wall_time_ms, created_at
             FROM token_ledger WHERE ledger_id = ?1",
                rusqlite::params![ledger_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, Option<i64>>(4)?,
                        row.get::<_, Option<i64>>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, i64>(7)?,
                        row.get::<_, Option<i64>>(8)?,
                        row.get::<_, bool>(9)?,
                        row.get::<_, u32>(10)?,
                        row.get::<_, u32>(11)?,
                        row.get::<_, u32>(12)?,
                        row.get::<_, u32>(13)?,
                        row.get::<_, u32>(14)?,
                        row.get::<_, i64>(15)?,
                        row.get::<_, i64>(16)?,
                    ))
                },
            )
            .optional()?
        else {
            return Ok(None);
        };
        let usage = TokenUsageRecord {
            operation_id: values.1,
            stage: values.2,
            payload_bytes: to_u64(values.3)?,
            measured_tokens: values.4.map(to_u64).transpose()?,
            estimated_tokens: values.5.map(to_u64).transpose()?,
            tokenizer: values.6,
            max_payload_bytes: to_u64(values.7)?,
            requested_max_tokens: values.8.map(to_u64).transpose()?,
            truncated: values.9,
            backend_model_calls: values.10,
            tool_calls: values.11,
            retries: values.12,
            cache_hits: values.13,
            cache_misses: values.14,
            wall_time_ms: to_u64(values.15)?,
        };
        Ok(Some(TokenLedgerEntry {
            ledger_id: values.0,
            usage,
            created_at: values.16,
        }))
    }
}

fn validate_usage(usage: &TokenUsageRecord) -> Result<(), StoreError> {
    if usage.operation_id.trim().is_empty() || usage.operation_id.len() > MAX_OPERATION_ID {
        return Err(StoreError::InvalidOperation {
            field: "operation_id",
            reason: "must be non-empty and bounded",
        });
    }
    if usage.stage.trim().is_empty() || usage.stage.len() > MAX_STAGE {
        return Err(StoreError::InvalidOperation {
            field: "stage",
            reason: "must be non-empty and bounded",
        });
    }
    if usage.max_payload_bytes == 0 || usage.payload_bytes > usage.max_payload_bytes {
        return Err(StoreError::InvalidOperation {
            field: "payload_bytes",
            reason: "must fit the declared payload budget",
        });
    }
    if usage.backend_model_calls > 100_000 || usage.tool_calls > 100_000 || usage.retries > 100_000
    {
        return Err(StoreError::InvalidOperation {
            field: "calls",
            reason: "counter exceeds bound",
        });
    }
    Ok(())
}

fn to_u64(value: i64) -> Result<u64, StoreError> {
    u64::try_from(value)
        .map_err(|_| StoreError::CorruptStore("negative token ledger value".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_usage_round_trips_and_deduplicates() {
        let root = std::env::temp_dir().join(format!("weave-ledger-{}", std::process::id()));
        let mut store = Store::open(&root).expect("open store");
        let usage = TokenUsageRecord {
            operation_id: "find-1".into(),
            stage: "selection".into(),
            payload_bytes: 20,
            measured_tokens: Some(5),
            estimated_tokens: None,
            tokenizer: Some("test".into()),
            max_payload_bytes: 100,
            requested_max_tokens: Some(10),
            truncated: false,
            backend_model_calls: 1,
            tool_calls: 2,
            retries: 0,
            cache_hits: 1,
            cache_misses: 0,
            wall_time_ms: 12,
        };
        let first = store.record_token_usage(usage.clone()).expect("record");
        let second = store.record_token_usage(usage).expect("repeat");
        assert_eq!(first.ledger_id, second.ledger_id);
        assert_eq!(
            store.get_token_usage(&first.ledger_id).expect("read"),
            Some(first)
        );
        let root = store.root().to_owned();
        drop(store);
        std::fs::remove_dir_all(root).expect("remove store");
    }
}
