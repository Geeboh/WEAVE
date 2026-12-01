use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, DatabaseName, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{
    random_hex, sha256_file, sha256_hex, sync_directory, unix_timestamp, Store, StoreError,
    SCHEMA_VERSION,
};

const BACKUP_MANIFEST_VERSION: &str = "1.0";
const BACKUP_KIND: &str = "full";
const DATABASE_FILE: &str = "catalogue.sqlite3";
const MANIFEST_FILE: &str = "manifest.json";
const OBJECTS_DIRECTORY: &str = "objects/sha256";
const PRODUCT_VERSION: &str = "0.0.0";
const DEFAULT_MAX_OBJECTS: usize = 100_000;
const DEFAULT_MAX_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const DEFAULT_MAX_DATABASE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const DEFAULT_MAX_MANIFEST_BYTES: usize = 16 * 1024 * 1024;
const MAX_BACKUP_ID: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupLimits {
    pub max_objects: usize,
    pub max_bytes: u64,
    pub max_database_bytes: u64,
    pub max_manifest_bytes: usize,
}

impl Default for BackupLimits {
    fn default() -> Self {
        Self {
            max_objects: DEFAULT_MAX_OBJECTS,
            max_bytes: DEFAULT_MAX_BYTES,
            max_database_bytes: DEFAULT_MAX_DATABASE_BYTES,
            max_manifest_bytes: DEFAULT_MAX_MANIFEST_BYTES,
        }
    }
}

impl BackupLimits {
    fn validate(self) -> Result<Self, StoreError> {
        if self.max_objects == 0 {
            return Err(StoreError::RecoveryLimitExceeded {
                resource: "objects",
            });
        }
        if self.max_bytes == 0 {
            return Err(StoreError::RecoveryLimitExceeded { resource: "bytes" });
        }
        if self.max_database_bytes == 0 {
            return Err(StoreError::RecoveryLimitExceeded {
                resource: "database_bytes",
            });
        }
        if self.max_manifest_bytes == 0 {
            return Err(StoreError::RecoveryLimitExceeded {
                resource: "manifest_bytes",
            });
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupObject {
    pub digest: String,
    pub size_bytes: u64,
    pub present_in: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupCheckpoint {
    pub database_digest: String,
    pub catalogue_high_water: u64,
    pub object_manifest_digest: String,
    pub journal_position: String,
    pub consistency: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupEncryption {
    pub enabled: bool,
    pub provider: Option<String>,
    pub key_reference: Option<String>,
    pub key_material_embedded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupIntegrity {
    pub manifest_digest: String,
    pub signature_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupRestorePrerequisites {
    pub minimum_reader_version: String,
    pub required_ancestors: Vec<String>,
    pub secrets_required: Vec<String>,
    pub validation_report_ref: Option<String>,
    pub last_tested_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupSecurity {
    pub trust_state: String,
    pub reapply_current_blocks: bool,
    pub auto_execute_assets_on_restore: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupManifest {
    pub schema_version: String,
    pub backup_id: String,
    pub created_at: String,
    pub kind: String,
    pub parent_backup_id: Option<String>,
    pub product_version: String,
    pub database_schema_version: u32,
    pub checkpoint: BackupCheckpoint,
    pub objects: Vec<BackupObject>,
    pub included: Vec<String>,
    pub exclusions: Vec<String>,
    pub encryption: BackupEncryption,
    pub integrity: BackupIntegrity,
    pub restore: BackupRestorePrerequisites,
    pub security: BackupSecurity,
}

impl BackupManifest {
    fn validate(&self) -> Result<(), StoreError> {
        if self.schema_version != BACKUP_MANIFEST_VERSION {
            return Err(StoreError::UnsupportedSchemaVersion {
                found: self.schema_version.parse().unwrap_or(0),
                supported: 1,
            });
        }
        if self.backup_id.is_empty() || self.backup_id.len() > MAX_BACKUP_ID {
            return Err(recovery_failure(
                "BACKUP_MANIFEST_INVALID",
                "backup ID is empty or too long",
            ));
        }
        if !self
            .backup_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:/-".contains(&byte))
        {
            return Err(recovery_failure(
                "BACKUP_MANIFEST_INVALID",
                "backup ID contains an invalid character",
            ));
        }
        if self.kind != BACKUP_KIND || self.parent_backup_id.is_some() {
            return Err(recovery_failure(
                "BACKUP_MANIFEST_INVALID",
                "only standalone full backups are supported",
            ));
        }
        if self.database_schema_version == 0 || self.database_schema_version > SCHEMA_VERSION {
            return Err(recovery_failure(
                "BACKUP_SCHEMA_UNSUPPORTED",
                "backup database schema is not supported",
            ));
        }
        validate_digest_field("database_digest", &self.checkpoint.database_digest)?;
        validate_digest_field(
            "object_manifest_digest",
            &self.checkpoint.object_manifest_digest,
        )?;
        if self.checkpoint.consistency != "transactional_snapshot" {
            return Err(recovery_failure(
                "BACKUP_MANIFEST_INVALID",
                "snapshot consistency marker is invalid",
            ));
        }
        let mut digests = HashSet::with_capacity(self.objects.len());
        let mut previous: Option<String> = None;
        for object in &self.objects {
            validate_digest_field("object_digest", &object.digest)?;
            if object.present_in != "this_backup" {
                return Err(recovery_failure(
                    "BACKUP_MANIFEST_INVALID",
                    "full backup object must be present in this backup",
                ));
            }
            if !digests.insert(object.digest.clone()) {
                return Err(recovery_failure(
                    "BACKUP_MANIFEST_INVALID",
                    "duplicate object digest",
                ));
            }
            if previous
                .as_ref()
                .is_some_and(|value| value >= &object.digest)
            {
                return Err(recovery_failure(
                    "BACKUP_MANIFEST_INVALID",
                    "objects are not sorted by digest",
                ));
            }
            previous = Some(object.digest.clone());
        }
        if self.included.is_empty() || self.included.iter().any(|value| value.trim().is_empty()) {
            return Err(recovery_failure(
                "BACKUP_MANIFEST_INVALID",
                "included sections are empty",
            ));
        }
        if self.encryption.enabled
            || self.encryption.provider.is_some()
            || self.encryption.key_reference.is_some()
            || self.encryption.key_material_embedded
        {
            return Err(recovery_failure(
                "BACKUP_ENCRYPTION_UNSUPPORTED",
                "local backup does not provide encryption",
            ));
        }
        if self.integrity.signature_ref.is_some()
            || self.restore.required_ancestors.len() != 0
            || self.restore.secrets_required.len() != 0
            || self.security.trust_state != "integrity_checked"
            || !self.security.reapply_current_blocks
            || self.security.auto_execute_assets_on_restore
        {
            return Err(recovery_failure(
                "BACKUP_MANIFEST_INVALID",
                "restore prerequisites or security markers are invalid",
            ));
        }
        validate_digest_field("manifest_digest", &self.integrity.manifest_digest)?;
        Ok(())
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>, StoreError> {
        Ok(serde_json::to_vec(self)?)
    }

    pub fn manifest_digest(&self) -> Result<String, StoreError> {
        let mut unsigned = self.clone();
        unsigned.integrity.manifest_digest.clear();
        Ok(sha256_hex(&unsigned.canonical_bytes()?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRecord {
    pub backup_id: String,
    pub destination_alias: String,
    pub manifest_digest: String,
    pub database_digest: String,
    pub object_count: u64,
    pub object_bytes: u64,
    pub checkpoint_sequence: u64,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupInspection {
    pub backup_id: String,
    pub destination_alias: String,
    pub manifest: BackupManifest,
    pub manifest_digest_valid: bool,
    pub object_manifest_digest_valid: bool,
    pub database_digest_valid: bool,
    pub object_count: u64,
    pub object_bytes: u64,
    pub missing_objects: Vec<String>,
    pub corrupt_objects: Vec<String>,
    pub closure_matches: bool,
    pub valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreReport {
    pub run_id: String,
    pub backup_id: Option<String>,
    pub destination_alias: String,
    pub passed: bool,
    pub code: String,
    pub detail: String,
    pub database_integrity: bool,
    pub foreign_keys_valid: bool,
    pub schema_compatible: bool,
    pub object_count: u64,
    pub object_bytes: u64,
    pub cleanup_succeeded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckState {
    pub configured: bool,
    pub reachable: bool,
    pub completed: bool,
    pub verified: bool,
    pub tested: bool,
    pub detail: Option<String>,
}

pub type DoctorState = CheckState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorReport {
    pub schema_version: u32,
    pub database: CheckState,
    pub cas: CheckState,
    pub backup: CheckState,
    pub recovery: CheckState,
    pub diagnostics: CheckState,
    pub object_count: u64,
    pub backup_count: u64,
    pub restore_count: u64,
    pub last_backup_id: Option<String>,
    pub last_restore_code: Option<String>,
}

impl Store {
    pub fn create_full_backup(
        &mut self,
        destination: impl AsRef<Path>,
        limits: BackupLimits,
    ) -> Result<BackupRecord, StoreError> {
        let limits = limits.validate()?;
        let destination = destination.as_ref();
        if destination.exists() {
            return Err(recovery_failure(
                "BACKUP_DESTINATION_EXISTS",
                "destination already exists",
            ));
        }
        let parent = destination.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let alias = destination_alias(destination);
        let suffix = random_hex(8)?;
        let temp = parent.join(format!(".{}.tmp-{suffix}", alias));
        fs::create_dir(&temp)?;
        let result = self.create_full_backup_in(&temp, destination, &alias, limits);
        if result.is_err() {
            let _ = fs::remove_dir_all(&temp);
        }
        result
    }

    fn create_full_backup_in(
        &mut self,
        temp: &Path,
        destination: &Path,
        alias: &str,
        limits: BackupLimits,
    ) -> Result<BackupRecord, StoreError> {
        let backup_id = self.allocate_backup_id()?;
        let database_path = temp.join(DATABASE_FILE);
        self.connection
            .backup(DatabaseName::Main, &database_path, None)?;
        let snapshot = Connection::open(&database_path)?;
        snapshot.execute_batch("PRAGMA foreign_keys = ON;")?;
        snapshot.execute_batch(
            "DELETE FROM sessions;
             UPDATE auth_state SET setup_digest = NULL, setup_expires_at = NULL,
                 failed_attempts = 0, locked_until = NULL;",
        )?;
        snapshot.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        drop(snapshot);

        let snapshot = Connection::open(&database_path)?;
        let database_size = fs::metadata(&database_path)?.len();
        if database_size > limits.max_database_bytes {
            return Err(StoreError::RecoveryLimitExceeded {
                resource: "database_bytes",
            });
        }
        let schema_version = database_schema_version(&snapshot)?;
        if schema_version != SCHEMA_VERSION {
            return Err(recovery_failure(
                "BACKUP_SCHEMA_UNSUPPORTED",
                "captured database schema is not current",
            ));
        }
        let checkpoint_sequence = audit_high_water(&snapshot)?;
        let objects = referenced_objects(&snapshot)?;
        validate_object_limits(&objects, limits)?;
        let object_dir = temp.join(OBJECTS_DIRECTORY);
        fs::create_dir_all(&object_dir)?;
        let mut object_bytes = 0_u64;
        for (digest, size) in &objects {
            let source = self.object_path(digest);
            let target = object_dir.join(digest);
            copy_verified_object(&source, &target, digest, *size)?;
            object_bytes = object_bytes
                .checked_add(*size)
                .ok_or(StoreError::RecoveryLimitExceeded { resource: "bytes" })?;
        }
        sync_directory(&object_dir)?;
        let database_digest = sha256_file(&database_path)?;
        let object_manifest_digest = object_manifest_digest(&objects);
        let manifest = BackupManifest {
            schema_version: BACKUP_MANIFEST_VERSION.to_owned(),
            backup_id: backup_id.clone(),
            created_at: utc_timestamp(),
            kind: BACKUP_KIND.to_owned(),
            parent_backup_id: None,
            product_version: PRODUCT_VERSION.to_owned(),
            database_schema_version: SCHEMA_VERSION,
            checkpoint: BackupCheckpoint {
                database_digest: database_digest.clone(),
                catalogue_high_water: checkpoint_sequence,
                object_manifest_digest,
                journal_position: checkpoint_sequence.to_string(),
                consistency: "transactional_snapshot".to_owned(),
            },
            objects: objects
                .iter()
                .map(|(digest, size)| BackupObject {
                    digest: digest.clone(),
                    size_bytes: *size,
                    present_in: "this_backup".to_owned(),
                })
                .collect(),
            included: vec![
                "catalogue".to_owned(),
                "objects".to_owned(),
                "history".to_owned(),
                "annotations".to_owned(),
                "permissions".to_owned(),
                "config".to_owned(),
                "audit".to_owned(),
            ],
            exclusions: vec![
                "sessions_and_tokens".to_owned(),
                "setup_code".to_owned(),
                "diagnostic_logs".to_owned(),
                "external_destinations".to_owned(),
            ],
            encryption: BackupEncryption {
                enabled: false,
                provider: None,
                key_reference: None,
                key_material_embedded: false,
            },
            integrity: BackupIntegrity {
                manifest_digest: String::new(),
                signature_ref: None,
            },
            restore: BackupRestorePrerequisites {
                minimum_reader_version: PRODUCT_VERSION.to_owned(),
                required_ancestors: Vec::new(),
                secrets_required: Vec::new(),
                validation_report_ref: None,
                last_tested_at: None,
            },
            security: BackupSecurity {
                trust_state: "integrity_checked".to_owned(),
                reapply_current_blocks: true,
                auto_execute_assets_on_restore: false,
            },
        };
        let mut manifest = manifest;
        let manifest_digest = manifest.manifest_digest()?;
        manifest.integrity.manifest_digest = manifest_digest.clone();
        manifest.validate()?;
        let manifest_bytes = manifest.canonical_bytes()?;
        if manifest_bytes.len() > limits.max_manifest_bytes {
            return Err(StoreError::RecoveryLimitExceeded {
                resource: "manifest_bytes",
            });
        }
        let manifest_path = temp.join(MANIFEST_FILE);
        let mut manifest_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&manifest_path)?;
        manifest_file.write_all(&manifest_bytes)?;
        manifest_file.sync_all()?;
        sync_directory(temp)?;
        if destination.exists() {
            return Err(recovery_failure(
                "BACKUP_DESTINATION_EXISTS",
                "destination appeared during backup",
            ));
        }
        fs::rename(temp, destination)?;
        if let Some(parent) = destination.parent() {
            sync_directory(parent)?;
        }
        let object_count =
            u64::try_from(objects.len()).map_err(|_| StoreError::SizeOutOfRange(u64::MAX))?;
        let created_at = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO backup_snapshots(
                backup_id, destination_alias, manifest_digest, database_digest,
                object_count, object_bytes, checkpoint_sequence, status, created_at, verified_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'verified', ?8, ?8)",
            rusqlite::params![
                &backup_id,
                alias,
                &manifest_digest,
                &database_digest,
                i64::try_from(object_count)
                    .map_err(|_| StoreError::SizeOutOfRange(object_count))?,
                i64::try_from(object_bytes)
                    .map_err(|_| StoreError::SizeOutOfRange(object_bytes))?,
                i64::try_from(checkpoint_sequence)
                    .map_err(|_| StoreError::SizeOutOfRange(checkpoint_sequence))?,
                created_at,
            ],
        )?;
        transaction.commit()?;
        Ok(BackupRecord {
            backup_id,
            destination_alias: alias.to_owned(),
            manifest_digest,
            database_digest,
            object_count,
            object_bytes,
            checkpoint_sequence,
            verified: true,
        })
    }

    fn allocate_backup_id(&self) -> Result<String, StoreError> {
        for _ in 0..32 {
            let id = format!("full-{}", random_hex(16)?);
            let exists: bool = self.connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM backup_snapshots WHERE backup_id = ?1)",
                rusqlite::params![&id],
                |row| row.get(0),
            )?;
            if !exists {
                return Ok(id);
            }
        }
        Err(recovery_failure(
            "BACKUP_ID_COLLISION",
            "could not allocate a unique backup ID",
        ))
    }

    pub fn inspect_backup(
        &self,
        path: impl AsRef<Path>,
        limits: BackupLimits,
    ) -> Result<BackupInspection, StoreError> {
        let limits = limits.validate()?;
        let path = path.as_ref();
        ensure_directory(path, "BACKUP_NOT_A_DIRECTORY")?;
        let manifest_path = path.join(MANIFEST_FILE);
        let manifest_bytes = read_bounded_file(&manifest_path, limits.max_manifest_bytes)?;
        let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
            .map_err(|_| recovery_failure("BACKUP_MANIFEST_INVALID", "manifest JSON is invalid"))?;
        manifest.validate()?;
        let expected_manifest_digest = manifest.manifest_digest()?;
        let manifest_digest_valid = expected_manifest_digest == manifest.integrity.manifest_digest;
        let destination_alias = destination_alias(path);
        let database_path = path.join(DATABASE_FILE);
        let database_metadata = fs::symlink_metadata(&database_path).map_err(|_| {
            recovery_failure("BACKUP_DATABASE_MISSING", "backup database is missing")
        })?;
        if !database_metadata.file_type().is_file() {
            return Err(recovery_failure(
                "BACKUP_DATABASE_INVALID",
                "backup database is not a regular file",
            ));
        }
        if database_metadata.len() > limits.max_database_bytes {
            return Err(StoreError::RecoveryLimitExceeded {
                resource: "database_bytes",
            });
        }
        let database_digest_valid =
            sha256_file(&database_path)? == manifest.checkpoint.database_digest;
        let objects = manifest.objects.clone();
        let object_manifest_digest_valid = object_manifest_digest(&objects_to_pairs(&objects))
            == manifest.checkpoint.object_manifest_digest;
        validate_object_limits(
            &objects
                .iter()
                .map(|object| (object.digest.clone(), object.size_bytes))
                .collect::<Vec<_>>(),
            limits,
        )?;
        let mut missing_objects = Vec::new();
        let mut corrupt_objects = Vec::new();
        let mut object_bytes = 0_u64;
        for object in &objects {
            let object_path = path.join("objects").join("sha256").join(&object.digest);
            match fs::symlink_metadata(&object_path) {
                Ok(metadata) if metadata.file_type().is_file() => {
                    if metadata.len() != object.size_bytes
                        || sha256_file(&object_path)? != object.digest
                    {
                        corrupt_objects.push(object.digest.clone());
                    } else {
                        object_bytes = object_bytes.saturating_add(object.size_bytes);
                    }
                }
                Ok(_) | Err(_) => missing_objects.push(object.digest.clone()),
            }
        }
        let closure_matches = match Connection::open(&database_path) {
            Ok(database) => referenced_objects(&database)
                .map(|closure| closure == objects_to_pairs(&objects))
                .unwrap_or(false),
            Err(_) => false,
        };
        let valid = manifest_digest_valid
            && object_manifest_digest_valid
            && database_digest_valid
            && missing_objects.is_empty()
            && corrupt_objects.is_empty()
            && closure_matches;
        Ok(BackupInspection {
            backup_id: manifest.backup_id.clone(),
            destination_alias,
            manifest,
            manifest_digest_valid,
            object_manifest_digest_valid,
            database_digest_valid,
            object_count: u64::try_from(objects.len())
                .map_err(|_| StoreError::SizeOutOfRange(u64::MAX))?,
            object_bytes,
            missing_objects,
            corrupt_objects,
            closure_matches,
            valid,
        })
    }

    pub fn run_restore_drill(
        &mut self,
        backup_path: impl AsRef<Path>,
    ) -> Result<RestoreReport, StoreError> {
        let started_at = unix_timestamp()?;
        let run_id = random_hex(16)?;
        let backup_path = backup_path.as_ref();
        let alias = destination_alias(backup_path);
        let drill_path = std::env::temp_dir().join(format!("weave-restore-drill-{}", run_id));
        fs::create_dir(&drill_path)?;
        let inspection = match self.inspect_backup(backup_path, BackupLimits::default()) {
            Ok(inspection) => inspection,
            Err(error) => {
                let cleanup_succeeded = fs::remove_dir_all(&drill_path).is_ok();
                let report = RestoreReport {
                    run_id,
                    backup_id: None,
                    destination_alias: alias,
                    passed: false,
                    code: "BACKUP_MANIFEST_INVALID".to_owned(),
                    detail: safe_error_detail(&error),
                    database_integrity: false,
                    foreign_keys_valid: false,
                    schema_compatible: false,
                    object_count: 0,
                    object_bytes: 0,
                    cleanup_succeeded,
                };
                self.record_restore_run(&report, started_at)?;
                return Ok(report);
            }
        };
        let mut report = RestoreReport {
            run_id,
            backup_id: Some(inspection.backup_id.clone()),
            destination_alias: alias,
            passed: false,
            code: "BACKUP_RESTORE_FAILED".to_owned(),
            detail: "restore drill did not complete".to_owned(),
            database_integrity: false,
            foreign_keys_valid: false,
            schema_compatible: false,
            object_count: inspection.object_count,
            object_bytes: inspection.object_bytes,
            cleanup_succeeded: false,
        };
        if !inspection.valid {
            report.code = if !inspection.missing_objects.is_empty() {
                "BACKUP_OBJECT_MISSING"
            } else if !inspection.corrupt_objects.is_empty() {
                "BACKUP_OBJECT_CORRUPT"
            } else if !inspection.database_digest_valid {
                "BACKUP_DATABASE_CORRUPT"
            } else if !inspection.object_manifest_digest_valid {
                "BACKUP_OBJECT_MANIFEST_CORRUPT"
            } else if !inspection.closure_matches {
                "BACKUP_OBJECT_CLOSURE_MISMATCH"
            } else {
                "BACKUP_MANIFEST_INVALID"
            }
            .to_owned();
            report.detail = "backup verification failed before restore".to_owned();
            report.cleanup_succeeded = fs::remove_dir_all(&drill_path).is_ok();
            self.record_restore_run(&report, started_at)?;
            return Ok(report);
        }

        let isolated_result = restore_into_isolated(&backup_path, &drill_path, &inspection);
        match isolated_result {
            Ok((database_integrity, foreign_keys_valid, schema_compatible, passed)) => {
                report.database_integrity = database_integrity;
                report.foreign_keys_valid = foreign_keys_valid;
                report.schema_compatible = schema_compatible;
                report.passed = passed;
                if report.passed {
                    report.code = "BACKUP_RESTORE_VERIFIED".to_owned();
                    report.detail = "isolated database and object closure verified".to_owned();
                } else if !report.database_integrity {
                    report.code = "BACKUP_DATABASE_INTEGRITY_FAILED".to_owned();
                    report.detail = "isolated SQLite integrity check failed".to_owned();
                } else if !report.foreign_keys_valid {
                    report.code = "BACKUP_FOREIGN_KEYS_FAILED".to_owned();
                    report.detail = "isolated SQLite foreign-key check failed".to_owned();
                } else if !report.schema_compatible {
                    report.code = "BACKUP_SCHEMA_UNSUPPORTED".to_owned();
                    report.detail = "isolated database schema is newer than this reader".to_owned();
                } else {
                    report.code = "BACKUP_OBJECT_CLOSURE_MISMATCH".to_owned();
                    report.detail = "isolated object closure differs from manifest".to_owned();
                }
            }
            Err(error) => {
                report.code = recovery_error_code(&error).to_owned();
                report.detail = safe_error_detail(&error);
            }
        }
        report.cleanup_succeeded = fs::remove_dir_all(&drill_path).is_ok();
        self.record_restore_run(&report, started_at)?;
        Ok(report)
    }

    fn record_restore_run(
        &self,
        report: &RestoreReport,
        started_at: i64,
    ) -> Result<(), StoreError> {
        let completed_at = unix_timestamp()?;
        self.connection.execute(
            "INSERT INTO restore_runs(
                run_id, backup_id, status, code, object_count, object_bytes,
                cleanup_succeeded, started_at, completed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                &report.run_id,
                report.backup_id.as_deref(),
                if report.passed { "passed" } else { "failed" },
                &report.code,
                i64::try_from(report.object_count)
                    .map_err(|_| StoreError::SizeOutOfRange(report.object_count))?,
                i64::try_from(report.object_bytes)
                    .map_err(|_| StoreError::SizeOutOfRange(report.object_bytes))?,
                i64::from(report.cleanup_succeeded),
                started_at,
                completed_at,
            ],
        )?;
        Ok(())
    }

    pub fn doctor(&self) -> Result<DoctorReport, StoreError> {
        let root_configured = fs::metadata(&self.root)
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false);
        let objects_path = self.root.join("objects").join("sha256");
        let objects_reachable = fs::metadata(&objects_path)
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false);
        let schema_version = database_schema_version(&self.connection).unwrap_or(0);
        let database_reachable = self
            .connection
            .query_row("SELECT 1", [], |row| row.get::<_, i64>(0))
            .is_ok();
        let database_integrity = self
            .connection
            .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .map(|value| value == "ok")
            .unwrap_or(false);
        let object_count = count_u64(&self.connection, "objects")?;
        let mut object_verified = true;
        if object_count <= 1024 {
            let mut statement = self
                .connection
                .prepare("SELECT object_digest, object_size FROM objects ORDER BY object_digest")?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?;
            for row in rows {
                let (digest, size) = row?;
                let size = u64::try_from(size)
                    .map_err(|_| StoreError::CorruptStore("negative object size".to_owned()))?;
                let path = self.object_path(&digest);
                let metadata = fs::symlink_metadata(&path);
                if metadata
                    .as_ref()
                    .map(|metadata| !metadata.file_type().is_file() || metadata.len() != size)
                    .unwrap_or(true)
                    || sha256_file(&path)
                        .map(|actual| actual != digest)
                        .unwrap_or(true)
                {
                    object_verified = false;
                    break;
                }
            }
        } else {
            object_verified = false;
        }
        let backup_count = count_u64(&self.connection, "backup_snapshots")?;
        let restore_count = count_u64(&self.connection, "restore_runs")?;
        let latest_backup: Option<(String, String)> = self
            .connection
            .query_row(
                "SELECT backup_id, status FROM backup_snapshots ORDER BY created_at DESC, backup_id DESC LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let latest_restore: Option<(String, String)> = self
            .connection
            .query_row(
                "SELECT code, status FROM restore_runs ORDER BY started_at DESC, run_id DESC LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let backup_completed = latest_backup
            .as_ref()
            .is_some_and(|(_, status)| status == "completed" || status == "verified");
        let backup_verified = latest_backup
            .as_ref()
            .is_some_and(|(_, status)| status == "verified");
        let restore_tested = latest_restore
            .as_ref()
            .is_some_and(|(_, status)| status == "passed");
        Ok(DoctorReport {
            schema_version,
            database: CheckState {
                configured: root_configured,
                reachable: database_reachable,
                completed: schema_version == SCHEMA_VERSION,
                verified: database_integrity,
                tested: false,
                detail: if database_reachable {
                    None
                } else {
                    Some("database is not reachable".to_owned())
                },
            },
            cas: CheckState {
                configured: root_configured,
                reachable: objects_reachable,
                completed: database_reachable,
                verified: object_verified,
                tested: object_count <= 1024,
                detail: if object_verified {
                    None
                } else {
                    Some("one or more content objects failed bounded verification".to_owned())
                },
            },
            backup: CheckState {
                configured: backup_count > 0,
                reachable: backup_count > 0,
                completed: backup_completed,
                verified: backup_verified,
                tested: restore_tested,
                detail: if backup_count == 0 {
                    Some("no completed local backup recorded".to_owned())
                } else {
                    None
                },
            },
            recovery: CheckState {
                configured: backup_count > 0,
                reachable: backup_count > 0,
                completed: backup_completed,
                verified: backup_verified,
                tested: restore_tested,
                detail: if restore_tested {
                    None
                } else {
                    Some("no passing isolated restore drill recorded".to_owned())
                },
            },
            diagnostics: CheckState {
                configured: false,
                reachable: false,
                completed: false,
                verified: false,
                tested: false,
                detail: Some("diagnostic writer is configured by its caller".to_owned()),
            },
            object_count,
            backup_count,
            restore_count,
            last_backup_id: latest_backup.map(|(id, _)| id),
            last_restore_code: latest_restore.map(|(code, _)| code),
        })
    }
}

fn restore_into_isolated(
    backup_path: &Path,
    drill_path: &Path,
    inspection: &BackupInspection,
) -> Result<(bool, bool, bool, bool), StoreError> {
    let isolated_database = drill_path.join(DATABASE_FILE);
    fs::copy(backup_path.join(DATABASE_FILE), &isolated_database)?;
    let isolated_objects = drill_path.join(OBJECTS_DIRECTORY);
    fs::create_dir_all(&isolated_objects)?;
    for object in &inspection.manifest.objects {
        let source = backup_path
            .join("objects")
            .join("sha256")
            .join(&object.digest);
        let target = isolated_objects.join(&object.digest);
        copy_verified_object(&source, &target, &object.digest, object.size_bytes)?;
    }
    let database = Connection::open(&isolated_database)?;
    database.execute_batch("PRAGMA foreign_keys = ON;")?;
    let database_integrity =
        database.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))? == "ok";
    let foreign_keys_valid = database
        .prepare("PRAGMA foreign_key_check")?
        .query([])?
        .next()?
        .is_none();
    let schema_compatible = database_schema_version(&database)? <= SCHEMA_VERSION;
    let closure_matches =
        referenced_objects(&database)? == objects_to_pairs(&inspection.manifest.objects);
    let database_digest_matches =
        sha256_file(&isolated_database)? == inspection.manifest.checkpoint.database_digest;
    Ok((
        database_integrity,
        foreign_keys_valid,
        schema_compatible && database_digest_matches,
        database_integrity
            && foreign_keys_valid
            && schema_compatible
            && closure_matches
            && database_digest_matches,
    ))
}

fn recovery_error_code(error: &StoreError) -> &'static str {
    match error {
        StoreError::RecoveryFailure { code, .. } => code,
        StoreError::RecoveryLimitExceeded { .. } => "BACKUP_LIMIT_EXCEEDED",
        _ => "BACKUP_RESTORE_IO_FAILED",
    }
}

fn validate_object_limits(
    objects: &[(String, u64)],
    limits: BackupLimits,
) -> Result<(), StoreError> {
    if objects.len() > limits.max_objects {
        return Err(StoreError::RecoveryLimitExceeded {
            resource: "objects",
        });
    }
    let mut total = 0_u64;
    for (_, size) in objects {
        total = total
            .checked_add(*size)
            .ok_or(StoreError::RecoveryLimitExceeded { resource: "bytes" })?;
        if total > limits.max_bytes {
            return Err(StoreError::RecoveryLimitExceeded { resource: "bytes" });
        }
    }
    Ok(())
}

fn referenced_objects(connection: &Connection) -> Result<Vec<(String, u64)>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT ar.object_digest, ar.object_size
         FROM asset_revisions ar
         GROUP BY ar.object_digest, ar.object_size
         ORDER BY ar.object_digest",
    )?;
    let rows = statement.query_map([], |row| {
        let size = row.get::<_, i64>(1)?;
        Ok((row.get::<_, String>(0)?, size))
    })?;
    let mut objects = Vec::new();
    for row in rows {
        let (digest, size) = row?;
        objects.push((
            digest,
            u64::try_from(size).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(1, size))?,
        ));
    }
    Ok(objects)
}

fn objects_to_pairs(objects: &[BackupObject]) -> Vec<(String, u64)> {
    objects
        .iter()
        .map(|object| (object.digest.clone(), object.size_bytes))
        .collect()
}

fn object_manifest_digest(objects: &[(String, u64)]) -> String {
    let mut canonical = String::new();
    for (digest, size) in objects {
        canonical.push_str(digest);
        canonical.push(':');
        canonical.push_str(&size.to_string());
        canonical.push('\n');
    }
    sha256_hex(canonical.as_bytes())
}

fn copy_verified_object(
    source: &Path,
    destination: &Path,
    expected_digest: &str,
    expected_size: u64,
) -> Result<(), StoreError> {
    let source_metadata = fs::symlink_metadata(source)
        .map_err(|_| recovery_failure("BACKUP_OBJECT_MISSING", "referenced object is missing"))?;
    if !source_metadata.file_type().is_file() {
        return Err(recovery_failure(
            "BACKUP_OBJECT_INVALID",
            "referenced object is not a regular file",
        ));
    }
    if source_metadata.len() != expected_size || sha256_file(source)? != expected_digest {
        return Err(recovery_failure(
            "BACKUP_OBJECT_CORRUPT",
            "referenced object failed digest or size verification",
        ));
    }
    if destination.exists() {
        return Err(recovery_failure(
            "BACKUP_OBJECT_CONFLICT",
            "backup object destination already exists",
        ));
    }
    let mut input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        output.write_all(&buffer[..read])?;
    }
    output.sync_all()?;
    let metadata = fs::metadata(destination)?;
    if metadata.len() != expected_size || sha256_file(destination)? != expected_digest {
        let _ = fs::remove_file(destination);
        return Err(recovery_failure(
            "BACKUP_OBJECT_CORRUPT",
            "copied object failed digest or size verification",
        ));
    }
    Ok(())
}

fn ensure_directory(path: &Path, code: &'static str) -> Result<(), StoreError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| recovery_failure(code, "backup directory is unavailable"))?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(recovery_failure(
            code,
            "backup path is not a regular directory",
        ));
    }
    Ok(())
}

fn read_bounded_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>, StoreError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| recovery_failure("BACKUP_MANIFEST_MISSING", "manifest is missing"))?;
    if !metadata.file_type().is_file() {
        return Err(recovery_failure(
            "BACKUP_MANIFEST_INVALID",
            "manifest is not a regular file",
        ));
    }
    let size = usize::try_from(metadata.len()).map_err(|_| StoreError::RecoveryLimitExceeded {
        resource: "manifest_bytes",
    })?;
    if size > max_bytes {
        return Err(StoreError::RecoveryLimitExceeded {
            resource: "manifest_bytes",
        });
    }
    let mut bytes = Vec::with_capacity(size);
    File::open(path)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn database_schema_version(connection: &Connection) -> Result<u32, StoreError> {
    let version: Option<i64> =
        connection.query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
            row.get(0)
        })?;
    let version = version
        .ok_or_else(|| recovery_failure("BACKUP_SCHEMA_INVALID", "schema version is missing"))?;
    u32::try_from(version)
        .map_err(|_| recovery_failure("BACKUP_SCHEMA_INVALID", "schema version is invalid"))
}

fn audit_high_water(connection: &Connection) -> Result<u64, StoreError> {
    let value: i64 = connection.query_row(
        "SELECT COALESCE(MAX(sequence), 0) FROM audit_events",
        [],
        |row| row.get(0),
    )?;
    u64::try_from(value)
        .map_err(|_| recovery_failure("BACKUP_CHECKPOINT_INVALID", "audit sequence is negative"))
}

fn count_u64(connection: &Connection, table: &str) -> Result<u64, StoreError> {
    let sql = format!("SELECT COUNT(*) FROM {table}");
    let count: i64 = connection.query_row(&sql, [], |row| row.get(0))?;
    u64::try_from(count)
        .map_err(|_| StoreError::CorruptStore(format!("negative row count in {table}")))
}

fn validate_digest_field(field: &'static str, value: &str) -> Result<(), StoreError> {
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

fn destination_alias(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name != "." && *name != "..")
        .unwrap_or("local")
        .chars()
        .take(128)
        .collect()
}

fn recovery_failure(code: &'static str, detail: &str) -> StoreError {
    StoreError::RecoveryFailure {
        code,
        detail: detail.to_owned(),
    }
}

fn safe_error_detail(error: &StoreError) -> String {
    match error {
        StoreError::RecoveryFailure { detail, .. } => detail.clone(),
        StoreError::RecoveryLimitExceeded { resource } => format!("limit exceeded: {resource}"),
        StoreError::UnsupportedSchemaVersion { .. } => "unsupported schema version".to_owned(),
        StoreError::InvalidDigest { .. } => "invalid digest".to_owned(),
        _ => "backup inspection failed".to_owned(),
    }
}

pub(crate) fn utc_timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    timestamp_from_seconds(seconds)
}

fn timestamp_from_seconds(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = month_part + if month_part < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RevisionManifest, MANIFEST_SCHEMA_VERSION};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(0);

    fn root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "weave-recovery-{label}-{}-{}",
            std::process::id(),
            NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).expect("root");
        root
    }

    fn manifest(bytes: &[u8]) -> RevisionManifest {
        RevisionManifest::new(
            MANIFEST_SCHEMA_VERSION,
            "backup-asset",
            sha256_hex(bytes),
            bytes.len() as u64,
            "test",
            "fixture",
            None,
            None,
            1,
            None,
            None,
            Vec::new(),
        )
        .expect("manifest")
    }

    #[test]
    fn backup_round_trip_and_restore_drill_are_isolated() {
        let root = root("round-trip");
        let backup = root.join("backup");
        let mut store = Store::open(&root).expect("store");
        let bytes = b"backup bytes";
        store
            .put_revision(&manifest(bytes), bytes)
            .expect("publish");
        let before = store.revision_count().expect("count");
        let record = store
            .create_full_backup(&backup, BackupLimits::default())
            .expect("backup");
        let inspection = store
            .inspect_backup(&backup, BackupLimits::default())
            .expect("inspect");
        assert!(inspection.valid);
        assert_eq!(record.object_count, 1);
        let report = store.run_restore_drill(&backup).expect("drill");
        assert!(report.passed, "{report:?}");
        assert!(report.cleanup_succeeded);
        assert_eq!(store.revision_count().expect("live count"), before);
        let sessions: i64 = store
            .connection
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
            .expect("sessions");
        assert_eq!(sessions, 0);
        let doctor = store.doctor().expect("doctor");
        assert!(doctor.recovery.tested);
        fs::remove_dir_all(root).expect("remove");
    }

    #[test]
    fn missing_object_is_failed_actionable_drill() {
        let root = root("missing-object");
        let backup = root.join("backup");
        let mut store = Store::open(&root).expect("store");
        let bytes = b"missing object";
        store
            .put_revision(&manifest(bytes), bytes)
            .expect("publish");
        store
            .create_full_backup(&backup, BackupLimits::default())
            .expect("backup");
        fs::remove_file(
            backup
                .join("objects")
                .join("sha256")
                .join(sha256_hex(bytes)),
        )
        .expect("remove object");
        let report = store.run_restore_drill(&backup).expect("drill");
        assert!(!report.passed);
        assert_eq!(report.code, "BACKUP_OBJECT_MISSING");
        fs::remove_dir_all(root).expect("remove");
    }

    #[test]
    fn corrupt_object_is_rejected_before_restore() {
        let root = root("corrupt-object");
        let backup = root.join("backup");
        let mut store = Store::open(&root).expect("store");
        let bytes = b"corrupt object";
        store
            .put_revision(&manifest(bytes), bytes)
            .expect("publish");
        store
            .create_full_backup(&backup, BackupLimits::default())
            .expect("backup");
        fs::write(
            backup
                .join("objects")
                .join("sha256")
                .join(sha256_hex(bytes)),
            b"corrupt",
        )
        .expect("corrupt");
        let report = store.run_restore_drill(&backup).expect("drill");
        assert!(!report.passed);
        assert_eq!(report.code, "BACKUP_OBJECT_CORRUPT");
        fs::remove_dir_all(root).expect("remove");
    }
}
