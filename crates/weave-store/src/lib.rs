//! SQLite metadata and filesystem CAS storage for immutable WEAVE revisions.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const SCHEMA_VERSION: u32 = 1;
const DATABASE_FILE: &str = "catalogue.sqlite3";
static NEXT_STAGE_ID: AtomicU64 = AtomicU64::new(0);

/// Errors returned by manifest validation, object publication, or catalogue I/O.
#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Sqlite(rusqlite::Error),
    Serialization(serde_json::Error),
    InvalidManifest {
        field: &'static str,
        reason: &'static str,
    },
    UnsupportedSchemaVersion {
        found: u32,
        supported: u32,
    },
    InvalidDigest {
        field: &'static str,
        value: String,
    },
    ObjectDigestMismatch {
        expected: String,
        actual: String,
    },
    ObjectSizeMismatch {
        expected: u64,
        actual: u64,
    },
    ObjectConflict {
        digest: String,
    },
    RevisionConflict {
        revision_id: String,
    },
    InvalidRevisionId(String),
    SizeOutOfRange(u64),
    CorruptStore(String),
    Clock,
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::Sqlite(error) => write!(formatter, "SQLite error: {error}"),
            Self::Serialization(error) => write!(formatter, "serialization error: {error}"),
            Self::InvalidManifest { field, reason } => {
                write!(formatter, "invalid manifest {field}: {reason}")
            }
            Self::UnsupportedSchemaVersion { found, supported } => write!(
                formatter,
                "unsupported manifest schema version {found}; supported version is {supported}"
            ),
            Self::InvalidDigest { field, value } => {
                write!(formatter, "invalid {field} digest: {value}")
            }
            Self::ObjectDigestMismatch { expected, actual } => write!(
                formatter,
                "object digest mismatch: expected {expected}, got {actual}"
            ),
            Self::ObjectSizeMismatch { expected, actual } => write!(
                formatter,
                "object size mismatch: expected {expected}, got {actual}"
            ),
            Self::ObjectConflict { digest } => {
                write!(formatter, "existing object conflicts with digest {digest}")
            }
            Self::RevisionConflict { revision_id } => {
                write!(formatter, "revision {revision_id} already has a different manifest")
            }
            Self::InvalidRevisionId(value) => write!(formatter, "invalid revision id: {value}"),
            Self::SizeOutOfRange(size) => write!(formatter, "object size is out of SQLite range: {size}"),
            Self::CorruptStore(message) => write!(formatter, "corrupt store: {message}"),
            Self::Clock => formatter.write_str("system clock is before UNIX epoch"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Sqlite(error) => Some(error),
            Self::Serialization(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialization(error)
    }
}

/// Immutable input used to derive a revision identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionManifest {
    schema_version: u32,
    asset_id: String,
    object_digest: String,
    object_size: u64,
    source_type: String,
    source_locator: String,
    source_path: Option<String>,
    source_range: Option<String>,
    retrieved_at: u64,
    author_evidence: Option<String>,
    license_evidence: Option<String>,
    transformations: Vec<String>,
}

impl RevisionManifest {
    /// Build a validated manifest. Transformations are sorted and deduplicated.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        schema_version: u32,
        asset_id: impl Into<String>,
        object_digest: impl Into<String>,
        object_size: u64,
        source_type: impl Into<String>,
        source_locator: impl Into<String>,
        source_path: Option<String>,
        source_range: Option<String>,
        retrieved_at: u64,
        author_evidence: Option<String>,
        license_evidence: Option<String>,
        mut transformations: Vec<String>,
    ) -> Result<Self, StoreError> {
        if schema_version != SCHEMA_VERSION {
            return Err(StoreError::UnsupportedSchemaVersion {
                found: schema_version,
                supported: SCHEMA_VERSION,
            });
        }

        let asset_id = asset_id.into();
        let object_digest = object_digest.into();
        let source_type = source_type.into();
        let source_locator = source_locator.into();

        validate_nonempty("asset_id", &asset_id)?;
        validate_digest("object_digest", &object_digest)?;
        validate_nonempty("source_type", &source_type)?;
        validate_nonempty("source_locator", &source_locator)?;
        validate_optional_nonempty("source_path", source_path.as_deref())?;
        validate_optional_nonempty("source_range", source_range.as_deref())?;
        validate_optional_nonempty("author_evidence", author_evidence.as_deref())?;
        validate_optional_nonempty("license_evidence", license_evidence.as_deref())?;

        transformations.sort();
        transformations.dedup();

        Ok(Self {
            schema_version,
            asset_id,
            object_digest,
            object_size,
            source_type,
            source_locator,
            source_path,
            source_range,
            retrieved_at,
            author_evidence,
            license_evidence,
            transformations,
        })
    }

    /// Alias for callers that prefer a fallible-constructor name.
    #[allow(clippy::too_many_arguments)]
    pub fn try_new(
        schema_version: u32,
        asset_id: impl Into<String>,
        object_digest: impl Into<String>,
        object_size: u64,
        source_type: impl Into<String>,
        source_locator: impl Into<String>,
        source_path: Option<String>,
        source_range: Option<String>,
        retrieved_at: u64,
        author_evidence: Option<String>,
        license_evidence: Option<String>,
        transformations: Vec<String>,
    ) -> Result<Self, StoreError> {
        Self::new(
            schema_version,
            asset_id,
            object_digest,
            object_size,
            source_type,
            source_locator,
            source_path,
            source_range,
            retrieved_at,
            author_evidence,
            license_evidence,
            transformations,
        )
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn asset_id(&self) -> &str {
        &self.asset_id
    }

    pub fn object_digest(&self) -> &str {
        &self.object_digest
    }

    pub fn object_size(&self) -> u64 {
        self.object_size
    }

    pub fn source_type(&self) -> &str {
        &self.source_type
    }

    pub fn source_locator(&self) -> &str {
        &self.source_locator
    }

    pub fn source_path(&self) -> Option<&str> {
        self.source_path.as_deref()
    }

    pub fn source_range(&self) -> Option<&str> {
        self.source_range.as_deref()
    }

    pub fn retrieved_at(&self) -> u64 {
        self.retrieved_at
    }

    pub fn author_evidence(&self) -> Option<&str> {
        self.author_evidence.as_deref()
    }

    pub fn license_evidence(&self) -> Option<&str> {
        self.license_evidence.as_deref()
    }

    pub fn transformations(&self) -> &[String] {
        &self.transformations
    }

    /// Serialize fields in their declared order as deterministic UTF-8 JSON.
    pub fn canonical_json(&self) -> String {
        let mut output = String::from("{");
        push_json_key(&mut output, "schema_version");
        output.push_str(&self.schema_version.to_string());
        push_json_key(&mut output, "asset_id");
        push_json_string(&mut output, &self.asset_id);
        push_json_key(&mut output, "object_digest");
        push_json_string(&mut output, &self.object_digest);
        push_json_key(&mut output, "object_size");
        output.push_str(&self.object_size.to_string());
        push_json_key(&mut output, "source_type");
        push_json_string(&mut output, &self.source_type);
        push_json_key(&mut output, "source_locator");
        push_json_string(&mut output, &self.source_locator);
        push_json_key(&mut output, "source_path");
        push_json_optional_string(&mut output, self.source_path.as_deref());
        push_json_key(&mut output, "source_range");
        push_json_optional_string(&mut output, self.source_range.as_deref());
        push_json_key(&mut output, "retrieved_at");
        output.push_str(&self.retrieved_at.to_string());
        push_json_key(&mut output, "author_evidence");
        push_json_optional_string(&mut output, self.author_evidence.as_deref());
        push_json_key(&mut output, "license_evidence");
        push_json_optional_string(&mut output, self.license_evidence.as_deref());
        push_json_key(&mut output, "transformations");
        output.push('[');
        for (index, transformation) in self.transformations.iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            push_json_string(&mut output, transformation);
        }
        output.push(']');
        output.push('}');
        output
    }

    /// Hash the canonical manifest without mutable catalogue state.
    pub fn revision_id(&self) -> String {
        sha256_hex(self.canonical_json().as_bytes())
    }
}

/// A stored immutable revision and its canonical manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionRecord {
    pub revision_id: String,
    pub manifest: RevisionManifest,
}

impl RevisionRecord {
    pub fn id(&self) -> &str {
        &self.revision_id
    }

    pub fn manifest(&self) -> &RevisionManifest {
        &self.manifest
    }
}

/// Owns the SQLite catalogue and filesystem content-addressed object store.
pub struct Store {
    root: PathBuf,
    connection: Connection,
}

impl Store {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, StoreError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        if !fs::metadata(&root)?.is_dir() {
            return Err(StoreError::InvalidManifest {
                field: "root",
                reason: "store root is not a directory",
            });
        }

        let objects = root.join("objects").join("sha256");
        let staging = root.join("staging");
        fs::create_dir_all(&objects)?;
        fs::create_dir_all(&staging)?;

        let connection = Connection::open(root.join(DATABASE_FILE))?;
        connection.execute_batch("PRAGMA foreign_keys = ON;")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        run_migrations(&connection)?;

        Ok(Self { root, connection })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn database_path(&self) -> PathBuf {
        self.root.join(DATABASE_FILE)
    }

    pub fn staging_path(&self) -> PathBuf {
        self.root.join("staging")
    }

    pub fn object_path(&self, digest: &str) -> PathBuf {
        self.root.join("objects").join("sha256").join(digest)
    }

    pub fn revision_count(&self) -> Result<usize, StoreError> {
        count_rows(&self.connection, "asset_revisions")
    }

    pub fn asset_count(&self) -> Result<usize, StoreError> {
        count_rows(&self.connection, "assets")
    }

    pub fn object_count(&self) -> Result<usize, StoreError> {
        count_rows(&self.connection, "objects")
    }

    pub fn source_observation_count(&self) -> Result<usize, StoreError> {
        count_rows(&self.connection, "source_observations")
    }

    pub fn audit_event_count(&self) -> Result<usize, StoreError> {
        count_rows(&self.connection, "audit_events")
    }

    pub fn put_revision(
        &mut self,
        manifest: &RevisionManifest,
        bytes: &[u8],
    ) -> Result<RevisionRecord, StoreError> {
        let actual_size = bytes.len() as u64;
        if actual_size != manifest.object_size {
            return Err(StoreError::ObjectSizeMismatch {
                expected: manifest.object_size,
                actual: actual_size,
            });
        }

        let actual_digest = sha256_hex(bytes);
        if actual_digest != manifest.object_digest {
            return Err(StoreError::ObjectDigestMismatch {
                expected: manifest.object_digest.clone(),
                actual: actual_digest,
            });
        }

        let object_size = i64::try_from(manifest.object_size)
            .map_err(|_| StoreError::SizeOutOfRange(manifest.object_size))?;
        self.publish_object(manifest.object_digest(), bytes)?;

        let canonical_json = manifest.canonical_json();
        let transformations_json = canonical_string_array(manifest.transformations());
        let revision_id = manifest.revision_id();
        let created_at = unix_timestamp()?;
        let transaction = self.connection.transaction()?;

        transaction.execute(
            "INSERT OR IGNORE INTO assets(asset_id, created_at) VALUES (?1, ?2)",
            params![manifest.asset_id(), created_at],
        )?;
        transaction.execute(
            "INSERT OR IGNORE INTO objects(object_digest, object_size, created_at) VALUES (?1, ?2, ?3)",
            params![manifest.object_digest(), object_size, created_at],
        )?;

        let stored_size: i64 = transaction.query_row(
            "SELECT object_size FROM objects WHERE object_digest = ?1",
            params![manifest.object_digest()],
            |row| row.get(0),
        )?;
        if stored_size != object_size {
            return Err(StoreError::ObjectConflict {
                digest: manifest.object_digest().to_owned(),
            });
        }

        let inserted = transaction.execute(
            "INSERT OR IGNORE INTO asset_revisions(
                revision_id, asset_id, object_digest, object_size, manifest_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                &revision_id,
                manifest.asset_id(),
                manifest.object_digest(),
                object_size,
                &canonical_json,
                created_at,
            ],
        )?;

        if inserted == 0 {
            let stored_manifest: String = transaction.query_row(
                "SELECT manifest_json FROM asset_revisions WHERE revision_id = ?1",
                params![&revision_id],
                |row| row.get(0),
            )?;
            if stored_manifest != canonical_json {
                return Err(StoreError::RevisionConflict { revision_id });
            }
            transaction.commit()?;
            return Ok(RevisionRecord {
                revision_id: revision_id.clone(),
                manifest: manifest.clone(),
            });
        }

        transaction.execute(
            "INSERT INTO asset_revisions_fts(
                rowid, revision_id, asset_id, source_locator, manifest_json
             ) VALUES (
                (SELECT rowid FROM asset_revisions WHERE revision_id = ?1),
                ?1, ?2, ?3, ?4
             )",
            params![
                &revision_id,
                manifest.asset_id(),
                manifest.source_locator(),
                &canonical_json,
            ],
        )?;
        transaction.execute(
            "INSERT INTO source_observations(
                revision_id, source_type, source_locator, source_path, source_range,
                retrieved_at, author_evidence, license_evidence, transformations_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                &revision_id,
                manifest.source_type(),
                manifest.source_locator(),
                manifest.source_path(),
                manifest.source_range(),
                i64::try_from(manifest.retrieved_at())
                    .map_err(|_| StoreError::SizeOutOfRange(manifest.retrieved_at()))?,
                manifest.author_evidence(),
                manifest.license_evidence(),
                transformations_json,
            ],
        )?;
        transaction.execute(
            "INSERT INTO audit_events(event_type, revision_id, event_json, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params!["revision_published", &revision_id, &canonical_json, created_at],
        )?;
        transaction.commit()?;

        Ok(RevisionRecord {
            revision_id: manifest.revision_id(),
            manifest: manifest.clone(),
        })
    }
    fn publish_object(&self, digest: &str, bytes: &[u8]) -> Result<(), StoreError> {
        let destination = self.object_path(digest);
        match fs::symlink_metadata(&destination) {
            Ok(metadata) => {
                if !metadata.file_type().is_file()
                    || metadata.len() != bytes.len() as u64
                    || sha256_file(&destination)? != digest
                {
                    return Err(StoreError::ObjectConflict {
                        digest: digest.to_owned(),
                    });
                }
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(StoreError::Io(error)),
        }

        let (mut staged, staged_path) = self.create_staging_file(digest)?;
        staged.write_all(bytes)?;
        staged.sync_all()?;
        drop(staged);

        match fs::hard_link(&staged_path, &destination) {
            Ok(()) => {
                let parent = destination.parent().ok_or_else(|| {
                    StoreError::CorruptStore("object path has no parent".to_owned())
                })?;
                sync_directory(parent)?;
                remove_staging_file(&staged_path)?;
                sync_directory(&self.staging_path())?;
                Ok(())
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                remove_staging_file(&staged_path)?;
                let metadata = fs::symlink_metadata(&destination)?;
                if metadata.file_type().is_file()
                    && metadata.len() == bytes.len() as u64
                    && sha256_file(&destination)? == digest
                {
                    Ok(())
                } else {
                    Err(StoreError::ObjectConflict {
                        digest: digest.to_owned(),
                    })
                }
            }
            Err(error) => Err(StoreError::Io(error)),
        }
    }

    pub fn get_revision(&self, revision_id: &str) -> Result<Option<RevisionRecord>, StoreError> {
        validate_digest("revision_id", revision_id)?;
        let manifest_json = self
            .connection
            .query_row(
                "SELECT manifest_json FROM asset_revisions WHERE revision_id = ?1",
                params![revision_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        let Some(manifest_json) = manifest_json else {
            return Ok(None);
        };

        let manifest: RevisionManifest = serde_json::from_str(&manifest_json)?;
        if manifest.revision_id() != revision_id {
            return Err(StoreError::CorruptStore(format!(
                "revision {revision_id} does not match its manifest"
            )));
        }
        Ok(Some(RevisionRecord {
            revision_id: revision_id.to_owned(),
            manifest,
        }))
    }


    fn create_staging_file(&self, digest: &str) -> Result<(File, PathBuf), StoreError> {
        for _ in 0..32 {
            let sequence = NEXT_STAGE_ID.fetch_add(1, Ordering::Relaxed);
            let path = self.staging_path().join(format!(
                "{digest}.{}.{sequence}.tmp",
                std::process::id()
            ));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(file) => return Ok((file, path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(StoreError::Io(error)),
            }
        }
        Err(StoreError::CorruptStore(
            "could not allocate a unique staging path".to_owned(),
        ))
    }
}

fn validate_nonempty(field: &'static str, value: &str) -> Result<(), StoreError> {
    if value.trim().is_empty() {
        return Err(StoreError::InvalidManifest {
            field,
            reason: "must not be empty",
        });
    }
    Ok(())
}

fn validate_optional_nonempty(field: &'static str, value: Option<&str>) -> Result<(), StoreError> {
    if let Some(value) = value {
        validate_nonempty(field, value)?;
    }
    Ok(())
}

fn validate_digest(field: &'static str, value: &str) -> Result<(), StoreError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        if field == "revision_id" {
            return Err(StoreError::InvalidRevisionId(value.to_owned()));
        }
        return Err(StoreError::InvalidDigest {
            field,
            value: value.to_owned(),
        });
    }
    Ok(())
}

fn push_json_key(output: &mut String, key: &str) {
    if output.len() > 1 {
        output.push(',');
    }
    push_json_string(output, key);
    output.push(':');
}

fn push_json_optional_string(output: &mut String, value: Option<&str>) {
    match value {
        Some(value) => push_json_string(output, value),
        None => output.push_str("null"),
    }
}

fn push_json_string(output: &mut String, value: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{08}' => output.push_str("\\b"),
            '\u{0c}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character <= '\u{1f}' => {
                let code = character as u32;
                output.push_str("\\u00");
                output.push(HEX[((code >> 4) & 0x0f) as usize] as char);
                output.push(HEX[(code & 0x0f) as usize] as char);
            }
            character => output.push(character),
        }
    }
    output.push('"');
}

fn canonical_string_array(values: &[String]) -> String {
    let mut output = String::from("[");
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        push_json_string(&mut output, value);
    }
    output.push(']');
    output
}

fn sha256_hex(bytes: &[u8]) -> String {
    digest_hex(Sha256::digest(bytes))
}

fn digest_hex(digest: impl AsRef<[u8]>) -> String {
    let digest = digest.as_ref();
    let mut output = String::with_capacity(digest.len() * 2);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in digest {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn sha256_file(path: &Path) -> Result<String, StoreError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(digest_hex(hasher.finalize()))
}

fn unix_timestamp() -> Result<i64, StoreError> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StoreError::Clock)?
        .as_secs();
    i64::try_from(seconds).map_err(|_| StoreError::SizeOutOfRange(seconds))
}

fn sync_directory(path: &Path) -> Result<(), StoreError> {
    File::open(path)?.sync_all()?;
    Ok(())
}

fn remove_staging_file(path: &Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(StoreError::Io(error)),
    }
}

fn count_rows(connection: &Connection, table: &str) -> Result<usize, StoreError> {
    let sql = format!("SELECT COUNT(*) FROM {table}");
    let count: i64 = connection.query_row(&sql, [], |row| row.get(0))?;
    usize::try_from(count).map_err(|_| StoreError::CorruptStore(format!("negative row count in {table}")))
}

fn run_migrations(connection: &Connection) -> Result<(), StoreError> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations(
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );",
    )?;
    let current: Option<i64> = connection.query_row(
        "SELECT MAX(version) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if let Some(version) = current {
        if version > i64::from(SCHEMA_VERSION) {
            return Err(StoreError::CorruptStore(format!(
                "database schema version {version} is newer than supported version {SCHEMA_VERSION}"
            )));
        }
        if version == i64::from(SCHEMA_VERSION) {
            return Ok(());
        }
    }

    let transaction = connection.unchecked_transaction()?;
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS assets(
            asset_id TEXT PRIMARY KEY,
            created_at INTEGER NOT NULL,
            CHECK(length(trim(asset_id)) > 0)
        );
        CREATE TABLE IF NOT EXISTS objects(
            object_digest TEXT PRIMARY KEY,
            object_size INTEGER NOT NULL CHECK(object_size >= 0),
            created_at INTEGER NOT NULL,
            CHECK(length(object_digest) = 64 AND object_digest NOT GLOB '*[^0-9a-f]*')
        );
        CREATE TABLE IF NOT EXISTS asset_revisions(
            revision_id TEXT PRIMARY KEY,
            asset_id TEXT NOT NULL REFERENCES assets(asset_id),
            object_digest TEXT NOT NULL REFERENCES objects(object_digest),
            object_size INTEGER NOT NULL CHECK(object_size >= 0),
            manifest_json TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            UNIQUE(asset_id, revision_id),
            CHECK(length(revision_id) = 64 AND revision_id NOT GLOB '*[^0-9a-f]*')
        );
        CREATE TABLE IF NOT EXISTS source_observations(
            revision_id TEXT PRIMARY KEY REFERENCES asset_revisions(revision_id),
            source_type TEXT NOT NULL CHECK(length(trim(source_type)) > 0),
            source_locator TEXT NOT NULL CHECK(length(trim(source_locator)) > 0),
            source_path TEXT,
            source_range TEXT,
            retrieved_at INTEGER NOT NULL,
            author_evidence TEXT,
            license_evidence TEXT,
            transformations_json TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS audit_events(
            sequence INTEGER PRIMARY KEY AUTOINCREMENT,
            event_type TEXT NOT NULL,
            revision_id TEXT REFERENCES asset_revisions(revision_id),
            event_json TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS asset_revisions_fts USING fts5(
            revision_id UNINDEXED,
            asset_id UNINDEXED,
            source_locator,
            manifest_json
        );
        CREATE TRIGGER IF NOT EXISTS immutable_assets_update
            BEFORE UPDATE ON assets BEGIN
                SELECT RAISE(ABORT, 'assets are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_assets_delete
            BEFORE DELETE ON assets BEGIN
                SELECT RAISE(ABORT, 'assets are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_objects_update
            BEFORE UPDATE ON objects BEGIN
                SELECT RAISE(ABORT, 'objects are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_objects_delete
            BEFORE DELETE ON objects BEGIN
                SELECT RAISE(ABORT, 'objects are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_asset_revisions_update
            BEFORE UPDATE ON asset_revisions BEGIN
                SELECT RAISE(ABORT, 'asset revisions are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_asset_revisions_delete
            BEFORE DELETE ON asset_revisions BEGIN
                SELECT RAISE(ABORT, 'asset revisions are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_source_observations_update
            BEFORE UPDATE ON source_observations BEGIN
                SELECT RAISE(ABORT, 'source observations are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_source_observations_delete
            BEFORE DELETE ON source_observations BEGIN
                SELECT RAISE(ABORT, 'source observations are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_audit_events_update
            BEFORE UPDATE ON audit_events BEGIN
                SELECT RAISE(ABORT, 'audit events are immutable');
            END;
        CREATE TRIGGER IF NOT EXISTS immutable_audit_events_delete
            BEFORE DELETE ON audit_events BEGIN
                SELECT RAISE(ABORT, 'audit events are immutable');
            END;",
    )?;
    transaction.execute(
        "INSERT INTO schema_migrations(version, applied_at) VALUES (?1, ?2)",
        params![SCHEMA_VERSION, unix_timestamp()?],
    )?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(
        bytes: &[u8],
        author_evidence: Option<&str>,
        transformations: Vec<&str>,
    ) -> RevisionManifest {
        RevisionManifest::new(
            SCHEMA_VERSION,
            "asset-1",
            sha256_hex(bytes),
            bytes.len() as u64,
            "git",
            "https://example.test/repo",
            Some("src/lib.rs".to_owned()),
            Some("1:4".to_owned()),
            1_700_000_000,
            author_evidence.map(str::to_owned),
            Some("license-observation".to_owned()),
            transformations.into_iter().map(str::to_owned).collect(),
        )
        .expect("test manifest is valid")
    }

    fn temp_root(label: &str) -> PathBuf {
        let sequence = NEXT_STAGE_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("weave-store-{label}-{}-{sequence}", std::process::id()));
        fs::create_dir_all(&root).expect("create temporary store root");
        root
    }

    fn remove_root(root: &Path) {
        fs::remove_dir_all(root).expect("remove temporary store root");
    }

    #[test]
    fn canonical_identity_is_stable_and_normalizes_transformations() {
        let bytes = b"same bytes";
        let first = manifest(bytes, None, vec!["z", "a", "a"]);
        let second = manifest(bytes, None, vec!["a", "z"]);
        assert_eq!(first.transformations(), &["a", "z"]);
        assert_eq!(first.canonical_json(), second.canonical_json());
        assert_eq!(first.revision_id(), second.revision_id());
    }

    #[test]
    fn attribution_change_creates_distinct_immutable_revision() {
        let root = temp_root("attribution");
        let mut store = Store::open(&root).expect("open store");
        let bytes = b"same bytes";
        let first = manifest(bytes, Some("author-a"), Vec::new());
        let second = manifest(bytes, Some("author-b"), Vec::new());
        let first_record = store.put_revision(&first, bytes).expect("publish first");
        let second_record = store.put_revision(&second, bytes).expect("publish second");
        assert_ne!(first_record.revision_id, second_record.revision_id);
        assert_eq!(store.revision_count().expect("count revisions"), 2);
        assert_eq!(store.object_count().expect("count objects"), 1);
        assert_eq!(store.source_observation_count().expect("count observations"), 2);
        assert_eq!(store.get_revision(&first_record.revision_id).expect("get first").unwrap().manifest, first);
        remove_root(&root);
    }

    #[test]
    fn object_digest_and_size_mismatches_are_rejected() {
        let root = temp_root("mismatch");
        let mut store = Store::open(&root).expect("open store");
        let bytes = b"actual bytes";
        let wrong_digest = RevisionManifest::new(
            SCHEMA_VERSION,
            "asset-1",
            "0000000000000000000000000000000000000000000000000000000000000000",
            bytes.len() as u64,
            "upload",
            "upload-1",
            None,
            None,
            1,
            None,
            None,
            Vec::new(),
        )
        .expect("manifest validates independently of bytes");
        assert!(matches!(
            store.put_revision(&wrong_digest, bytes),
            Err(StoreError::ObjectDigestMismatch { .. })
        ));
        let wrong_size = manifest(bytes, None, Vec::new());
        let wrong_size = RevisionManifest {
            object_size: wrong_size.object_size() + 1,
            ..wrong_size
        };
        assert!(matches!(
            store.put_revision(&wrong_size, bytes),
            Err(StoreError::ObjectSizeMismatch { .. })
        ));
        assert_eq!(store.revision_count().expect("count revisions"), 0);
        remove_root(&root);
    }

    #[test]
    fn repeated_identical_publish_is_idempotent() {
        let root = temp_root("idempotent");
        let mut store = Store::open(&root).expect("open store");
        let bytes = b"same bytes";
        let manifest = manifest(bytes, None, Vec::new());
        let first = store.put_revision(&manifest, bytes).expect("publish first");
        let second = store.put_revision(&manifest, bytes).expect("publish second");
        assert_eq!(first, second);
        assert_eq!(store.revision_count().expect("count revisions"), 1);
        assert_eq!(store.object_count().expect("count objects"), 1);
        assert_eq!(store.audit_event_count().expect("count events"), 1);
        remove_root(&root);
    }

    #[test]
    fn history_preserves_two_revisions() {
        let root = temp_root("history");
        let mut store = Store::open(&root).expect("open store");
        let first_bytes = b"first";
        let second_bytes = b"second";
        let first = manifest(first_bytes, None, Vec::new());
        let second = manifest(second_bytes, None, Vec::new());
        let first_record = store.put_revision(&first, first_bytes).expect("publish first");
        let second_record = store.put_revision(&second, second_bytes).expect("publish second");
        assert_ne!(first_record.revision_id, second_record.revision_id);
        assert_eq!(store.get_revision(&first_record.revision_id).expect("get first").unwrap().manifest, first);
        assert_eq!(store.get_revision(&second_record.revision_id).expect("get second").unwrap().manifest, second);
        assert_eq!(store.revision_count().expect("count revisions"), 2);
        remove_root(&root);
    }

    #[test]
    fn existing_object_is_never_overwritten() {
        let root = temp_root("no-overwrite");
        let mut store = Store::open(&root).expect("open store");
        let bytes = b"same bytes";
        let manifest = manifest(bytes, None, Vec::new());
        let path = store.object_path(manifest.object_digest());
        fs::write(&path, b"sentinel!!").expect("write sentinel");
        assert!(matches!(
            store.put_revision(&manifest, bytes),
            Err(StoreError::ObjectConflict { .. })
        ));
        assert_eq!(fs::read(path).expect("read sentinel"), b"sentinel!!");
        assert_eq!(store.revision_count().expect("count revisions"), 0);
        remove_root(&root);
    }

    #[test]
    fn immutable_triggers_reject_mutation() {
        let root = temp_root("immutable");
        let mut store = Store::open(&root).expect("open store");
        let bytes = b"same bytes";
        let manifest = manifest(bytes, None, Vec::new());
        let record = store.put_revision(&manifest, bytes).expect("publish revision");
        assert!(store
            .connection
            .execute(
                "UPDATE asset_revisions SET manifest_json = ?1 WHERE revision_id = ?2",
                params!["{}", record.revision_id],
            )
            .is_err());
        assert!(store
            .connection
            .execute(
                "DELETE FROM asset_revisions WHERE revision_id = ?1",
                params![record.revision_id],
            )
            .is_err());
        remove_root(&root);
    }
}
