use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::{sha256_hex, Store, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationKind {
    Contract,
    Static,
    Security,
    Dependency,
}

impl VerificationKind {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Contract => "contract",
            Self::Static => "static",
            Self::Security => "security",
            Self::Dependency => "dependency",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Passed,
    Failed,
    Incomplete,
    Skipped,
}

impl VerificationStatus {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Incomplete => "incomplete",
            Self::Skipped => "skipped",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractRecord {
    pub contract_id: String,
    pub revision_id: String,
    pub contract_revision: String,
    pub context_digest: String,
    pub contract_json: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationRecord {
    pub verification_id: String,
    pub revision_id: String,
    pub contract_id: String,
    pub contract_revision: String,
    pub context_digest: String,
    pub kind: VerificationKind,
    pub status: VerificationStatus,
    pub observed_at: u64,
    pub expires_at: u64,
    pub tested_scope: String,
    pub limitations: Vec<String>,
    pub created_at: u64,
}

impl Store {
    pub fn record_contract(
        &mut self,
        revision_id: &str,
        contract_revision: &str,
        context_digest: &str,
        contract_json: &str,
    ) -> Result<ContractRecord, StoreError> {
        self.require_revision(revision_id)?;
        validate_digest("contract_revision", contract_revision)?;
        validate_digest("context_digest", context_digest)?;
        if contract_json.trim().is_empty() {
            return Err(StoreError::InvalidManifest {
                field: "contract_json",
                reason: "must not be empty",
            });
        }
        let contract_id = sha256_hex(
            format!(
                "{}\0{}\0{}\0{}",
                revision_id, contract_revision, context_digest, contract_json
            )
            .as_bytes(),
        );
        let created_at = crate::unix_timestamp()?;
        self.connection.execute(
            "INSERT OR IGNORE INTO capability_contracts(
                contract_id, revision_id, contract_revision, context_digest, contract_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![contract_id, revision_id, contract_revision, context_digest, contract_json, created_at],
        )?;
        Ok(ContractRecord {
            contract_id,
            revision_id: revision_id.to_owned(),
            contract_revision: contract_revision.to_owned(),
            context_digest: context_digest.to_owned(),
            contract_json: contract_json.to_owned(),
            created_at: u64::try_from(created_at)
                .map_err(|_| StoreError::SizeOutOfRange(created_at as u64))?,
        })
    }

    pub fn get_contract(&self, contract_id: &str) -> Result<Option<ContractRecord>, StoreError> {
        let Some(record) = self
            .connection
            .query_row(
                "SELECT contract_id, revision_id, contract_revision, context_digest, contract_json, created_at
                 FROM capability_contracts WHERE contract_id = ?1",
                rusqlite::params![contract_id],
                |row| {
                    Ok(ContractRecord {
                        contract_id: row.get(0)?,
                        revision_id: row.get(1)?,
                        contract_revision: row.get(2)?,
                        context_digest: row.get(3)?,
                        contract_json: row.get(4)?,
                        created_at: row.get::<_, i64>(5)? as u64,
                    })
                },
            )
            .optional()?
        else {
            return Ok(None);
        };
        Ok(Some(record))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_verification(
        &mut self,
        revision_id: &str,
        contract_id: &str,
        contract_revision: &str,
        context_digest: &str,
        kind: VerificationKind,
        status: VerificationStatus,
        observed_at: u64,
        expires_at: u64,
        tested_scope: &str,
        mut limitations: Vec<String>,
    ) -> Result<VerificationRecord, StoreError> {
        self.require_revision(revision_id)?;
        validate_digest("contract_revision", contract_revision)?;
        validate_digest("context_digest", context_digest)?;
        if contract_id.trim().is_empty()
            || tested_scope.trim().is_empty()
            || expires_at <= observed_at
        {
            return Err(StoreError::InvalidManifest {
                field: "verification",
                reason: "invalid identity, scope, or interval",
            });
        }
        limitations.truncate(16);
        let verification_id = sha256_hex(
            format!(
                "{}\0{}\0{}\0{}\0{:?}\0{:?}\0{}\0{}\0{}\0{}",
                revision_id,
                contract_id,
                contract_revision,
                context_digest,
                kind,
                status,
                observed_at,
                expires_at,
                tested_scope,
                limitations.join("\0")
            )
            .as_bytes(),
        );
        let created_at = crate::unix_timestamp()?;
        let limitations_json = serde_json::to_string(&limitations)?;
        self.connection.execute(
            "INSERT OR IGNORE INTO verification_records(
                verification_id, revision_id, contract_id, contract_revision, context_digest,
                kind, status, observed_at, expires_at, tested_scope, limitations_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            rusqlite::params![
                verification_id,
                revision_id,
                contract_id,
                contract_revision,
                context_digest,
                kind.storage_name(),
                status.storage_name(),
                i64::try_from(observed_at).map_err(|_| StoreError::SizeOutOfRange(observed_at))?,
                i64::try_from(expires_at).map_err(|_| StoreError::SizeOutOfRange(expires_at))?,
                tested_scope,
                limitations_json,
                created_at,
            ],
        )?;
        Ok(VerificationRecord {
            verification_id,
            revision_id: revision_id.to_owned(),
            contract_id: contract_id.to_owned(),
            contract_revision: contract_revision.to_owned(),
            context_digest: context_digest.to_owned(),
            kind,
            status,
            observed_at,
            expires_at,
            tested_scope: tested_scope.to_owned(),
            limitations,
            created_at: u64::try_from(created_at)
                .map_err(|_| StoreError::SizeOutOfRange(created_at as u64))?,
        })
    }

    pub fn get_verification(
        &self,
        verification_id: &str,
    ) -> Result<Option<VerificationRecord>, StoreError> {
        let Some(row) = self
            .connection
            .query_row(
                "SELECT verification_id, revision_id, contract_id, contract_revision, context_digest,
                        kind, status, observed_at, expires_at, tested_scope, limitations_json, created_at
                 FROM verification_records WHERE verification_id = ?1",
                rusqlite::params![verification_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?, row.get::<_, String>(4)?, row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?, row.get::<_, i64>(7)?, row.get::<_, i64>(8)?,
                        row.get::<_, String>(9)?, row.get::<_, String>(10)?, row.get::<_, i64>(11)?,
                    ))
                },
            )
            .optional()?
        else {
            return Ok(None);
        };
        let kind = match row.5.as_str() {
            "contract" => VerificationKind::Contract,
            "static" => VerificationKind::Static,
            "security" => VerificationKind::Security,
            "dependency" => VerificationKind::Dependency,
            other => {
                return Err(StoreError::CorruptStore(format!(
                    "unknown verification kind {other}"
                )))
            }
        };
        let status = match row.6.as_str() {
            "passed" => VerificationStatus::Passed,
            "failed" => VerificationStatus::Failed,
            "incomplete" => VerificationStatus::Incomplete,
            "skipped" => VerificationStatus::Skipped,
            other => {
                return Err(StoreError::CorruptStore(format!(
                    "unknown verification status {other}"
                )))
            }
        };
        Ok(Some(VerificationRecord {
            verification_id: row.0,
            revision_id: row.1,
            contract_id: row.2,
            contract_revision: row.3,
            context_digest: row.4,
            kind,
            status,
            observed_at: u64::try_from(row.7)
                .map_err(|_| StoreError::CorruptStore("negative observed_at".to_owned()))?,
            expires_at: u64::try_from(row.8)
                .map_err(|_| StoreError::CorruptStore("negative expires_at".to_owned()))?,
            tested_scope: row.9,
            limitations: serde_json::from_str(&row.10)?,
            created_at: u64::try_from(row.11)
                .map_err(|_| StoreError::CorruptStore("negative created_at".to_owned()))?,
        }))
    }

    fn require_revision(&self, revision_id: &str) -> Result<(), StoreError> {
        if self.get_revision(revision_id)?.is_some() {
            Ok(())
        } else {
            Err(StoreError::AssetNotFound(revision_id.to_owned()))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn test_store() -> (Store, String) {
        let root = std::env::temp_dir().join(format!(
            "weave-verification-{}-{}",
            std::process::id(),
            crate::NEXT_STAGE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let mut store = Store::open(&root).expect("open store");
        let bytes = b"verified asset";
        let manifest = crate::RevisionManifest::new(
            crate::MANIFEST_SCHEMA_VERSION,
            "verification-asset",
            crate::sha256_hex(bytes),
            bytes.len() as u64,
            "test",
            "verification-test",
            None,
            None,
            1,
            None,
            None,
            Vec::new(),
        )
        .expect("manifest");
        let revision = store.put_revision(&manifest, bytes).expect("publish");
        (store, revision.revision_id)
    }

    #[test]
    fn verification_records_round_trip_and_are_append_only() {
        let (mut store, revision_id) = test_store();
        let contract_revision = "a".repeat(64);
        let context_digest = "b".repeat(64);
        let contract = store
            .record_contract(
                &revision_id,
                &contract_revision,
                &context_digest,
                r#"{\"inputs\":[]}"#,
            )
            .expect("record contract");
        let record = store
            .record_verification(
                &revision_id,
                &contract.contract_id,
                &contract_revision,
                &context_digest,
                VerificationKind::Contract,
                VerificationStatus::Passed,
                10,
                100,
                "unit:valid-inputs",
                vec!["security is separately verified".to_owned()],
            )
            .expect("record verification");
        assert_eq!(
            store
                .get_verification(&record.verification_id)
                .expect("read verification"),
            Some(record.clone())
        );
        assert!(store.connection.execute(
            "UPDATE verification_records SET tested_scope = 'tampered' WHERE verification_id = ?1",
            rusqlite::params![record.verification_id]
        ).is_err());
        assert!(store
            .connection
            .execute(
                "DELETE FROM verification_records WHERE verification_id = ?1",
                rusqlite::params![record.verification_id]
            )
            .is_err());
        let root = store.root().to_owned();
        drop(store);
        std::fs::remove_dir_all(root).expect("remove test store");
    }
}

fn validate_digest(field: &'static str, value: &str) -> Result<(), StoreError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err(StoreError::InvalidDigest {
            field,
            value: value.to_owned(),
        });
    }
    Ok(())
}
