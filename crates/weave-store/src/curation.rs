use rusqlite::{params, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};

use crate::{random_hex, sha256_hex, unix_timestamp, Actor, Store, StoreError};

pub const MAX_COMMENT_BODY: usize = 4096;
pub const MAX_COMMENT_EVIDENCE: usize = 512;
pub const MAX_COMMENT_MODEL: usize = 256;
pub const MAX_LIFECYCLE_REASON: usize = 1024;
pub const MAX_IDEMPOTENCY_KEY: usize = 256;
const EVENT_ID_BYTES: usize = 16;
const MAX_SUMMARY_COMMENTS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromotionState {
    Discovered,
    Candidate,
    Approved,
}

impl PromotionState {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Discovered => "discovered",
            Self::Candidate => "candidate",
            Self::Approved => "approved",
        }
    }

    fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "discovered" => Ok(Self::Discovered),
            "candidate" => Ok(Self::Candidate),
            "approved" => Ok(Self::Approved),
            other => Err(StoreError::CorruptStore(format!(
                "unknown promotion state {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityState {
    Active,
    Deprecated,
    Archived,
    Removed,
}

impl AvailabilityState {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Deprecated => "deprecated",
            Self::Archived => "archived",
            Self::Removed => "removed",
        }
    }

    fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "active" => Ok(Self::Active),
            "deprecated" => Ok(Self::Deprecated),
            "archived" => Ok(Self::Archived),
            "removed" => Ok(Self::Removed),
            other => Err(StoreError::CorruptStore(format!(
                "unknown availability state {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecurityState {
    Unknown,
    Clear,
    Quarantined,
}

impl SecurityState {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Clear => "clear",
            Self::Quarantined => "quarantined",
        }
    }

    fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "unknown" => Ok(Self::Unknown),
            "clear" => Ok(Self::Clear),
            "quarantined" => Ok(Self::Quarantined),
            other => Err(StoreError::CorruptStore(format!(
                "unknown security state {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentAuthorKind {
    Human,
    Ai,
}

impl CommentAuthorKind {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Ai => "ai",
        }
    }

    fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "human" => Ok(Self::Human),
            "ai" => Ok(Self::Ai),
            other => Err(StoreError::CorruptStore(format!(
                "unknown comment author kind {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifecycleChange {
    pub promotion: Option<PromotionState>,
    pub availability: Option<AvailabilityState>,
    pub security: Option<SecurityState>,
    pub reason: Option<String>,
    pub expected_sequence: u64,
}

impl LifecycleChange {
    pub fn new(expected_sequence: u64) -> Self {
        Self {
            promotion: None,
            availability: None,
            security: None,
            reason: None,
            expected_sequence,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifecycleHead {
    pub revision_id: String,
    pub asset_id: String,
    pub sequence: u64,
    pub promotion: PromotionState,
    pub availability: AvailabilityState,
    pub security: SecurityState,
    pub reason: Option<String>,
    pub actor: Option<Actor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentRecord {
    pub comment_id: String,
    pub asset_id: String,
    pub revision_id: String,
    pub actor: Actor,
    pub author_kind: CommentAuthorKind,
    pub body: String,
    pub evidence: Option<String>,
    pub model: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatingDistribution {
    pub rating: u8,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurationSummary {
    pub asset_id: String,
    pub revision_id: String,
    pub starred: bool,
    pub star_count: u64,
    pub rating: Option<u8>,
    pub rating_count: u64,
    pub rating_average: Option<f64>,
    pub rating_distribution: Vec<RatingDistribution>,
    pub comments: Vec<CommentRecord>,
    pub lifecycle: LifecycleHead,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummaryItem {
    pub project_id: String,
    pub asset_count: u64,
    pub revision_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub projects: Vec<ProjectSummaryItem>,
    pub project_model_available: bool,
    pub assets: u64,
    pub revisions: u64,
    pub inventory_sources: u64,
    pub inventory_snapshots: u64,
    pub operations: u64,
    pub starred_assets: u64,
    pub ratings: u64,
    pub comments: u64,
    pub unknown: Vec<String>,
    pub planned: Vec<String>,
}

impl Store {
    pub fn curation_summary(
        &self,
        actor: Actor,
        revision_id: &str,
    ) -> Result<CurationSummary, StoreError> {
        let (asset_id, _) = self.revision_context(revision_id)?;
        self.curation_summary_for_context(actor, revision_id, &asset_id)
    }

    pub fn set_star(
        &mut self,
        actor: Actor,
        revision_id: &str,
        starred: bool,
        idempotency_key: &str,
    ) -> Result<CurationSummary, StoreError> {
        let (asset_id, _) = self.revision_context(revision_id)?;
        validate_idempotency_key(idempotency_key)?;
        let digest = request_digest("star", revision_id, if starred { "true" } else { "false" });
        let actor_name = actor.storage_name();
        let now = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        if prior_event(&transaction, actor_name, idempotency_key, &digest, "star")?.is_some() {
            transaction.commit()?;
            return self.curation_summary_for_context(actor, revision_id, &asset_id);
        }
        let event_id = insert_event(
            &transaction,
            &asset_id,
            Some(revision_id),
            actor_name,
            "star",
            idempotency_key,
            &digest,
            now,
        )?;
        transaction.execute(
            "INSERT INTO star_events(event_id, asset_id, revision_id, actor, starred, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                &event_id,
                &asset_id,
                revision_id,
                actor_name,
                i64::from(starred),
                now
            ],
        )?;
        transaction.execute(
            "INSERT INTO star_heads(actor, asset_id, revision_id, starred, event_id, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(actor, asset_id, revision_id) DO UPDATE SET
                starred = excluded.starred,
                event_id = excluded.event_id,
                updated_at = excluded.updated_at",
            params![
                actor_name,
                &asset_id,
                revision_id,
                i64::from(starred),
                &event_id,
                now
            ],
        )?;
        transaction.commit()?;
        self.curation_summary_for_context(actor, revision_id, &asset_id)
    }

    pub fn toggle_star(
        &mut self,
        actor: Actor,
        revision_id: &str,
        idempotency_key: &str,
    ) -> Result<CurationSummary, StoreError> {
        let current = self.curation_summary(actor, revision_id)?.starred;
        self.set_star(actor, revision_id, !current, idempotency_key)
    }

    pub fn set_rating(
        &mut self,
        actor: Actor,
        revision_id: &str,
        rating: u8,
        idempotency_key: &str,
    ) -> Result<CurationSummary, StoreError> {
        if !(1..=5).contains(&rating) {
            return Err(StoreError::InvalidCuration {
                field: "rating",
                reason: "rating must be between 1 and 5",
            });
        }
        let (asset_id, _) = self.revision_context(revision_id)?;
        validate_idempotency_key(idempotency_key)?;
        let digest = request_digest("rating", revision_id, &rating.to_string());
        let actor_name = actor.storage_name();
        let now = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        if prior_event(&transaction, actor_name, idempotency_key, &digest, "rating")?.is_some() {
            transaction.commit()?;
            return self.curation_summary_for_context(actor, revision_id, &asset_id);
        }
        let event_id = insert_event(
            &transaction,
            &asset_id,
            Some(revision_id),
            actor_name,
            "rating",
            idempotency_key,
            &digest,
            now,
        )?;
        transaction.execute(
            "INSERT INTO rating_events(event_id, asset_id, revision_id, actor, rating, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                &event_id,
                &asset_id,
                revision_id,
                actor_name,
                i64::from(rating),
                now
            ],
        )?;
        transaction.execute(
            "INSERT INTO rating_heads(actor, asset_id, revision_id, rating, event_id, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(actor, asset_id, revision_id) DO UPDATE SET
                rating = excluded.rating,
                event_id = excluded.event_id,
                updated_at = excluded.updated_at",
            params![
                actor_name,
                &asset_id,
                revision_id,
                i64::from(rating),
                &event_id,
                now
            ],
        )?;
        transaction.commit()?;
        self.curation_summary_for_context(actor, revision_id, &asset_id)
    }

    pub fn add_comment(
        &mut self,
        actor: Actor,
        revision_id: &str,
        author_kind: CommentAuthorKind,
        body: String,
        evidence: Option<String>,
        model: Option<String>,
        idempotency_key: &str,
    ) -> Result<CommentRecord, StoreError> {
        validate_comment(&author_kind, &body, evidence.as_deref(), model.as_deref())?;
        let (asset_id, _) = self.revision_context(revision_id)?;
        validate_idempotency_key(idempotency_key)?;
        let payload = format!(
            "{}\n{}\n{}\n{}",
            author_kind.storage_name(),
            body,
            evidence.as_deref().unwrap_or_default(),
            model.as_deref().unwrap_or_default()
        );
        let digest = request_digest("comment", revision_id, &payload);
        let actor_name = actor.storage_name();
        let now = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        if let Some(event_id) = prior_event(
            &transaction,
            actor_name,
            idempotency_key,
            &digest,
            "comment",
        )? {
            let comment = transaction
                .query_row(
                    "SELECT comment_id, asset_id, revision_id, actor, author_kind, body,
                            evidence, model, created_at
                     FROM comments WHERE event_id = ?1",
                    params![event_id],
                    read_comment,
                )
                .optional()?
                .ok_or_else(|| {
                    StoreError::CorruptStore("comment idempotency event has no comment".to_owned())
                })?;
            transaction.commit()?;
            return Ok(comment);
        }
        let event_id = insert_event(
            &transaction,
            &asset_id,
            Some(revision_id),
            actor_name,
            "comment",
            idempotency_key,
            &digest,
            now,
        )?;
        let comment_id = random_hex(EVENT_ID_BYTES)?;
        transaction.execute(
            "INSERT INTO comments(
                comment_id, event_id, asset_id, revision_id, actor, author_kind,
                body, evidence, model, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                &comment_id,
                &event_id,
                &asset_id,
                revision_id,
                actor_name,
                author_kind.storage_name(),
                &body,
                evidence.as_deref(),
                model.as_deref(),
                now
            ],
        )?;
        transaction.commit()?;
        Ok(CommentRecord {
            comment_id,
            asset_id,
            revision_id: revision_id.to_owned(),
            actor,
            author_kind,
            body,
            evidence,
            model,
            created_at: now,
        })
    }

    pub fn lifecycle(&self, actor: Actor, revision_id: &str) -> Result<LifecycleHead, StoreError> {
        let (asset_id, _) = self.revision_context(revision_id)?;
        let _ = actor;
        self.lifecycle_head(revision_id, &asset_id)
    }

    pub fn update_lifecycle(
        &mut self,
        actor: Actor,
        revision_id: &str,
        change: LifecycleChange,
        idempotency_key: &str,
    ) -> Result<LifecycleHead, StoreError> {
        validate_lifecycle_change(&change)?;
        let (asset_id, _) = self.revision_context(revision_id)?;
        validate_idempotency_key(idempotency_key)?;
        let payload = serde_json::to_string(&change)?;
        let digest = request_digest("lifecycle", revision_id, &payload);
        let actor_name = actor.storage_name();
        let now = unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        if let Some(event_id) = prior_event(
            &transaction,
            actor_name,
            idempotency_key,
            &digest,
            "lifecycle",
        )? {
            let head = transaction
                .query_row(
                    "SELECT expected_sequence, promotion, availability, security, reason
                     FROM lifecycle_events WHERE event_id = ?1",
                    params![event_id],
                    |row| {
                        let expected: i64 = row.get(0)?;
                        let sequence = expected
                            .checked_add(1)
                            .ok_or(rusqlite::Error::IntegralValueOutOfRange(0, expected))?;
                        Ok((
                            sequence,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, Option<String>>(4)?,
                        ))
                    },
                )
                .optional()?;
            let Some((sequence, promotion, availability, security, reason)) = head else {
                return Err(StoreError::CorruptStore(
                    "lifecycle idempotency event has no lifecycle event".to_owned(),
                ));
            };
            transaction.commit()?;
            return Ok(LifecycleHead {
                revision_id: revision_id.to_owned(),
                asset_id,
                sequence: to_u64(sequence, "lifecycle sequence")?,
                promotion: PromotionState::from_storage(&promotion)?,
                availability: AvailabilityState::from_storage(&availability)?,
                security: SecurityState::from_storage(&security)?,
                reason,
                actor: Some(actor),
            });
        }
        let current = lifecycle_head_tx(&transaction, revision_id, &asset_id)?;
        if change.expected_sequence != current.sequence {
            return Err(StoreError::CurationConflict {
                expected: change.expected_sequence,
                actual: current.sequence,
            });
        }
        let promotion = change.promotion.unwrap_or(current.promotion);
        let availability = change.availability.unwrap_or(current.availability);
        let security = change.security.unwrap_or(current.security);
        let event_id = insert_event(
            &transaction,
            &asset_id,
            Some(revision_id),
            actor_name,
            "lifecycle",
            idempotency_key,
            &digest,
            now,
        )?;
        transaction.execute(
            "INSERT INTO lifecycle_events(
                event_id, asset_id, revision_id, actor, expected_sequence,
                promotion, availability, security, reason, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                &event_id,
                &asset_id,
                revision_id,
                actor_name,
                i64::try_from(change.expected_sequence)
                    .map_err(|_| StoreError::SizeOutOfRange(change.expected_sequence))?,
                promotion.storage_name(),
                availability.storage_name(),
                security.storage_name(),
                change.reason.as_deref(),
                now
            ],
        )?;
        let sequence = change
            .expected_sequence
            .checked_add(1)
            .ok_or(StoreError::SizeOutOfRange(change.expected_sequence))?;
        transaction.execute(
            "INSERT INTO lifecycle_heads(
                asset_id, revision_id, sequence, promotion, availability, security,
                reason, actor, event_id, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(asset_id, revision_id) DO UPDATE SET
                sequence = excluded.sequence,
                promotion = excluded.promotion,
                availability = excluded.availability,
                security = excluded.security,
                reason = excluded.reason,
                actor = excluded.actor,
                event_id = excluded.event_id,
                updated_at = excluded.updated_at",
            params![
                &asset_id,
                revision_id,
                i64::try_from(sequence).map_err(|_| StoreError::SizeOutOfRange(sequence))?,
                promotion.storage_name(),
                availability.storage_name(),
                security.storage_name(),
                change.reason.as_deref(),
                actor_name,
                &event_id,
                now
            ],
        )?;
        transaction.commit()?;
        Ok(LifecycleHead {
            revision_id: revision_id.to_owned(),
            asset_id,
            sequence,
            promotion,
            availability,
            security,
            reason: change.reason,
            actor: Some(actor),
        })
    }

    pub fn project_summary(&self) -> Result<ProjectSummary, StoreError> {
        Ok(ProjectSummary {
            projects: Vec::new(),
            project_model_available: false,
            assets: count_table(&self.connection, "assets")?,
            revisions: count_table(&self.connection, "asset_revisions")?,
            inventory_sources: count_table(&self.connection, "source_roots")?,
            inventory_snapshots: count_table(&self.connection, "source_snapshots")?,
            operations: count_table(&self.connection, "operations")?,
            starred_assets: count_query(
                &self.connection,
                "SELECT COUNT(DISTINCT asset_id) FROM star_heads WHERE starred = 1",
            )?,
            ratings: count_table(&self.connection, "rating_heads")?,
            comments: count_table(&self.connection, "comments")?,
            unknown: vec!["project identity and membership are not modeled".to_owned()],
            planned: vec!["project grouping and project-level curation".to_owned()],
        })
    }

    pub fn project_summaries(&self) -> Result<ProjectSummary, StoreError> {
        self.project_summary()
    }

    fn revision_context(&self, revision_id: &str) -> Result<(String, String), StoreError> {
        crate::validate_digest("revision_id", revision_id)?;
        self.connection
            .query_row(
                "SELECT asset_id, revision_id FROM asset_revisions WHERE revision_id = ?1",
                params![revision_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| StoreError::AssetNotFound(revision_id.to_owned()))
    }

    fn curation_summary_for_context(
        &self,
        actor: Actor,
        revision_id: &str,
        asset_id: &str,
    ) -> Result<CurationSummary, StoreError> {
        let actor_name = actor.storage_name();
        let starred = self
            .connection
            .query_row(
                "SELECT starred FROM star_heads
                 WHERE actor = ?1 AND asset_id = ?2 AND revision_id = ?3",
                params![actor_name, asset_id, revision_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
            .unwrap_or(0)
            != 0;
        let star_count = count_query_params(
            &self.connection,
            "SELECT COUNT(*) FROM star_heads
             WHERE asset_id = ?1 AND revision_id = ?2 AND starred = 1",
            params![asset_id, revision_id],
        )?;
        let rating = self
            .connection
            .query_row(
                "SELECT rating FROM rating_heads
                 WHERE actor = ?1 AND asset_id = ?2 AND revision_id = ?3",
                params![actor_name, asset_id, revision_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
            .map(|value| to_u8(value, "rating"))
            .transpose()?;
        let rating_count = count_query_params(
            &self.connection,
            "SELECT COUNT(*) FROM rating_heads WHERE asset_id = ?1 AND revision_id = ?2",
            params![asset_id, revision_id],
        )?;
        let rating_average = self.connection.query_row(
            "SELECT AVG(rating) FROM rating_heads
                 WHERE asset_id = ?1 AND revision_id = ?2",
            params![asset_id, revision_id],
            |row| row.get::<_, Option<f64>>(0),
        )?;
        let mut distribution_statement = self.connection.prepare(
            "SELECT rating, COUNT(*) FROM rating_heads
             WHERE asset_id = ?1 AND revision_id = ?2 GROUP BY rating ORDER BY rating",
        )?;
        let rating_distribution = distribution_statement
            .query_map(params![asset_id, revision_id], |row| {
                Ok(RatingDistribution {
                    rating: to_u8(row.get(0)?, "rating")?,
                    count: to_u64_sql(row.get(1)?, "rating count")?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut comments_statement = self.connection.prepare(
            "SELECT comment_id, asset_id, revision_id, actor, author_kind, body,
                    evidence, model, created_at
             FROM comments WHERE asset_id = ?1 AND revision_id = ?2
             ORDER BY created_at DESC, comment_id DESC LIMIT ?3",
        )?;
        let comments = comments_statement
            .query_map(
                params![asset_id, revision_id, MAX_SUMMARY_COMMENTS as i64],
                read_comment,
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(CurationSummary {
            asset_id: asset_id.to_owned(),
            revision_id: revision_id.to_owned(),
            starred,
            star_count,
            rating,
            rating_count,
            rating_average,
            rating_distribution,
            comments,
            lifecycle: self.lifecycle_head(revision_id, asset_id)?,
        })
    }

    fn lifecycle_head(
        &self,
        revision_id: &str,
        asset_id: &str,
    ) -> Result<LifecycleHead, StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let head = lifecycle_head_tx(&transaction, revision_id, asset_id)?;
        transaction.rollback()?;
        Ok(head)
    }
}

fn validate_idempotency_key(value: &str) -> Result<(), StoreError> {
    if value.trim().is_empty() || value.len() > MAX_IDEMPOTENCY_KEY {
        return Err(StoreError::InvalidCuration {
            field: "idempotency_key",
            reason: "idempotency key must be non-empty and at most 256 bytes",
        });
    }
    Ok(())
}

fn validate_comment(
    author_kind: &CommentAuthorKind,
    body: &str,
    evidence: Option<&str>,
    model: Option<&str>,
) -> Result<(), StoreError> {
    if body.trim().is_empty() || body.len() > MAX_COMMENT_BODY {
        return Err(StoreError::InvalidCuration {
            field: "body",
            reason: "comment body must be non-empty and at most 4096 bytes",
        });
    }
    if evidence.is_some_and(|value| value.len() > MAX_COMMENT_EVIDENCE) {
        return Err(StoreError::InvalidCuration {
            field: "evidence",
            reason: "evidence must be at most 512 bytes",
        });
    }
    if model.is_some_and(|value| value.len() > MAX_COMMENT_MODEL) {
        return Err(StoreError::InvalidCuration {
            field: "model",
            reason: "model must be at most 256 bytes",
        });
    }
    match author_kind {
        CommentAuthorKind::Ai
            if evidence.is_none_or(|value| value.trim().is_empty())
                || model.is_none_or(|value| value.trim().is_empty()) =>
        {
            Err(StoreError::InvalidCuration {
                field: "evidence",
                reason: "AI comments require evidence and model metadata",
            })
        }
        CommentAuthorKind::Human if evidence.is_some() || model.is_some() => {
            Err(StoreError::InvalidCuration {
                field: "author_kind",
                reason: "human comments cannot carry AI metadata",
            })
        }
        _ => Ok(()),
    }
}

fn validate_lifecycle_change(change: &LifecycleChange) -> Result<(), StoreError> {
    if change
        .reason
        .as_deref()
        .is_some_and(|reason| reason.len() > MAX_LIFECYCLE_REASON)
    {
        return Err(StoreError::InvalidCuration {
            field: "reason",
            reason: "lifecycle reason must be at most 1024 bytes",
        });
    }
    if change.promotion.is_none()
        && change.availability.is_none()
        && change.security.is_none()
        && change.reason.is_none()
    {
        return Err(StoreError::InvalidCuration {
            field: "lifecycle",
            reason: "at least one lifecycle field must change",
        });
    }
    Ok(())
}

fn request_digest(kind: &str, revision_id: &str, payload: &str) -> String {
    sha256_hex(format!("{kind}\n{revision_id}\n{payload}").as_bytes())
}

fn prior_event(
    transaction: &Transaction<'_>,
    actor: &str,
    idempotency_key: &str,
    digest: &str,
    kind: &str,
) -> Result<Option<String>, StoreError> {
    let row: Option<(String, String, String)> = transaction
        .query_row(
            "SELECT event_id, kind, request_digest FROM curation_events
             WHERE actor = ?1 AND idempotency_key = ?2",
            params![actor, idempotency_key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((event_id, prior_kind, prior_digest)) = row else {
        return Ok(None);
    };
    if prior_kind != kind || prior_digest != digest {
        return Err(StoreError::CurationIdempotencyConflict);
    }
    Ok(Some(event_id))
}

fn insert_event(
    transaction: &Transaction<'_>,
    asset_id: &str,
    revision_id: Option<&str>,
    actor: &str,
    kind: &str,
    idempotency_key: &str,
    request_digest: &str,
    created_at: i64,
) -> Result<String, StoreError> {
    let event_id = random_hex(EVENT_ID_BYTES)?;
    transaction.execute(
        "INSERT INTO curation_events(
            event_id, asset_id, revision_id, actor, kind, idempotency_key,
            request_digest, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            &event_id,
            asset_id,
            revision_id,
            actor,
            kind,
            idempotency_key,
            request_digest,
            created_at
        ],
    )?;
    Ok(event_id)
}

fn lifecycle_head_tx(
    transaction: &Transaction<'_>,
    revision_id: &str,
    asset_id: &str,
) -> Result<LifecycleHead, StoreError> {
    let row: Option<(i64, String, String, String, Option<String>, String)> = transaction
        .query_row(
            "SELECT sequence, promotion, availability, security, reason, actor
             FROM lifecycle_heads WHERE asset_id = ?1 AND revision_id = ?2",
            params![asset_id, revision_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .optional()?;
    let Some((sequence, promotion, availability, security, reason, actor)) = row else {
        return Ok(LifecycleHead {
            revision_id: revision_id.to_owned(),
            asset_id: asset_id.to_owned(),
            sequence: 0,
            promotion: PromotionState::Discovered,
            availability: AvailabilityState::Active,
            security: SecurityState::Unknown,
            reason: None,
            actor: None,
        });
    };
    Ok(LifecycleHead {
        revision_id: revision_id.to_owned(),
        asset_id: asset_id.to_owned(),
        sequence: to_u64(sequence, "lifecycle sequence")?,
        promotion: PromotionState::from_storage(&promotion)?,
        availability: AvailabilityState::from_storage(&availability)?,
        security: SecurityState::from_storage(&security)?,
        reason,
        actor: Some(Actor::from_storage(&actor)?),
    })
}

fn read_comment(row: &Row<'_>) -> rusqlite::Result<CommentRecord> {
    let actor: String = row.get(3)?;
    let actor = Actor::from_storage(&actor).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let author_kind: String = row.get(4)?;
    let author_kind = CommentAuthorKind::from_storage(&author_kind).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(CommentRecord {
        comment_id: row.get(0)?,
        asset_id: row.get(1)?,
        revision_id: row.get(2)?,
        actor,
        author_kind,
        body: row.get(5)?,
        evidence: row.get(6)?,
        model: row.get(7)?,
        created_at: row.get(8)?,
    })
}

fn count_table(connection: &rusqlite::Connection, table: &str) -> Result<u64, StoreError> {
    count_query(connection, &format!("SELECT COUNT(*) FROM {table}"))
}

fn count_query(connection: &rusqlite::Connection, sql: &str) -> Result<u64, StoreError> {
    let value: i64 = connection.query_row(sql, [], |row| row.get(0))?;
    to_u64(value, "count")
}

fn count_query_params<P: rusqlite::Params>(
    connection: &rusqlite::Connection,
    sql: &str,
    params: P,
) -> Result<u64, StoreError> {
    let value: i64 = connection.query_row(sql, params, |row| row.get(0))?;
    to_u64(value, "count")
}

fn to_u64(value: i64, field: &'static str) -> Result<u64, StoreError> {
    u64::try_from(value).map_err(|_| StoreError::CorruptStore(format!("negative {field}")))
}
fn to_u64_sql(value: i64, field: &'static str) -> rusqlite::Result<u64> {
    u64::try_from(value).map_err(|_| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Integer,
            format!("invalid {field}").into(),
        )
    })
}

fn to_u8(value: i64, field: &'static str) -> rusqlite::Result<u8> {
    u8::try_from(value).map_err(|_| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Integer,
            format!("invalid {field}").into(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RevisionManifest, Store};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "weave-curation-{label}-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).expect("create root");
        root
    }

    fn manifest(bytes: &[u8]) -> RevisionManifest {
        RevisionManifest::new(
            1,
            "asset-curation",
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

    fn revision(store: &mut Store) -> String {
        let bytes = b"curation fixture";
        store
            .put_revision(&manifest(bytes), bytes)
            .expect("revision")
            .revision_id
    }

    fn clean(path: &Path) {
        std::fs::remove_dir_all(path).expect("remove root");
    }

    #[test]
    fn star_and_rating_projection_are_actor_attributed_and_idempotent() {
        let path = root("star-rating");
        let mut store = Store::open(&path).expect("open");
        let revision_id = revision(&mut store);
        let first = store
            .set_star(Actor::Owner, &revision_id, true, "star-1")
            .expect("star");
        assert!(first.starred);
        assert_eq!(first.star_count, 1);
        let replay = store
            .set_star(Actor::Owner, &revision_id, true, "star-1")
            .expect("replay star");
        assert_eq!(replay.star_count, 1);
        let rating = store
            .set_rating(Actor::Owner, &revision_id, 5, "rating-1")
            .expect("rating");
        assert_eq!(rating.rating, Some(5));
        assert_eq!(rating.rating_count, 1);
        assert_eq!(rating.rating_average, Some(5.0));
        assert!(matches!(
            store.set_rating(Actor::Owner, &revision_id, 6, "rating-2"),
            Err(StoreError::InvalidCuration {
                field: "rating",
                ..
            })
        ));
        clean(&path);
    }

    #[test]
    fn comments_separate_human_and_ai_metadata() {
        let path = root("comments");
        let mut store = Store::open(&path).expect("open");
        let revision_id = revision(&mut store);
        let human = store
            .add_comment(
                Actor::Owner,
                &revision_id,
                CommentAuthorKind::Human,
                "review note".to_owned(),
                None,
                None,
                "comment-human",
            )
            .expect("human comment");
        assert_eq!(human.author_kind, CommentAuthorKind::Human);
        let ai = store
            .add_comment(
                Actor::Owner,
                &revision_id,
                CommentAuthorKind::Ai,
                "machine observation".to_owned(),
                Some("evidence-1".to_owned()),
                Some("model-1".to_owned()),
                "comment-ai",
            )
            .expect("AI comment");
        assert_eq!(ai.author_kind, CommentAuthorKind::Ai);
        assert!(matches!(
            store.add_comment(
                Actor::Owner,
                &revision_id,
                CommentAuthorKind::Ai,
                "missing metadata".to_owned(),
                None,
                None,
                "comment-ai-invalid",
            ),
            Err(StoreError::InvalidCuration {
                field: "evidence",
                ..
            })
        ));
        assert_eq!(
            store
                .curation_summary(Actor::Owner, &revision_id)
                .expect("summary")
                .comments
                .len(),
            2
        );
        clean(&path);
    }

    #[test]
    fn lifecycle_reversible_removal_and_stale_sequence_preserve_revision() {
        let path = root("lifecycle");
        let mut store = Store::open(&path).expect("open");
        let bytes = b"immutable curation fixture";
        let manifest = manifest(bytes);
        let record = store.put_revision(&manifest, bytes).expect("revision");
        let original = store
            .get_revision(&record.revision_id)
            .expect("read")
            .expect("exists");
        let removed = store
            .update_lifecycle(
                Actor::Owner,
                &record.revision_id,
                LifecycleChange {
                    promotion: None,
                    availability: Some(AvailabilityState::Removed),
                    security: None,
                    reason: Some("reversible test".to_owned()),
                    expected_sequence: 0,
                },
                "lifecycle-remove",
            )
            .expect("remove");
        assert_eq!(removed.availability, AvailabilityState::Removed);
        assert!(matches!(
            store.update_lifecycle(
                Actor::Owner,
                &record.revision_id,
                LifecycleChange {
                    promotion: None,
                    availability: Some(AvailabilityState::Active),
                    security: None,
                    reason: None,
                    expected_sequence: 0,
                },
                "lifecycle-stale",
            ),
            Err(StoreError::CurationConflict {
                expected: 0,
                actual: 1
            })
        ));
        let active = store
            .update_lifecycle(
                Actor::Owner,
                &record.revision_id,
                LifecycleChange {
                    promotion: None,
                    availability: Some(AvailabilityState::Active),
                    security: None,
                    reason: None,
                    expected_sequence: 1,
                },
                "lifecycle-active",
            )
            .expect("restore");
        assert_eq!(active.availability, AvailabilityState::Active);
        assert_eq!(
            store
                .get_revision(&record.revision_id)
                .expect("read")
                .expect("exists"),
            original
        );
        let summary = store.project_summary().expect("project summary");
        assert!(summary.projects.is_empty());
        assert!(!summary.project_model_available);
        assert!(!summary.unknown.is_empty());
        clean(&path);
    }
}
