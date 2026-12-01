use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::{random_hex, Actor, Store, StoreError};
use weave_core::jobs::{self, Event as JobEvent, JobMode, JobState};

const OPERATION_ID_BYTES: usize = 16;
const MAX_IDEMPOTENCY_KEY: usize = 256;
const MAX_CHECKPOINT: usize = 4096;
const MAX_REFERENCE: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationKind {
    Harvest,
    Find,
    Assess,
    Reconcile,
    Plan,
    Apply,
    Verify,
    Rollback,
}

impl OperationKind {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Harvest => "harvest",
            Self::Find => "find",
            Self::Assess => "assess",
            Self::Reconcile => "reconcile",
            Self::Plan => "plan",
            Self::Apply => "apply",
            Self::Verify => "verify",
            Self::Rollback => "rollback",
        }
    }

    fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "harvest" => Ok(Self::Harvest),
            "find" => Ok(Self::Find),
            "assess" => Ok(Self::Assess),
            "reconcile" => Ok(Self::Reconcile),
            "plan" => Ok(Self::Plan),
            "apply" => Ok(Self::Apply),
            "verify" => Ok(Self::Verify),
            "rollback" => Ok(Self::Rollback),
            _ => Err(StoreError::CorruptStore(format!(
                "unknown operation kind {value}"
            ))),
        }
    }

    fn job_mode(self) -> JobMode {
        if self == Self::Apply {
            JobMode::Apply
        } else {
            JobMode::ReadOnly
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationState {
    Queued,
    Running,
    AwaitingApproval,
    Verifying,
    Succeeded,
    Failed,
    Cancelled,
}

impl OperationState {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::AwaitingApproval => "awaiting_approval",
            Self::Verifying => "verifying",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    fn from_storage(value: &str) -> Result<Self, StoreError> {
        match value {
            "queued" => Ok(Self::Queued),
            "running" => Ok(Self::Running),
            "awaiting_approval" => Ok(Self::AwaitingApproval),
            "verifying" => Ok(Self::Verifying),
            "succeeded" => Ok(Self::Succeeded),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(StoreError::CorruptStore(format!(
                "unknown operation state {value}"
            ))),
        }
    }

    fn job_state(self) -> JobState {
        match self {
            Self::Queued => JobState::Queued,
            Self::Running => JobState::Running,
            Self::AwaitingApproval => JobState::AwaitingApproval,
            Self::Verifying => JobState::Verifying,
            Self::Succeeded => JobState::Succeeded,
            Self::Failed => JobState::Failed,
            Self::Cancelled => JobState::Cancelled,
        }
    }

    fn from_job_state(value: JobState) -> Self {
        match value {
            JobState::Queued => Self::Queued,
            JobState::Running => Self::Running,
            JobState::AwaitingApproval => Self::AwaitingApproval,
            JobState::Verifying => Self::Verifying,
            JobState::Succeeded => Self::Succeeded,
            JobState::Failed => Self::Failed,
            JobState::Cancelled => Self::Cancelled,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationEvent {
    Created,
    Start,
    RequestApproval,
    Approve {
        scope_matches: bool,
        inputs_fresh: bool,
    },
    BeginVerification,
    Complete {
        checks_passed: bool,
    },
    Fail,
    Cancel,
    Resume,
    Checkpoint {
        progress: u8,
        checkpoint: Option<String>,
    },
    References {
        verification_ref: Option<String>,
        rollback_ref: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationRecord {
    pub operation_id: String,
    pub actor: Actor,
    pub kind: OperationKind,
    pub state: OperationState,
    pub idempotency_key: String,
    pub progress: u8,
    pub checkpoint: Option<String>,
    pub verification_ref: Option<String>,
    pub rollback_ref: Option<String>,
    pub cancellation_requested: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationEventRecord {
    pub sequence: i64,
    pub operation_id: String,
    pub actor: Actor,
    pub event: OperationEvent,
    pub from_state: OperationState,
    pub to_state: OperationState,
    pub progress: u8,
    pub checkpoint: Option<String>,
    pub verification_ref: Option<String>,
    pub rollback_ref: Option<String>,
    pub created_at: i64,
}

impl Store {
    pub fn create_operation(
        &mut self,
        actor: Actor,
        kind: OperationKind,
        idempotency_key: &str,
        now: i64,
    ) -> Result<OperationRecord, StoreError> {
        if idempotency_key.trim().is_empty()
            || idempotency_key.len() > MAX_IDEMPOTENCY_KEY
            || idempotency_key.contains('\0')
        {
            return Err(StoreError::InvalidOperation {
                field: "idempotency_key",
                reason: "must be non-empty and bounded",
            });
        }
        let transaction = self.connection.transaction()?;
        let existing: Option<(String, String, String, String, String, i64, Option<String>, Option<String>, Option<String>, i64, i64, i64)> = transaction
            .query_row(
                "SELECT operation_id, actor, kind, state, idempotency_key, progress, checkpoint,
                        verification_ref, rollback_ref, cancellation_requested, created_at, updated_at
                 FROM operations WHERE actor = ?1 AND idempotency_key = ?2",
                params![actor.storage_name(), idempotency_key],
                read_operation_row,
            )
            .optional()?;
        if let Some(values) = existing {
            let existing = record_from_values(values)?;
            if existing.kind != kind {
                return Err(StoreError::OperationIdempotencyConflict);
            }
            transaction.commit()?;
            return Ok(existing);
        }

        let operation_id = random_hex(OPERATION_ID_BYTES)?;
        transaction.execute(
            "INSERT INTO operations(
                operation_id, actor, kind, state, idempotency_key, progress, checkpoint,
                verification_ref, rollback_ref, cancellation_requested, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, 0, NULL, NULL, NULL, 0, ?6, ?6)",
            params![
                operation_id,
                actor.storage_name(),
                kind.storage_name(),
                OperationState::Queued.storage_name(),
                idempotency_key,
                now,
            ],
        )?;
        insert_event(
            &transaction,
            &operation_id,
            actor,
            &OperationEvent::Created,
            OperationState::Queued,
            OperationState::Queued,
            0,
            None,
            None,
            None,
            now,
        )?;
        transaction.commit()?;
        Ok(OperationRecord {
            operation_id,
            actor,
            kind,
            state: OperationState::Queued,
            idempotency_key: idempotency_key.to_owned(),
            progress: 0,
            checkpoint: None,
            verification_ref: None,
            rollback_ref: None,
            cancellation_requested: false,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn get_operation(&self, operation_id: &str) -> Result<Option<OperationRecord>, StoreError> {
        let values = self
            .connection
            .query_row(
                "SELECT operation_id, actor, kind, state, idempotency_key, progress, checkpoint,
                        verification_ref, rollback_ref, cancellation_requested, created_at, updated_at
                 FROM operations WHERE operation_id = ?1",
                params![operation_id],
                read_operation_row,
            )
            .optional()?;
        values.map(record_from_values).transpose()
    }

    pub fn transition_operation(
        &mut self,
        actor: Actor,
        operation_id: &str,
        event: OperationEvent,
        now: i64,
    ) -> Result<OperationRecord, StoreError> {
        let transaction = self.connection.transaction()?;
        let values = transaction
            .query_row(
                "SELECT operation_id, actor, kind, state, idempotency_key, progress, checkpoint,
                        verification_ref, rollback_ref, cancellation_requested, created_at, updated_at
                 FROM operations WHERE operation_id = ?1",
                params![operation_id],
                read_operation_row,
            )
            .optional()?
            .ok_or_else(|| StoreError::OperationNotFound(operation_id.to_owned()))?;
        let current = record_from_values(values)?;
        if current.actor != actor {
            return Err(StoreError::AuthRequired);
        }
        let mut next_state = current.state;
        let mut progress = current.progress;
        let mut checkpoint = current.checkpoint.clone();
        let mut verification_ref = current.verification_ref.clone();
        let mut rollback_ref = current.rollback_ref.clone();
        let mut cancellation_requested = current.cancellation_requested;

        if matches!(
            current.state,
            OperationState::Succeeded | OperationState::Failed | OperationState::Cancelled
        ) && matches!(
            &event,
            OperationEvent::Checkpoint { .. } | OperationEvent::References { .. }
        ) {
            return Err(StoreError::InvalidOperationTransition(
                "terminal operation cannot be updated".to_owned(),
            ));
        }
        match &event {
            OperationEvent::Checkpoint {
                progress: next_progress,
                checkpoint: next_checkpoint,
            } => {
                validate_progress(*next_progress)?;
                validate_checkpoint(next_checkpoint.as_deref())?;
                progress = *next_progress;
                checkpoint = next_checkpoint.clone();
            }
            OperationEvent::References {
                verification_ref: next_verification,
                rollback_ref: next_rollback,
            } => {
                validate_reference(next_verification.as_deref(), "verification_ref")?;
                validate_reference(next_rollback.as_deref(), "rollback_ref")?;
                verification_ref = next_verification.clone();
                rollback_ref = next_rollback.clone();
            }
            OperationEvent::Resume => {
                if matches!(current.state, OperationState::Succeeded) {
                    return Err(StoreError::InvalidOperationTransition(
                        "succeeded operation cannot resume".to_owned(),
                    ));
                }
                if matches!(
                    current.state,
                    OperationState::Failed | OperationState::Cancelled
                ) {
                    next_state = OperationState::Queued;
                }
            }
            OperationEvent::Created => {
                return Err(StoreError::InvalidOperationTransition(
                    "created event is only valid at operation creation".to_owned(),
                ));
            }
            _ => {
                let job_event = match &event {
                    OperationEvent::Start => JobEvent::Start,
                    OperationEvent::RequestApproval => JobEvent::RequestApproval,
                    OperationEvent::Approve {
                        scope_matches,
                        inputs_fresh,
                    } => JobEvent::Approve {
                        scope_matches: *scope_matches,
                        inputs_fresh: *inputs_fresh,
                    },
                    OperationEvent::BeginVerification => JobEvent::BeginVerification,
                    OperationEvent::Complete { checks_passed } => JobEvent::Complete {
                        checks_passed: *checks_passed,
                    },
                    OperationEvent::Fail => JobEvent::Fail,
                    OperationEvent::Cancel => JobEvent::Cancel,
                    _ => unreachable!(),
                };
                let next = jobs::transition(
                    current.state.job_state(),
                    current.kind.job_mode(),
                    job_event,
                )
                .map_err(|error| StoreError::InvalidOperationTransition(format!("{error:?}")))?;
                next_state = OperationState::from_job_state(next);
            }
        }

        if matches!(&event, OperationEvent::Cancel) {
            cancellation_requested = true;
        } else if matches!(&event, OperationEvent::Resume) {
            cancellation_requested = false;
        }
        transaction.execute(
            "UPDATE operations SET state = ?1, progress = ?2, checkpoint = ?3,
                verification_ref = ?4, rollback_ref = ?5, cancellation_requested = ?6,
                updated_at = ?7 WHERE operation_id = ?8",
            params![
                next_state.storage_name(),
                i64::from(progress),
                checkpoint,
                verification_ref,
                rollback_ref,
                if cancellation_requested { 1 } else { 0 },
                now,
                operation_id,
            ],
        )?;
        insert_event(
            &transaction,
            operation_id,
            actor,
            &event,
            current.state,
            next_state,
            progress,
            checkpoint.clone(),
            verification_ref.clone(),
            rollback_ref.clone(),
            now,
        )?;
        transaction.commit()?;
        Ok(OperationRecord {
            operation_id: current.operation_id,
            actor: current.actor,
            kind: current.kind,
            state: next_state,
            idempotency_key: current.idempotency_key,
            progress,
            checkpoint,
            verification_ref,
            rollback_ref,
            cancellation_requested,
            created_at: current.created_at,
            updated_at: now,
        })
    }

    pub fn checkpoint_operation(
        &mut self,
        actor: Actor,
        operation_id: &str,
        progress: u8,
        checkpoint: Option<String>,
        now: i64,
    ) -> Result<OperationRecord, StoreError> {
        self.transition_operation(
            actor,
            operation_id,
            OperationEvent::Checkpoint {
                progress,
                checkpoint,
            },
            now,
        )
    }

    pub fn cancel_operation(
        &mut self,
        actor: Actor,
        operation_id: &str,
        now: i64,
    ) -> Result<OperationRecord, StoreError> {
        self.transition_operation(actor, operation_id, OperationEvent::Cancel, now)
    }

    pub fn resume_operation(
        &mut self,
        actor: Actor,
        operation_id: &str,
        now: i64,
    ) -> Result<OperationRecord, StoreError> {
        self.transition_operation(actor, operation_id, OperationEvent::Resume, now)
    }

    pub fn record_operation_references(
        &mut self,
        actor: Actor,
        operation_id: &str,
        verification_ref: Option<String>,
        rollback_ref: Option<String>,
        now: i64,
    ) -> Result<OperationRecord, StoreError> {
        self.transition_operation(
            actor,
            operation_id,
            OperationEvent::References {
                verification_ref,
                rollback_ref,
            },
            now,
        )
    }

    pub fn recover_operations(&self) -> Result<Vec<OperationRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT operation_id, actor, kind, state, idempotency_key, progress, checkpoint,
                    verification_ref, rollback_ref, cancellation_requested, created_at, updated_at
             FROM operations WHERE state NOT IN ('succeeded', 'failed', 'cancelled')
             ORDER BY created_at, operation_id",
        )?;
        let rows = statement.query_map([], read_operation_row)?;
        rows.map(|row| row.map_err(StoreError::from).and_then(record_from_values))
            .collect()
    }
    pub fn operation_events(
        &self,

        operation_id: &str,
    ) -> Result<Vec<OperationEventRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT sequence, operation_id, actor, event_json, from_state, to_state,
                    progress, checkpoint, verification_ref, rollback_ref, created_at
             FROM operation_events WHERE operation_id = ?1 ORDER BY sequence",
        )?;
        let rows = statement.query_map(params![operation_id], |row| {
            let sequence = row.get(0)?;
            let operation_id = row.get(1)?;
            let actor = row.get::<_, String>(2)?;
            let event_json = row.get::<_, String>(3)?;
            let from_state = row.get::<_, String>(4)?;
            let to_state = row.get::<_, String>(5)?;
            let progress = row.get::<_, i64>(6)?;
            let checkpoint = row.get(7)?;
            let verification_ref = row.get(8)?;
            let rollback_ref = row.get(9)?;
            let created_at = row.get(10)?;
            Ok((
                sequence,
                operation_id,
                actor,
                event_json,
                from_state,
                to_state,
                progress,
                checkpoint,
                verification_ref,
                rollback_ref,
                created_at,
            ))
        })?;
        rows.map(|row| {
            let (
                sequence,
                operation_id,
                actor,
                event_json,
                from_state,
                to_state,
                progress,
                checkpoint,
                verification_ref,
                rollback_ref,
                created_at,
            ) = row.map_err(StoreError::from)?;
            let progress = u8::try_from(progress).map_err(|_| {
                StoreError::CorruptStore("operation progress is invalid".to_owned())
            })?;
            Ok(OperationEventRecord {
                sequence,
                operation_id,
                actor: Actor::from_storage(&actor)?,
                event: serde_json::from_str(&event_json)?,
                from_state: OperationState::from_storage(&from_state)?,
                to_state: OperationState::from_storage(&to_state)?,
                progress,
                checkpoint,
                verification_ref,
                rollback_ref,
                created_at,
            })
        })
        .collect()
    }
}

fn read_operation_row(
    row: &Row<'_>,
) -> rusqlite::Result<(
    String,
    String,
    String,
    String,
    String,
    i64,
    Option<String>,
    Option<String>,
    Option<String>,
    i64,
    i64,
    i64,
)> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
    ))
}

fn record_from_values(
    values: (
        String,
        String,
        String,
        String,
        String,
        i64,
        Option<String>,
        Option<String>,
        Option<String>,
        i64,
        i64,
        i64,
    ),
) -> Result<OperationRecord, StoreError> {
    let (
        operation_id,
        actor,
        kind,
        state,
        idempotency_key,
        progress,
        checkpoint,
        verification_ref,
        rollback_ref,
        cancellation_requested,
        created_at,
        updated_at,
    ) = values;
    let progress = u8::try_from(progress)
        .map_err(|_| StoreError::CorruptStore("operation progress is invalid".to_owned()))?;
    Ok(OperationRecord {
        operation_id,
        actor: Actor::from_storage(&actor)?,
        kind: OperationKind::from_storage(&kind)?,
        state: OperationState::from_storage(&state)?,
        idempotency_key,
        progress,
        checkpoint,
        verification_ref,
        rollback_ref,
        cancellation_requested: cancellation_requested != 0,
        created_at,
        updated_at,
    })
}

fn insert_event(
    transaction: &rusqlite::Transaction<'_>,
    operation_id: &str,
    actor: Actor,
    event: &OperationEvent,
    from_state: OperationState,
    to_state: OperationState,
    progress: u8,
    checkpoint: Option<String>,
    verification_ref: Option<String>,
    rollback_ref: Option<String>,
    now: i64,
) -> Result<(), StoreError> {
    let event_json = serde_json::to_string(event)?;
    transaction.execute(
        "INSERT INTO operation_events(
            operation_id, actor, event_json, from_state, to_state, progress,
            checkpoint, verification_ref, rollback_ref, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            operation_id,
            actor.storage_name(),
            event_json,
            from_state.storage_name(),
            to_state.storage_name(),
            i64::from(progress),
            checkpoint,
            verification_ref,
            rollback_ref,
            now,
        ],
    )?;
    Ok(())
}

fn validate_progress(progress: u8) -> Result<(), StoreError> {
    if progress <= 100 {
        Ok(())
    } else {
        Err(StoreError::InvalidOperation {
            field: "progress",
            reason: "must be between 0 and 100",
        })
    }
}

fn validate_checkpoint(checkpoint: Option<&str>) -> Result<(), StoreError> {
    if checkpoint.is_some_and(|value| value.len() > MAX_CHECKPOINT || value.contains('\0')) {
        Err(StoreError::InvalidOperation {
            field: "checkpoint",
            reason: "must be bounded",
        })
    } else {
        Ok(())
    }
}

fn validate_reference(reference: Option<&str>, field: &'static str) -> Result<(), StoreError> {
    if reference.is_some_and(|value| value.len() > MAX_REFERENCE || value.contains('\0')) {
        Err(StoreError::InvalidOperation {
            field,
            reason: "must be bounded",
        })
    } else {
        Ok(())
    }
}
