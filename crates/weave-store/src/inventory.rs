use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;

use crate::{random_hex, sha256_hex, unix_timestamp, Store, StoreError};

const SOURCE_ID_BYTES: usize = 16;
const SNAPSHOT_ID_BYTES: usize = 16;
const DEFAULT_MAX_FILES: u64 = 10_000;
const DEFAULT_MAX_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_MAX_DEPTH: u32 = 64;
const MAX_FORMAT_HINT: usize = 32;
const INVENTORY_PROFILE: &str = "default";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovedRoot {
    pub(crate) source_id: String,
    pub(crate) label: String,
}

impl ApprovedRoot {
    pub fn source_id(&self) -> &str {
        &self.source_id
    }

    pub fn label(&self) -> &str {
        &self.label
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryRequest {
    pub source_id: String,
    pub max_files: u64,
    pub max_bytes: u64,
    pub max_depth: u32,
    pub follow_symlinks: bool,
    pub resume_snapshot: Option<String>,
    pub resume_checkpoint: Option<String>,
}

impl InventoryRequest {
    pub fn new(source_id: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            max_files: DEFAULT_MAX_FILES,
            max_bytes: DEFAULT_MAX_BYTES,
            max_depth: DEFAULT_MAX_DEPTH,
            follow_symlinks: false,
            resume_snapshot: None,
            resume_checkpoint: None,
        }
    }

    pub fn with_limits(mut self, max_files: u64, max_bytes: u64, max_depth: u32) -> Self {
        self.max_files = max_files;
        self.max_bytes = max_bytes;
        self.max_depth = max_depth;
        self
    }

    pub fn with_resume(
        mut self,
        snapshot_id: impl Into<String>,
        checkpoint: Option<impl Into<String>>,
    ) -> Self {
        self.resume_snapshot = Some(snapshot_id.into());
        self.resume_checkpoint = checkpoint.map(Into::into);
        self
    }

    pub fn source_id(&self) -> &str {
        &self.source_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotStatus {
    InProgress,
    Complete,
    Partial,
    Failed,
}

impl SnapshotStatus {
    pub(crate) fn storage_name(self) -> &'static str {
        match self {
            Self::InProgress => "in_progress",
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Failed => "failed",
        }
    }

    pub(crate) fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "in_progress" => Ok(Self::InProgress),
            "complete" => Ok(Self::Complete),
            "partial" => Ok(Self::Partial),
            "failed" => Ok(Self::Failed),
            other => Err(StoreError::CorruptStore(format!(
                "unknown inventory snapshot status {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InventoryMemberKind {
    File,
    Directory,
    Symlink,
    Other,
}

impl InventoryMemberKind {
    pub(crate) fn storage_name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Directory => "directory",
            Self::Symlink => "symlink",
            Self::Other => "other",
        }
    }

    pub(crate) fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "file" => Ok(Self::File),
            "directory" => Ok(Self::Directory),
            "symlink" => Ok(Self::Symlink),
            "other" => Ok(Self::Other),
            other => Err(StoreError::CorruptStore(format!(
                "unknown inventory member kind {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InventoryOutcome {
    Examined,
    Excluded,
    Inaccessible,
    Unsupported,
    Failed,
    Omitted,
    Stale,
}

impl InventoryOutcome {
    pub(crate) fn storage_name(self) -> &'static str {
        match self {
            Self::Examined => "examined",
            Self::Excluded => "excluded",
            Self::Inaccessible => "inaccessible",
            Self::Unsupported => "unsupported",
            Self::Failed => "failed",
            Self::Omitted => "omitted",
            Self::Stale => "stale",
        }
    }
    pub(crate) fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "examined" => Ok(Self::Examined),
            "excluded" => Ok(Self::Excluded),
            "inaccessible" => Ok(Self::Inaccessible),
            "unsupported" => Ok(Self::Unsupported),
            "failed" => Ok(Self::Failed),
            "omitted" => Ok(Self::Omitted),
            "stale" => Ok(Self::Stale),
            other => Err(StoreError::CorruptStore(format!(
                "unknown inventory member outcome {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryMember {
    pub source_id: String,
    pub relative_path: String,
    pub kind: InventoryMemberKind,
    pub outcome: InventoryOutcome,
    pub reason: Option<String>,
    pub byte_size: Option<u64>,
    pub raw_sha256: Option<String>,
    pub format_hint: Option<String>,
}

impl InventoryMember {
    pub fn relative_path(&self) -> &str {
        &self.relative_path
    }

    pub fn digest(&self) -> Option<&str> {
        self.raw_sha256.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageRecord {
    pub category: String,
    pub entries: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryCheckpoint {
    pub snapshot_id: String,
    pub cursor: Option<String>,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventorySnapshot {
    pub snapshot_id: String,
    pub source_id: String,
    pub request_digest: String,
    pub status: SnapshotStatus,
    pub members: Vec<InventoryMember>,
    pub coverage: Vec<CoverageRecord>,
    pub checkpoint: InventoryCheckpoint,
}

impl InventorySnapshot {
    pub fn is_complete(&self) -> bool {
        self.status == SnapshotStatus::Complete
    }

    pub fn id(&self) -> &str {
        &self.snapshot_id
    }
}

#[derive(Debug)]
struct PendingEntry {
    path: PathBuf,
    relative_path: String,
    depth: u32,
}

#[derive(Debug)]
struct MemberObservation {
    kind: InventoryMemberKind,
    outcome: InventoryOutcome,
    reason: Option<String>,
    byte_size: Option<u64>,
    raw_sha256: Option<String>,
    format_hint: Option<String>,
    descend: bool,
    limit_reached: bool,
}

impl Store {
    pub fn register_approved_root(
        &mut self,
        path: impl AsRef<Path>,
        label: impl Into<String>,
    ) -> Result<ApprovedRoot, StoreError> {
        let label = label.into();
        if label.trim().is_empty() {
            return Err(StoreError::InvalidInventoryRequest {
                field: "label",
                reason: "label must not be empty",
            });
        }

        let canonical_path = fs::canonicalize(path.as_ref())?;
        let metadata = fs::metadata(&canonical_path)?;
        if !metadata.is_dir() {
            return Err(StoreError::InvalidApprovedRoot {
                reason: "approved root is not a directory",
            });
        }
        fs::read_dir(&canonical_path)?.next().transpose()?;
        let canonical_path = canonical_path.to_string_lossy().into_owned();
        let transaction = self.connection.transaction()?;
        if let Some(root) = transaction
            .query_row(
                "SELECT source_id, label FROM source_roots WHERE canonical_path = ?1",
                params![&canonical_path],
                |row| {
                    Ok(ApprovedRoot {
                        source_id: row.get(0)?,
                        label: row.get(1)?,
                    })
                },
            )
            .optional()?
        {
            transaction.commit()?;
            return Ok(root);
        }

        let source_id = random_hex(SOURCE_ID_BYTES)?;
        transaction.execute(
            "INSERT INTO source_roots(source_id, label, canonical_path, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![source_id, &label, &canonical_path, unix_timestamp()?],
        )?;
        transaction.commit()?;
        Ok(ApprovedRoot { source_id, label })
    }

    pub fn approved_root(&self, source_id: &str) -> Result<Option<ApprovedRoot>, StoreError> {
        if source_id.trim().is_empty() {
            return Err(StoreError::InvalidInventoryRequest {
                field: "source_id",
                reason: "source ID must not be empty",
            });
        }
        self.connection
            .query_row(
                "SELECT source_id, label FROM source_roots WHERE source_id = ?1",
                params![source_id],
                |row| {
                    Ok(ApprovedRoot {
                        source_id: row.get(0)?,
                        label: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(StoreError::from)
    }

    pub fn inventory(
        &mut self,
        request: InventoryRequest,
    ) -> Result<InventorySnapshot, StoreError> {
        validate_request(&request)?;
        let (canonical_path, _) = self.source_root(&request.source_id)?;
        let root = PathBuf::from(&canonical_path);
        let metadata =
            fs::metadata(&root).map_err(|error| StoreError::ApprovedRootUnavailable {
                reason: if error.kind() == std::io::ErrorKind::NotFound {
                    "approved root no longer exists"
                } else {
                    "approved root is not readable"
                },
            })?;
        if !metadata.is_dir() {
            return Err(StoreError::ApprovedRootUnavailable {
                reason: "approved root is not a directory",
            });
        }
        fs::read_dir(&root).map_err(|_| StoreError::ApprovedRootUnavailable {
            reason: "approved root is not readable",
        })?;

        let request_digest = inventory_request_digest(&request, &canonical_path);
        let snapshot_id = self.ensure_snapshot(&request, &request_digest)?;
        let checkpoint = self.checkpoint(&snapshot_id)?;
        if let Some(expected) = request.resume_checkpoint.as_deref() {
            if checkpoint.cursor.as_deref() != Some(expected) {
                return Err(StoreError::InventoryCheckpointConflict { snapshot_id });
            }
        }
        if checkpoint.complete {
            return self.load_snapshot(&snapshot_id);
        }

        let mut pending = sorted_children(&root, "", 0)?;
        pending.sort_by(|left, right| right.relative_path.cmp(&left.relative_path));
        let mut visited_directories = HashSet::new();
        visited_directories.insert(root.clone());
        let resume_cursor = checkpoint.cursor.clone();
        let mut cursor = checkpoint.cursor;
        let mut files_seen = 0_u64;
        let mut bytes_read = 0_u64;
        let mut complete = true;

        while let Some(entry) = pending.pop() {
            if resume_cursor
                .as_deref()
                .is_some_and(|previous| entry.relative_path.as_str() <= previous)
            {
                if let Ok(metadata) = fs::symlink_metadata(&entry.path) {
                    if metadata.is_dir() {
                        let directory =
                            fs::canonicalize(&entry.path).unwrap_or_else(|_| entry.path.clone());
                        if visited_directories.insert(directory) {
                            match sorted_children(&entry.path, &entry.relative_path, entry.depth) {
                                Ok(children) => {
                                    push_reverse(&mut pending, children);
                                    pending.sort_by(|left, right| {
                                        right.relative_path.cmp(&left.relative_path)
                                    });
                                }
                                Err(_) => complete = false,
                            }
                        }
                    }
                }
                continue;
            }

            let observation = observe_entry(
                &entry,
                &root,
                request.follow_symlinks,
                request.max_files,
                request.max_bytes,
                request.max_depth,
                files_seen,
                bytes_read,
            )?;
            let counts_as_file = matches!(
                observation.kind,
                InventoryMemberKind::File | InventoryMemberKind::Symlink
            ) && observation.raw_sha256.is_some();
            if counts_as_file && observation.outcome != InventoryOutcome::Omitted {
                files_seen = files_seen.saturating_add(1);
                if let Some(size) = observation.byte_size {
                    bytes_read = bytes_read.saturating_add(size);
                }
            }

            let retry_limit = observation.limit_reached
                && matches!(
                    observation.reason.as_deref(),
                    Some("max_files" | "max_bytes")
                );
            self.persist_member(
                &snapshot_id,
                &request.source_id,
                &entry.relative_path,
                &observation,
            )?;
            if !retry_limit {
                cursor = Some(entry.relative_path.clone());
            }
            self.persist_checkpoint(&snapshot_id, cursor.as_deref(), false)?;

            if observation.descend {
                let directory =
                    fs::canonicalize(&entry.path).unwrap_or_else(|_| entry.path.clone());
                if visited_directories.insert(directory) {
                    match sorted_children(&entry.path, &entry.relative_path, entry.depth) {
                        Ok(children) => {
                            pending.extend(children);
                            pending.sort_by(|left, right| {
                                right.relative_path.cmp(&left.relative_path)
                            });
                        }
                        Err(error) => {
                            complete = false;
                            self.update_member_outcome(
                                &snapshot_id,
                                &entry.relative_path,
                                InventoryOutcome::Inaccessible,
                                Some(if error.kind() == std::io::ErrorKind::PermissionDenied {
                                    "directory_permission_denied"
                                } else {
                                    "directory_read_failed"
                                }),
                            )?;
                        }
                    }
                }
            }
            if (observation.limit_reached
                || files_seen >= request.max_files
                || bytes_read >= request.max_bytes)
                && !pending.is_empty()
            {
                complete = false;
                break;
            }
        }

        if complete {
            let unresolved_directory: i64 = self.connection.query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM source_members
                    WHERE snapshot_id = ?1
                      AND (
                        (outcome = 'omitted' AND reason = 'max_depth')
                        OR reason LIKE 'directory_%'
                      )
                )",
                params![&snapshot_id],
                |row| row.get(0),
            )?;
            if unresolved_directory != 0 {
                complete = false;
            }
        }
        let status = if complete {
            SnapshotStatus::Complete
        } else {
            SnapshotStatus::Partial
        };
        self.persist_snapshot_status(&snapshot_id, status)?;
        self.persist_checkpoint(&snapshot_id, cursor.as_deref(), complete)?;
        self.refresh_coverage(&snapshot_id)?;
        self.load_snapshot(&snapshot_id)
    }

    fn source_root(&self, source_id: &str) -> Result<(String, String), StoreError> {
        self.connection
            .query_row(
                "SELECT canonical_path, label FROM source_roots WHERE source_id = ?1",
                params![source_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| StoreError::UnknownApprovedRoot(source_id.to_owned()))
    }

    fn ensure_snapshot(
        &mut self,
        request: &InventoryRequest,
        request_digest: &str,
    ) -> Result<String, StoreError> {
        if let Some(snapshot_id) = request.resume_snapshot.as_deref() {
            let row: Option<(String, String, String, String)> = self
                .connection
                .query_row(
                    "SELECT snapshot_id, source_id, request_digest, status
                     FROM source_snapshots WHERE snapshot_id = ?1",
                    params![snapshot_id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get::<_, String>(3)?,
                        ))
                    },
                )
                .optional()?;
            let Some((snapshot_id, source_id, stored_digest, _status)) = row else {
                return Err(StoreError::UnknownInventorySnapshot(snapshot_id.to_owned()));
            };
            if source_id != request.source_id || stored_digest != request_digest {
                return Err(StoreError::InventoryRequestConflict { snapshot_id });
            }
            return Ok(snapshot_id);
        }

        if let Some(snapshot_id) = self
            .connection
            .query_row(
                "SELECT snapshot_id FROM source_snapshots
                 WHERE source_id = ?1 AND request_digest = ?2",
                params![&request.source_id, request_digest],
                |row| row.get(0),
            )
            .optional()?
        {
            return Ok(snapshot_id);
        }

        let snapshot_id = random_hex(SNAPSHOT_ID_BYTES)?;
        let now = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO source_snapshots(
                snapshot_id, source_id, request_digest, max_files, max_bytes,
                max_depth, follow_symlinks, status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            params![
                &snapshot_id,
                &request.source_id,
                request_digest,
                i64::try_from(request.max_files)
                    .map_err(|_| StoreError::SizeOutOfRange(request.max_files))?,
                i64::try_from(request.max_bytes)
                    .map_err(|_| StoreError::SizeOutOfRange(request.max_bytes))?,
                i64::from(request.max_depth),
                i64::from(request.follow_symlinks),
                SnapshotStatus::InProgress.storage_name(),
                now,
            ],
        )?;
        transaction.execute(
            "INSERT INTO inventory_checkpoints(snapshot_id, cursor, complete, updated_at)
             VALUES (?1, NULL, 0, ?2)",
            params![&snapshot_id, now],
        )?;
        transaction.commit()?;
        Ok(snapshot_id)
    }

    fn checkpoint(&self, snapshot_id: &str) -> Result<InventoryCheckpoint, StoreError> {
        self.connection
            .query_row(
                "SELECT cursor, complete FROM inventory_checkpoints WHERE snapshot_id = ?1",
                params![snapshot_id],
                |row| {
                    Ok(InventoryCheckpoint {
                        snapshot_id: snapshot_id.to_owned(),
                        cursor: row.get(0)?,
                        complete: row.get::<_, i64>(1)? != 0,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| {
                StoreError::CorruptStore(format!(
                    "inventory snapshot {snapshot_id} has no checkpoint"
                ))
            })
    }

    fn persist_member(
        &mut self,
        snapshot_id: &str,
        source_id: &str,
        relative_path: &str,
        observation: &MemberObservation,
    ) -> Result<(), StoreError> {
        let byte_size = observation
            .byte_size
            .map(|size| i64::try_from(size).map_err(|_| StoreError::SizeOutOfRange(size)));
        let byte_size = match byte_size {
            Some(result) => Some(result?),
            None => None,
        };
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO source_members(
                snapshot_id, source_id, relative_path, kind, outcome, reason,
                byte_size, raw_sha256, format_hint
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(snapshot_id, relative_path) DO UPDATE SET
                source_id = excluded.source_id,
                kind = excluded.kind,
                outcome = excluded.outcome,
                reason = excluded.reason,
                byte_size = excluded.byte_size,
                raw_sha256 = excluded.raw_sha256,
                format_hint = excluded.format_hint",
            params![
                snapshot_id,
                source_id,
                relative_path,
                observation.kind.storage_name(),
                observation.outcome.storage_name(),
                observation.reason.as_deref(),
                byte_size,
                observation.raw_sha256.as_deref(),
                observation.format_hint.as_deref(),
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn update_member_outcome(
        &mut self,
        snapshot_id: &str,
        relative_path: &str,
        outcome: InventoryOutcome,
        reason: Option<&str>,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE source_members SET outcome = ?1, reason = ?2
             WHERE snapshot_id = ?3 AND relative_path = ?4",
            params![outcome.storage_name(), reason, snapshot_id, relative_path],
        )?;
        Ok(())
    }

    fn persist_checkpoint(
        &mut self,
        snapshot_id: &str,
        cursor: Option<&str>,
        complete: bool,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE inventory_checkpoints SET cursor = ?1, complete = ?2, updated_at = ?3
             WHERE snapshot_id = ?4",
            params![cursor, i64::from(complete), unix_timestamp()?, snapshot_id],
        )?;
        Ok(())
    }

    fn persist_snapshot_status(
        &mut self,
        snapshot_id: &str,
        status: SnapshotStatus,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE source_snapshots SET status = ?1, updated_at = ?2
             WHERE snapshot_id = ?3",
            params![status.storage_name(), unix_timestamp()?, snapshot_id],
        )?;
        Ok(())
    }

    fn refresh_coverage(&mut self, snapshot_id: &str) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "DELETE FROM coverage_records WHERE snapshot_id = ?1",
            params![snapshot_id],
        )?;
        let mut statement = transaction.prepare(
            "SELECT outcome, COUNT(*), COALESCE(SUM(COALESCE(byte_size, 0)), 0)
             FROM source_members WHERE snapshot_id = ?1 GROUP BY outcome ORDER BY outcome",
        )?;
        let rows = statement.query_map(params![snapshot_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (outcome, entries, bytes) = row?;
            transaction.execute(
                "INSERT INTO coverage_records(snapshot_id, category, entries, bytes)
                 VALUES (?1, ?2, ?3, ?4)",
                params![snapshot_id, outcome, entries, bytes],
            )?;
        }
        drop(statement);
        transaction.commit()?;
        Ok(())
    }

    fn load_snapshot(&self, snapshot_id: &str) -> Result<InventorySnapshot, StoreError> {
        let (source_id, request_digest, status): (String, String, String) =
            self.connection.query_row(
                "SELECT source_id, request_digest, status FROM source_snapshots
                 WHERE snapshot_id = ?1",
                params![snapshot_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
        let status = SnapshotStatus::from_storage(&status)?;
        let mut statement = self.connection.prepare(
            "SELECT relative_path, kind, outcome, reason, byte_size, raw_sha256, format_hint
             FROM source_members WHERE snapshot_id = ?1 ORDER BY relative_path ASC",
        )?;
        let members = statement
            .query_map(params![snapshot_id], |row| read_member_row(row, &source_id))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut statement = self.connection.prepare(
            "SELECT category, entries, bytes FROM coverage_records
             WHERE snapshot_id = ?1 ORDER BY category ASC",
        )?;
        let coverage = statement
            .query_map(params![snapshot_id], |row| {
                Ok(CoverageRecord {
                    category: row.get(0)?,
                    entries: to_u64(row.get(1)?)?,
                    bytes: to_u64(row.get(2)?)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(InventorySnapshot {
            snapshot_id: snapshot_id.to_owned(),
            source_id,
            request_digest,
            status,
            members,
            coverage,
            checkpoint: self.checkpoint(snapshot_id)?,
        })
    }
}

fn validate_request(request: &InventoryRequest) -> Result<(), StoreError> {
    if request.source_id.trim().is_empty() {
        return Err(StoreError::InvalidInventoryRequest {
            field: "source_id",
            reason: "source ID must not be empty",
        });
    }
    if request.max_files > i64::MAX as u64 {
        return Err(StoreError::SizeOutOfRange(request.max_files));
    }
    if request.max_bytes > i64::MAX as u64 {
        return Err(StoreError::SizeOutOfRange(request.max_bytes));
    }
    if let Some(snapshot_id) = request.resume_snapshot.as_deref() {
        if snapshot_id.trim().is_empty() {
            return Err(StoreError::InvalidInventoryRequest {
                field: "resume_snapshot",
                reason: "snapshot ID must not be empty",
            });
        }
    }
    if let Some(checkpoint) = request.resume_checkpoint.as_deref() {
        if checkpoint.trim().is_empty() {
            return Err(StoreError::InvalidInventoryRequest {
                field: "resume_checkpoint",
                reason: "checkpoint must not be empty",
            });
        }
    }
    Ok(())
}

fn inventory_request_digest(request: &InventoryRequest, canonical_path: &str) -> String {
    let canonical = format!(
        "{INVENTORY_PROFILE}\n{}\n{}\n{}\n{}\n{}\n{}",
        request.source_id,
        canonical_path,
        request.max_files,
        request.max_bytes,
        request.max_depth,
        request.follow_symlinks as u8,
    );
    sha256_hex(canonical.as_bytes())
}
fn normalized_name(name: &OsStr) -> String {
    #[cfg(unix)]
    {
        let bytes = name.as_bytes();
        if let Ok(value) = std::str::from_utf8(bytes) {
            return value.to_owned();
        }
        let mut encoded = String::from("hex:");
        for byte in bytes {
            encoded.push_str(&format!("{byte:02x}"));
        }
        encoded
    }
    #[cfg(not(unix))]
    {
        name.to_string_lossy().into_owned()
    }
}

fn sorted_children(
    directory: &Path,
    parent_relative: &str,
    parent_depth: u32,
) -> Result<Vec<PendingEntry>, std::io::Error> {
    let mut children = fs::read_dir(directory)?
        .map(|entry| {
            let entry = entry?;
            let name = normalized_name(&entry.file_name());
            let relative_path = if parent_relative.is_empty() {
                name
            } else {
                format!("{parent_relative}/{name}")
            };
            Ok(PendingEntry {
                path: entry.path(),
                relative_path,
                depth: parent_depth.saturating_add(1),
            })
        })
        .collect::<Result<Vec<_>, std::io::Error>>()?;
    children.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(children)
}

fn push_reverse(pending: &mut Vec<PendingEntry>, children: Vec<PendingEntry>) {
    for child in children.into_iter().rev() {
        pending.push(child);
    }
}

#[allow(clippy::too_many_arguments)]
fn observe_entry(
    entry: &PendingEntry,
    root: &Path,
    follow_symlinks: bool,
    max_files: u64,
    max_bytes: u64,
    max_depth: u32,
    files_seen: u64,
    bytes_read: u64,
) -> Result<MemberObservation, StoreError> {
    let metadata = match fs::symlink_metadata(&entry.path) {
        Ok(metadata) => metadata,
        Err(error) => {
            return Ok(MemberObservation {
                kind: InventoryMemberKind::Other,
                outcome: InventoryOutcome::Inaccessible,
                reason: Some(if error.kind() == std::io::ErrorKind::PermissionDenied {
                    "metadata_permission_denied".to_owned()
                } else {
                    "metadata_unavailable".to_owned()
                }),
                byte_size: None,
                raw_sha256: None,
                format_hint: None,
                descend: false,
                limit_reached: false,
            });
        }
    };
    let format_hint = format_hint(&entry.relative_path);

    if metadata.file_type().is_symlink() {
        if !follow_symlinks {
            return Ok(MemberObservation {
                kind: InventoryMemberKind::Symlink,
                outcome: InventoryOutcome::Excluded,
                reason: Some("symlink_not_followed".to_owned()),
                byte_size: Some(metadata.len()),
                raw_sha256: None,
                format_hint,
                descend: false,
                limit_reached: false,
            });
        }
        let target = match fs::canonicalize(&entry.path) {
            Ok(target) => target,
            Err(_) => {
                return Ok(MemberObservation {
                    kind: InventoryMemberKind::Symlink,
                    outcome: InventoryOutcome::Inaccessible,
                    reason: Some("symlink_target_unavailable".to_owned()),
                    byte_size: Some(metadata.len()),
                    raw_sha256: None,
                    format_hint,
                    descend: false,
                    limit_reached: false,
                });
            }
        };
        if !target.starts_with(root) {
            return Ok(MemberObservation {
                kind: InventoryMemberKind::Symlink,
                outcome: InventoryOutcome::Excluded,
                reason: Some("symlink_outside_root".to_owned()),
                byte_size: Some(metadata.len()),
                raw_sha256: None,
                format_hint,
                descend: false,
                limit_reached: false,
            });
        }
        let target_metadata = match fs::metadata(&entry.path) {
            Ok(metadata) => metadata,
            Err(_) => {
                return Ok(MemberObservation {
                    kind: InventoryMemberKind::Symlink,
                    outcome: InventoryOutcome::Inaccessible,
                    reason: Some("symlink_target_unavailable".to_owned()),
                    byte_size: Some(metadata.len()),
                    raw_sha256: None,
                    format_hint,
                    descend: false,
                    limit_reached: false,
                });
            }
        };
        if target_metadata.is_dir() {
            if entry.depth >= max_depth {
                return Ok(MemberObservation {
                    kind: InventoryMemberKind::Symlink,
                    outcome: InventoryOutcome::Omitted,
                    reason: Some("max_depth".to_owned()),
                    byte_size: Some(metadata.len()),
                    raw_sha256: None,
                    format_hint,
                    descend: false,
                    limit_reached: true,
                });
            }
            return Ok(MemberObservation {
                kind: InventoryMemberKind::Symlink,
                outcome: InventoryOutcome::Examined,
                reason: Some("symlink_followed".to_owned()),
                byte_size: Some(metadata.len()),
                raw_sha256: None,
                format_hint,
                descend: true,
                limit_reached: false,
            });
        }
        if target_metadata.is_file() {
            if is_default_excluded(&entry.relative_path, false) {
                return Ok(MemberObservation {
                    kind: InventoryMemberKind::Symlink,
                    outcome: InventoryOutcome::Excluded,
                    reason: Some("default_excluded".to_owned()),
                    byte_size: Some(target_metadata.len()),
                    raw_sha256: None,
                    format_hint,
                    descend: false,
                    limit_reached: false,
                });
            }
            return hash_file(
                &entry.path,
                root,
                InventoryMemberKind::Symlink,
                target_metadata.len(),
                format_hint,
                max_files,
                max_bytes,
                files_seen,
                bytes_read,
            );
        }
        return Ok(MemberObservation {
            kind: InventoryMemberKind::Symlink,
            outcome: InventoryOutcome::Unsupported,
            reason: Some("unsupported_entry".to_owned()),
            byte_size: Some(target_metadata.len()),
            raw_sha256: None,
            format_hint,
            descend: false,
            limit_reached: false,
        });
    }

    let byte_size = if metadata.is_file() {
        Some(metadata.len())
    } else {
        None
    };
    if is_default_excluded(&entry.relative_path, metadata.is_dir()) {
        return Ok(MemberObservation {
            kind: kind_for(&metadata),
            outcome: InventoryOutcome::Excluded,
            reason: Some("default_excluded".to_owned()),
            byte_size,
            raw_sha256: None,
            format_hint,
            descend: false,
            limit_reached: false,
        });
    }
    if entry.depth > max_depth {
        return Ok(MemberObservation {
            kind: kind_for(&metadata),
            outcome: InventoryOutcome::Omitted,
            reason: Some("max_depth".to_owned()),
            byte_size,
            raw_sha256: None,
            format_hint,
            descend: false,
            limit_reached: true,
        });
    }
    if metadata.is_dir() {
        if entry.depth >= max_depth {
            return Ok(MemberObservation {
                kind: InventoryMemberKind::Directory,
                outcome: InventoryOutcome::Omitted,
                reason: Some("max_depth".to_owned()),
                byte_size: None,
                raw_sha256: None,
                format_hint: None,
                descend: false,
                limit_reached: true,
            });
        }
        return Ok(MemberObservation {
            kind: InventoryMemberKind::Directory,
            outcome: InventoryOutcome::Examined,
            reason: None,
            byte_size: None,
            raw_sha256: None,
            format_hint: None,
            descend: true,
            limit_reached: false,
        });
    }
    if metadata.is_file() {
        return hash_file(
            &entry.path,
            root,
            InventoryMemberKind::File,
            metadata.len(),
            format_hint,
            max_files,
            max_bytes,
            files_seen,
            bytes_read,
        );
    }
    Ok(MemberObservation {
        kind: InventoryMemberKind::Other,
        outcome: InventoryOutcome::Unsupported,
        reason: Some("unsupported_entry".to_owned()),
        byte_size,
        raw_sha256: None,
        format_hint,
        descend: false,
        limit_reached: false,
    })
}

#[allow(clippy::too_many_arguments)]
fn hash_file(
    path: &Path,
    root: &Path,
    kind: InventoryMemberKind,
    size: u64,
    format_hint: Option<String>,
    max_files: u64,
    max_bytes: u64,
    files_seen: u64,
    bytes_read: u64,
) -> Result<MemberObservation, StoreError> {
    if files_seen >= max_files {
        return Ok(MemberObservation {
            kind,
            outcome: InventoryOutcome::Omitted,
            reason: Some("max_files".to_owned()),
            byte_size: Some(size),
            raw_sha256: None,
            format_hint,
            descend: false,
            limit_reached: true,
        });
    }
    let remaining = max_bytes.saturating_sub(bytes_read);
    if size > remaining {
        return Ok(MemberObservation {
            kind,
            outcome: InventoryOutcome::Omitted,
            reason: Some("max_bytes".to_owned()),
            byte_size: Some(size),
            raw_sha256: None,
            format_hint,
            descend: false,
            limit_reached: true,
        });
    }
    let canonical = match fs::canonicalize(path) {
        Ok(canonical) => canonical,
        Err(_) => {
            return Ok(MemberObservation {
                kind,
                outcome: InventoryOutcome::Inaccessible,
                reason: Some("file_path_unavailable".to_owned()),
                byte_size: Some(size),
                raw_sha256: None,
                format_hint,
                descend: false,
                limit_reached: false,
            });
        }
    };
    if !canonical.starts_with(root) {
        return Ok(MemberObservation {
            kind,
            outcome: InventoryOutcome::Excluded,
            reason: Some("outside_root".to_owned()),
            byte_size: Some(size),
            raw_sha256: None,
            format_hint,
            descend: false,
            limit_reached: false,
        });
    }
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) => {
            return Ok(MemberObservation {
                kind,
                outcome: if error.kind() == std::io::ErrorKind::PermissionDenied {
                    InventoryOutcome::Inaccessible
                } else {
                    InventoryOutcome::Failed
                },
                reason: Some("file_open_failed".to_owned()),
                byte_size: Some(size),
                raw_sha256: None,
                format_hint,
                descend: false,
                limit_reached: false,
            });
        }
    };
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut observed = 0_u64;
    loop {
        let available = remaining.saturating_sub(observed);
        if available == 0 || observed >= size {
            break;
        }
        let chunk = available.min(buffer.len() as u64) as usize;
        let read = match file.read(&mut buffer[..chunk]) {
            Ok(read) => read,
            Err(_) => {
                return Ok(MemberObservation {
                    kind,
                    outcome: InventoryOutcome::Failed,
                    reason: Some("file_read_failed".to_owned()),
                    byte_size: Some(size),
                    raw_sha256: None,
                    format_hint,
                    descend: false,
                    limit_reached: false,
                });
            }
        };
        if read == 0 {
            break;
        }
        observed = observed.saturating_add(read as u64);
        hasher.update(&buffer[..read]);
    }
    let outcome = if observed != size {
        InventoryOutcome::Stale
    } else if format_hint.as_deref() == Some("unknown") {
        InventoryOutcome::Unsupported
    } else {
        InventoryOutcome::Examined
    };
    let raw_sha256 = crate::digest_hex(hasher.finalize());
    Ok(MemberObservation {
        kind,
        outcome,
        reason: match outcome {
            InventoryOutcome::Stale => Some("file_changed_during_read".to_owned()),
            InventoryOutcome::Unsupported => Some("unrecognized_format".to_owned()),
            _ => None,
        },
        byte_size: Some(observed),
        raw_sha256: (outcome != InventoryOutcome::Stale).then_some(raw_sha256),
        format_hint,
        descend: false,
        limit_reached: false,
    })
}

fn kind_for(metadata: &fs::Metadata) -> InventoryMemberKind {
    if metadata.file_type().is_symlink() {
        InventoryMemberKind::Symlink
    } else if metadata.is_file() {
        InventoryMemberKind::File
    } else if metadata.is_dir() {
        InventoryMemberKind::Directory
    } else {
        InventoryMemberKind::Other
    }
}

fn is_default_excluded(relative_path: &str, _is_directory: bool) -> bool {
    let name = relative_path.rsplit('/').next().unwrap_or(relative_path);
    let lower = name.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        ".git" | "target" | "node_modules" | "build" | "dist"
    ) {
        return true;
    }
    lower == ".env"
        || lower.starts_with(".env.")
        || lower.ends_with(".pem")
        || lower.ends_with(".key")
}

fn format_hint(relative_path: &str) -> Option<String> {
    let name = relative_path.rsplit('/').next().unwrap_or(relative_path);
    let hint = match name.rsplit('.').next() {
        Some(extension) if extension != name => match extension.to_ascii_lowercase().as_str() {
            "rs" => "rust",
            "toml" => "toml",
            "json" => "json",
            "md" | "markdown" => "markdown",
            "txt" => "text",
            "yaml" | "yml" => "yaml",
            "js" => "javascript",
            "ts" | "tsx" => "typescript",
            "py" => "python",
            "go" => "go",
            "java" => "java",
            "kt" | "kts" => "kotlin",
            "swift" => "swift",
            "c" => "c",
            "h" => "c-header",
            "cc" | "cpp" | "cxx" => "cpp",
            "html" | "htm" => "html",
            "css" => "css",
            "sql" => "sql",
            "sh" | "bash" => "shell",
            "xml" => "xml",
            "csv" => "csv",
            "lock" => "lockfile",
            _ => "unknown",
        },
        _ if matches!(name, "LICENSE" | "README" | "Makefile") => "text",
        _ => "unknown",
    };
    Some(hint[..hint.len().min(MAX_FORMAT_HINT)].to_owned())
}

fn read_member_row(row: &Row<'_>, source_id: &str) -> rusqlite::Result<InventoryMember> {
    let kind = row.get::<_, String>(1)?;
    let outcome = row.get::<_, String>(2)?;
    Ok(InventoryMember {
        source_id: source_id.to_owned(),
        relative_path: row.get(0)?,
        kind: InventoryMemberKind::from_storage(&kind).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                1,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        outcome: InventoryOutcome::from_storage(&outcome).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                2,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        reason: row.get(3)?,
        byte_size: row.get::<_, Option<i64>>(4)?.map(to_u64).transpose()?,
        raw_sha256: row.get(5)?,
        format_hint: row.get(6)?,
    })
}

fn to_u64(value: i64) -> rusqlite::Result<u64> {
    u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_ID: AtomicU64 = AtomicU64::new(0);

    fn test_root(label: &str) -> PathBuf {
        let id = TEST_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "weave-store-inventory-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create test root");
        path
    }

    fn remove(path: &Path) {
        fs::remove_dir_all(path).expect("remove test root");
    }

    #[test]
    fn registration_rejects_empty_labels_and_non_directories() {
        let store_root = test_root("invalid-registration-store");
        let file_parent = test_root("invalid-registration-file");
        let file_root = file_parent.join("file");
        fs::write(&file_root, b"not a directory").expect("write file root");
        let mut store = Store::open(&store_root).expect("open store");
        assert!(matches!(
            store.register_approved_root(&file_root, "file"),
            Err(StoreError::InvalidApprovedRoot { .. })
        ));
        assert!(matches!(
            store.register_approved_root(&store_root, "  "),
            Err(StoreError::InvalidInventoryRequest { field: "label", .. })
        ));
        remove(&store_root);
        remove(&file_parent);
    }

    #[test]
    fn registration_and_inventory_are_deterministic_and_read_only() {
        let store_root = test_root("deterministic-store");
        let source_root = test_root("deterministic-source");
        fs::write(source_root.join("z.rs"), b"fn z() {}\n").expect("write source");
        fs::write(source_root.join("a.txt"), b"same\r\nbytes").expect("write source");
        fs::write(source_root.join(".env"), b"SECRET=not-read").expect("write excluded");
        fs::write(source_root.join("run.sh"), b"touch should-not-run").expect("write marker");
        fs::write(source_root.join("unknown.bin"), b"opaque").expect("write unsupported");
        fs::create_dir(source_root.join("target")).expect("create excluded directory");
        fs::write(source_root.join("target").join("ignored.rs"), b"ignored")
            .expect("write excluded child");
        fs::create_dir(source_root.join("nested")).expect("create nested directory");
        fs::write(source_root.join("nested").join("b.rs"), b"fn b() {}\n")
            .expect("write nested source");

        let mut store = Store::open(&store_root).expect("open store");
        let registered = store
            .register_approved_root(&source_root, "fixture")
            .expect("register source");
        assert_eq!(
            store
                .register_approved_root(&source_root, "different label")
                .expect("idempotent registration")
                .source_id(),
            registered.source_id()
        );
        let first = store
            .inventory(InventoryRequest::new(registered.source_id()).with_limits(100, 10_000, 8))
            .expect("inventory source");
        assert_eq!(first.status, SnapshotStatus::Complete);
        let paths = first
            .members
            .iter()
            .map(|member| member.relative_path.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            paths,
            vec![
                ".env",
                "a.txt",
                "nested",
                "nested/b.rs",
                "run.sh",
                "target",
                "unknown.bin",
                "z.rs"
            ]
        );
        let a_txt = first
            .members
            .iter()
            .find(|member| member.relative_path == "a.txt")
            .expect("a.txt member");
        assert_eq!(
            a_txt.raw_sha256.as_deref(),
            Some(sha256_hex(b"same\r\nbytes").as_str())
        );
        assert_eq!(a_txt.byte_size, Some(11));
        assert_eq!(
            first
                .members
                .iter()
                .find(|member| member.relative_path == ".env")
                .expect("excluded env member")
                .outcome,
            InventoryOutcome::Excluded
        );
        assert_eq!(
            first
                .members
                .iter()
                .find(|member| member.relative_path == "target")
                .expect("excluded target member")
                .outcome,
            InventoryOutcome::Excluded
        );
        assert_eq!(
            first
                .members
                .iter()
                .find(|member| member.relative_path == "unknown.bin")
                .expect("unsupported member")
                .outcome,
            InventoryOutcome::Unsupported
        );
        assert_eq!(store.revision_count().expect("revision count"), 0);
        let second = store
            .inventory(InventoryRequest::new(registered.source_id()).with_limits(100, 10_000, 8))
            .expect("repeat inventory");
        assert_eq!(second.snapshot_id, first.snapshot_id);
        assert_eq!(second.members, first.members);
        assert!(!source_root.join("should-not-run").exists());

        remove(&store_root);
        remove(&source_root);
    }

    #[test]
    fn limits_resume_without_duplicate_members() {
        let store_root = test_root("resume-store");
        let source_root = test_root("resume-source");
        fs::write(source_root.join("a.rs"), b"a").expect("write a");
        fs::write(source_root.join("b.rs"), b"b").expect("write b");
        fs::write(source_root.join("c.rs"), b"c").expect("write c");

        let mut store = Store::open(&store_root).expect("open store");
        let source = store
            .register_approved_root(&source_root, "resume")
            .expect("register source");
        let request = InventoryRequest::new(source.source_id()).with_limits(2, 100, 8);
        let partial = store.inventory(request.clone()).expect("partial inventory");
        assert_eq!(partial.status, SnapshotStatus::Partial);
        assert_eq!(partial.checkpoint.complete, false);
        let checkpoint = partial.checkpoint.cursor.clone().expect("partial cursor");
        let snapshot_id = partial.id().to_owned();
        drop(store);
        let mut store = Store::open(&store_root).expect("reopen store");
        let resumed = store
            .inventory(request.with_resume(&snapshot_id, Some(checkpoint)))
            .expect("resume inventory");
        assert_eq!(resumed.status, SnapshotStatus::Complete);
        assert_eq!(
            resumed
                .members
                .iter()
                .map(|member| member.relative_path.as_str())
                .collect::<Vec<_>>(),
            vec!["a.rs", "b.rs", "c.rs"]
        );
        assert!(resumed
            .members
            .iter()
            .all(|member| member.outcome == InventoryOutcome::Examined));
        let member_count: i64 = store
            .connection
            .query_row(
                "SELECT COUNT(*) FROM source_members WHERE snapshot_id = ?1",
                params![resumed.id()],
                |row| row.get(0),
            )
            .expect("member count");
        assert_eq!(member_count, 3);

        remove(&store_root);
        remove(&source_root);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_excluded_and_outside_targets_never_read() {
        use std::os::unix::fs::symlink;

        let store_root = test_root("symlink-store");
        let source_root = test_root("symlink-source");
        let outside_root = test_root("symlink-outside");
        fs::write(outside_root.join("secret.rs"), b"outside").expect("write outside");
        symlink(
            outside_root.join("secret.rs"),
            source_root.join("outside.rs"),
        )
        .expect("create outside symlink");
        symlink("missing.rs", source_root.join("dangling.rs")).expect("create dangling symlink");

        let mut store = Store::open(&store_root).expect("open store");
        let source = store
            .register_approved_root(&source_root, "symlink")
            .expect("register source");
        let not_followed = store
            .inventory(InventoryRequest::new(source.source_id()).with_limits(10, 100, 8))
            .expect("inventory without symlinks");
        let member = not_followed
            .members
            .iter()
            .find(|member| member.relative_path == "outside.rs")
            .expect("outside symlink member");
        assert_eq!(member.outcome, InventoryOutcome::Excluded);
        assert_eq!(member.reason.as_deref(), Some("symlink_not_followed"));

        let followed_request = InventoryRequest {
            follow_symlinks: true,
            ..InventoryRequest::new(source.source_id())
        };
        let followed = store
            .inventory(followed_request)
            .expect("inventory with symlinks");
        let member = followed
            .members
            .iter()
            .find(|member| member.relative_path == "outside.rs")
            .expect("outside symlink member");
        assert_eq!(member.outcome, InventoryOutcome::Excluded);
        assert_eq!(member.reason.as_deref(), Some("symlink_outside_root"));
        let dangling = followed
            .members
            .iter()
            .find(|member| member.relative_path == "dangling.rs")
            .expect("dangling symlink member");
        assert_eq!(dangling.outcome, InventoryOutcome::Inaccessible);
        assert_eq!(store.revision_count().expect("revision count"), 0);

        remove(&store_root);
        remove(&source_root);
        remove(&outside_root);
    }
}
