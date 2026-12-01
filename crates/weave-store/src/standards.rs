use rusqlite::OptionalExtension;
use weave_core::standards::{
    resolve_standards, ResolvedStandards, StandardException, StandardPack, StandardRequirement,
};

use crate::{Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredStandardPack {
    pub pack: StandardPack,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredStandardException {
    pub exception: StandardException,
    pub created_at: i64,
}

impl Store {
    pub fn record_standard_pack(
        &mut self,
        pack: &StandardPack,
    ) -> Result<StoredStandardPack, StoreError> {
        validate_pack(pack)?;
        let requirements_json = serde_json::to_string(
            &pack
                .requirements
                .iter()
                .map(|requirement| {
                    serde_json::json!({
                        "id": requirement.id,
                        "text": requirement.text,
                        "severity": requirement.severity,
                        "source": requirement.source,
                    })
                })
                .collect::<Vec<_>>(),
        )?;
        let checks_json = serde_json::to_string(&pack.checks)?;
        let created_at = crate::unix_timestamp()?;
        self.connection.execute(
            "INSERT OR IGNORE INTO standard_packs(
                standard_id, revision, scope, owner, requirements_json, checks_json, deprecated, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![pack.id, pack.revision, pack.scope, pack.owner, requirements_json, checks_json, pack.deprecated, created_at],
        )?;
        Ok(StoredStandardPack {
            pack: pack.clone(),
            created_at,
        })
    }

    pub fn list_standard_packs(&self) -> Result<Vec<StoredStandardPack>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT standard_id, revision, scope, owner, requirements_json, checks_json, deprecated, created_at
             FROM standard_packs ORDER BY standard_id, revision",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, bool>(6)?,
                row.get::<_, i64>(7)?,
            ))
        })?;
        rows.map(|row| {
            let (
                id,
                revision,
                scope,
                owner,
                requirements_json,
                checks_json,
                deprecated,
                created_at,
            ) = row?;
            let requirements = parse_requirements(&requirements_json)?;
            let checks = serde_json::from_str(&checks_json)?;
            Ok(StoredStandardPack {
                pack: StandardPack {
                    id,
                    revision,
                    scope,
                    owner,
                    requirements,
                    checks,
                    deprecated,
                },
                created_at,
            })
        })
        .collect()
    }

    pub fn record_standard_exception(
        &mut self,
        exception: &StandardException,
    ) -> Result<StoredStandardException, StoreError> {
        validate_exception(exception)?;
        let weakened_json = serde_json::to_string(&exception.weakened_requirement_ids)?;
        let created_at = crate::unix_timestamp()?;
        self.connection.execute(
            "INSERT OR IGNORE INTO standard_exceptions(
                exception_id, standard_id, scope, weakened_requirement_ids_json, rationale, author, expires_at, authorized, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![exception.id, exception.standard_id, exception.scope, weakened_json, exception.rationale, exception.author, i64::try_from(exception.expires_at).map_err(|_| StoreError::SizeOutOfRange(exception.expires_at))?, exception.authorized, created_at],
        )?;
        Ok(StoredStandardException {
            exception: exception.clone(),
            created_at,
        })
    }

    pub fn list_standard_exceptions(&self) -> Result<Vec<StoredStandardException>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT exception_id, standard_id, scope, weakened_requirement_ids_json, rationale, author, expires_at, authorized, created_at
             FROM standard_exceptions ORDER BY exception_id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, bool>(7)?,
                row.get::<_, i64>(8)?,
            ))
        })?;
        rows.map(|row| {
            let (
                id,
                standard_id,
                scope,
                weakened_json,
                rationale,
                author,
                expires_at,
                authorized,
                created_at,
            ) = row?;
            Ok(StoredStandardException {
                exception: StandardException {
                    id,
                    standard_id,
                    scope,
                    weakened_requirement_ids: serde_json::from_str(&weakened_json)?,
                    rationale,
                    author,
                    expires_at: u64::try_from(expires_at).map_err(|_| {
                        StoreError::CorruptStore("negative standard exception expiry".to_owned())
                    })?,
                    authorized,
                },
                created_at,
            })
        })
        .collect()
    }

    pub fn resolve_standards(&self, now: u64) -> Result<ResolvedStandards, StoreError> {
        let packs = self
            .list_standard_packs()?
            .into_iter()
            .map(|stored| stored.pack)
            .collect::<Vec<_>>();
        let exceptions = self
            .list_standard_exceptions()?
            .into_iter()
            .map(|stored| stored.exception)
            .collect::<Vec<_>>();
        Ok(resolve_standards(&packs, &exceptions, now))
    }

    pub fn standard_pack(
        &self,
        standard_id: &str,
        revision: &str,
    ) -> Result<Option<StoredStandardPack>, StoreError> {
        let Some(row) = self.connection.query_row(
            "SELECT standard_id, revision, scope, owner, requirements_json, checks_json, deprecated, created_at
             FROM standard_packs WHERE standard_id = ?1 AND revision = ?2",
            rusqlite::params![standard_id, revision],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?, row.get::<_, String>(4)?, row.get::<_, String>(5)?, row.get::<_, bool>(6)?, row.get::<_, i64>(7)?)),
        ).optional()? else { return Ok(None); };
        Ok(Some(StoredStandardPack {
            pack: StandardPack {
                id: row.0,
                revision: row.1,
                scope: row.2,
                owner: row.3,
                requirements: parse_requirements(&row.4)?,
                checks: serde_json::from_str(&row.5)?,
                deprecated: row.6,
            },
            created_at: row.7,
        }))
    }
}

fn validate_pack(pack: &StandardPack) -> Result<(), StoreError> {
    if [
        pack.id.as_str(),
        pack.revision.as_str(),
        pack.scope.as_str(),
        pack.owner.as_str(),
    ]
    .iter()
    .any(|value| value.trim().is_empty())
    {
        return Err(StoreError::InvalidManifest {
            field: "standard_pack",
            reason: "identity and ownership fields are required",
        });
    }
    Ok(())
}

fn validate_exception(exception: &StandardException) -> Result<(), StoreError> {
    if exception.id.trim().is_empty()
        || exception.standard_id.trim().is_empty()
        || exception.scope.trim().is_empty()
        || exception.rationale.trim().is_empty()
        || exception.author.trim().is_empty()
        || exception.weakened_requirement_ids.is_empty()
    {
        return Err(StoreError::InvalidManifest {
            field: "standard_exception",
            reason: "identity, scope, rationale, author, and targets are required",
        });
    }
    Ok(())
}

fn parse_requirements(value: &str) -> Result<Vec<StandardRequirement>, StoreError> {
    let values: Vec<serde_json::Value> = serde_json::from_str(value)?;
    values
        .into_iter()
        .map(|value| {
            Ok(StandardRequirement {
                id: value
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                text: value
                    .get("text")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                severity: value
                    .get("severity")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                source: value
                    .get("source")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_and_authorized_exceptions_resolve_deterministically() {
        let root = std::env::temp_dir().join(format!("weave-standard-{}", std::process::id()));
        let mut store = Store::open(&root).expect("open store");
        store
            .record_standard_pack(&StandardPack {
                id: "WEAVE-CORE-001".into(),
                revision: "a".repeat(64),
                scope: "global".into(),
                owner: "weave".into(),
                requirements: vec![StandardRequirement {
                    id: "req-a".into(),
                    text: "must measure cost".into(),
                    severity: "mandatory".into(),
                    source: "core".into(),
                }],
                checks: vec!["check:cost".into()],
                deprecated: false,
            })
            .expect("record pack");
        store
            .record_standard_exception(&StandardException {
                id: "ex-1".into(),
                standard_id: "WEAVE-CORE-001".into(),
                scope: "global".into(),
                weakened_requirement_ids: vec!["req-a".into()],
                rationale: "migration window".into(),
                author: "owner".into(),
                expires_at: 100,
                authorized: true,
            })
            .expect("record exception");
        let resolved = store.resolve_standards(50).expect("resolve");
        assert_eq!(resolved.requirements.len(), 0);
        assert_eq!(resolved.applied_exceptions, vec!["ex-1"]);
        let root = store.root().to_owned();
        drop(store);
        std::fs::remove_dir_all(root).expect("remove store");
    }
}
