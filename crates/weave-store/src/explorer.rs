use rusqlite::{params, params_from_iter, types::Value, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::inventory::{
    ApprovedRoot, CoverageRecord, InventoryMemberKind, InventoryOutcome, SnapshotStatus,
};
use crate::{Store, StoreError};

pub const MAX_EXPLORER_TEXT: usize = 256;
pub const MAX_EXPLORER_OFFSET: usize = 1_000_000;
pub const MAX_EXPLORER_LIMIT: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplorerSort {
    Path,
    Size,
    Outcome,
}

impl Default for ExplorerSort {
    fn default() -> Self {
        Self::Path
    }
}

impl ExplorerSort {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "path" => Some(Self::Path),
            "size" => Some(Self::Size),
            "outcome" => Some(Self::Outcome),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplorerGroup {
    Outcome,
}

impl ExplorerGroup {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "outcome" => Some(Self::Outcome),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplorerQuery {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub outcome: Option<InventoryOutcome>,
    #[serde(default)]
    pub sort: ExplorerSort,
    #[serde(default)]
    pub descending: bool,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_explorer_limit")]
    pub limit: usize,
    #[serde(default)]
    pub group_by: Option<ExplorerGroup>,
}

fn default_explorer_limit() -> usize {
    50
}

impl Default for ExplorerQuery {
    fn default() -> Self {
        Self {
            text: String::new(),
            outcome: None,
            sort: ExplorerSort::Path,
            descending: false,
            offset: 0,
            limit: default_explorer_limit(),
            group_by: None,
        }
    }
}

impl ExplorerQuery {
    pub fn validate(&self) -> Result<(), StoreError> {
        if self.text.len() > MAX_EXPLORER_TEXT {
            return Err(StoreError::InvalidInventoryRequest {
                field: "text",
                reason: "text is too long",
            });
        }
        if self.limit == 0 || self.limit > MAX_EXPLORER_LIMIT {
            return Err(StoreError::InvalidInventoryRequest {
                field: "limit",
                reason: "limit must be between 1 and 100",
            });
        }
        if self.offset > MAX_EXPLORER_OFFSET {
            return Err(StoreError::InvalidInventoryRequest {
                field: "offset",
                reason: "offset is too large",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplorerItem {
    pub source_id: String,
    pub snapshot_id: String,
    pub relative_path: String,
    pub kind: InventoryMemberKind,
    pub outcome: InventoryOutcome,
    pub reason: Option<String>,
    pub byte_size: Option<u64>,
    pub raw_sha256: Option<String>,
    pub format_hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplorerGroupCount {
    pub outcome: InventoryOutcome,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplorerPage {
    pub items: Vec<ExplorerItem>,
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub groups: Vec<ExplorerGroupCount>,
    pub coverage: Vec<CoverageRecord>,
    pub status: SnapshotStatus,
    pub incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventorySnapshotSummary {
    pub snapshot_id: String,
    pub source_id: String,
    pub status: SnapshotStatus,
    pub coverage: Vec<CoverageRecord>,
    pub checkpoint: crate::InventoryCheckpoint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventorySource {
    pub source_id: String,
    pub label: String,
    pub snapshots: Vec<InventorySnapshotSummary>,
}

fn invalid_id(field: &'static str) -> StoreError {
    StoreError::InvalidInventoryRequest {
        field,
        reason: "identifier must not be empty or too long",
    }
}

fn validate_id(field: &'static str, value: &str) -> Result<(), StoreError> {
    if value.is_empty() || value.len() > 128 {
        return Err(invalid_id(field));
    }
    Ok(())
}

fn to_usize(value: i64) -> rusqlite::Result<usize> {
    usize::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, value))
}

fn to_u64(value: i64) -> rusqlite::Result<u64> {
    u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, value))
}

fn read_member(
    row: &rusqlite::Row<'_>,
    source_id: &str,
    snapshot_id: &str,
) -> rusqlite::Result<ExplorerItem> {
    let kind: String = row.get(1)?;
    let outcome: String = row.get(2)?;
    Ok(ExplorerItem {
        source_id: source_id.to_owned(),
        snapshot_id: snapshot_id.to_owned(),
        relative_path: row.get(0)?,
        kind: InventoryMemberKind::from_storage(&kind).map_err(|_| {
            rusqlite::Error::FromSqlConversionFailure(
                1,
                rusqlite::types::Type::Text,
                "invalid inventory member kind".into(),
            )
        })?,
        outcome: InventoryOutcome::from_storage(&outcome).map_err(|_| {
            rusqlite::Error::FromSqlConversionFailure(
                2,
                rusqlite::types::Type::Text,
                "invalid inventory outcome".into(),
            )
        })?,
        reason: row.get(3)?,
        byte_size: row.get::<_, Option<i64>>(4)?.map(to_u64).transpose()?,
        raw_sha256: row.get(5)?,
        format_hint: row.get(6)?,
    })
}

fn read_coverage(row: &rusqlite::Row<'_>) -> rusqlite::Result<CoverageRecord> {
    Ok(CoverageRecord {
        category: row.get(0)?,
        entries: to_u64(row.get(1)?)?,
        bytes: to_u64(row.get(2)?)?,
    })
}

impl Store {
    pub fn inventory_sources(&self) -> Result<Vec<InventorySource>, StoreError> {
        let mut roots = self
            .connection
            .prepare("SELECT source_id, label FROM source_roots ORDER BY source_id ASC")?;
        let roots = roots
            .query_map([], |row| {
                Ok(ApprovedRoot {
                    source_id: row.get(0)?,
                    label: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut sources = Vec::with_capacity(roots.len());
        for root in roots {
            let mut snapshots = self.connection.prepare(
                "SELECT snapshot_id, status FROM source_snapshots
                 WHERE source_id = ?1 ORDER BY snapshot_id ASC",
            )?;
            let snapshot_rows = snapshots
                .query_map(params![root.source_id()], |row| {
                    let snapshot_id: String = row.get(0)?;
                    let status: String = row.get(1)?;
                    Ok((snapshot_id, status))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let mut summaries = Vec::with_capacity(snapshot_rows.len());
            for (snapshot_id, status) in snapshot_rows {
                summaries.push(self.inventory_snapshot_summary_inner(
                    root.source_id(),
                    &snapshot_id,
                    &status,
                )?);
            }
            sources.push(InventorySource {
                source_id: root.source_id().to_owned(),
                label: root.label().to_owned(),
                snapshots: summaries,
            });
        }
        Ok(sources)
    }

    pub fn inventory_snapshot_summary(
        &self,
        source_id: &str,
        snapshot_id: &str,
    ) -> Result<Option<InventorySnapshotSummary>, StoreError> {
        validate_id("source_id", source_id)?;
        validate_id("snapshot_id", snapshot_id)?;
        let row: Option<String> = self
            .connection
            .query_row(
                "SELECT status FROM source_snapshots
                 WHERE source_id = ?1 AND snapshot_id = ?2",
                params![source_id, snapshot_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(status) = row else {
            return Ok(None);
        };
        Ok(Some(self.inventory_snapshot_summary_inner(
            source_id,
            snapshot_id,
            &status,
        )?))
    }

    fn inventory_snapshot_summary_inner(
        &self,
        source_id: &str,
        snapshot_id: &str,
        status: &str,
    ) -> Result<InventorySnapshotSummary, StoreError> {
        let status = SnapshotStatus::from_storage(status)?;
        let mut coverage_statement = self.connection.prepare(
            "SELECT category, entries, bytes FROM coverage_records
             WHERE snapshot_id = ?1 ORDER BY category ASC",
        )?;
        let coverage = coverage_statement
            .query_map(params![snapshot_id], read_coverage)?
            .collect::<Result<Vec<_>, _>>()?;
        let (cursor, complete): (Option<String>, i64) = self.connection.query_row(
            "SELECT cursor, complete FROM inventory_checkpoints WHERE snapshot_id = ?1",
            params![snapshot_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(InventorySnapshotSummary {
            snapshot_id: snapshot_id.to_owned(),
            source_id: source_id.to_owned(),
            status,
            coverage,
            checkpoint: crate::InventoryCheckpoint {
                snapshot_id: snapshot_id.to_owned(),
                cursor,
                complete: complete != 0,
            },
        })
    }

    pub fn inventory_member(
        &self,
        source_id: &str,
        snapshot_id: &str,
        relative_path: &str,
    ) -> Result<Option<ExplorerItem>, StoreError> {
        validate_id("source_id", source_id)?;
        validate_id("snapshot_id", snapshot_id)?;
        if relative_path.is_empty() || relative_path.len() > 512 {
            return Err(StoreError::InvalidInventoryRequest {
                field: "relative_path",
                reason: "relative path must not be empty or too long",
            });
        }
        let exists: Option<String> = self
            .connection
            .query_row(
                "SELECT source_id FROM source_snapshots
                 WHERE source_id = ?1 AND snapshot_id = ?2",
                params![source_id, snapshot_id],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Ok(None);
        }
        self.connection
            .query_row(
                "SELECT relative_path, kind, outcome, reason, byte_size, raw_sha256, format_hint
                 FROM source_members WHERE snapshot_id = ?1 AND relative_path = ?2",
                params![snapshot_id, relative_path],
                |row| read_member(row, source_id, snapshot_id),
            )
            .optional()
            .map_err(StoreError::from)
    }

    pub fn query_inventory(
        &self,
        source_id: &str,
        snapshot_id: &str,
        query: &ExplorerQuery,
    ) -> Result<Option<ExplorerPage>, StoreError> {
        validate_id("source_id", source_id)?;
        validate_id("snapshot_id", snapshot_id)?;
        query.validate()?;
        let Some(status_name) = self
            .connection
            .query_row(
                "SELECT status FROM source_snapshots
                 WHERE source_id = ?1 AND snapshot_id = ?2",
                params![source_id, snapshot_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        else {
            return Ok(None);
        };
        let status = SnapshotStatus::from_storage(&status_name)?;
        let mut conditions = vec!["snapshot_id = ?".to_owned()];
        let mut values = vec![Value::Text(snapshot_id.to_owned())];
        if !query.text.is_empty() {
            conditions.push("instr(lower(relative_path), lower(?)) > 0".to_owned());
            values.push(Value::Text(query.text.clone()));
        }
        if let Some(outcome) = query.outcome {
            conditions.push("outcome = ?".to_owned());
            values.push(Value::Text(outcome.storage_name().to_owned()));
        }
        let where_sql = conditions.join(" AND ");
        let count_sql = format!("SELECT COUNT(*) FROM source_members WHERE {where_sql}");
        let total = to_usize(self.connection.query_row(
            &count_sql,
            params_from_iter(values.iter()),
            |row| row.get(0),
        )?)?;

        let direction = if query.descending { "DESC" } else { "ASC" };
        let order_sql = match query.sort {
            ExplorerSort::Path => format!("relative_path {direction}"),
            ExplorerSort::Size => {
                format!("byte_size IS NULL ASC, byte_size {direction}")
            }
            ExplorerSort::Outcome => format!("outcome {direction}"),
        };
        let mut item_values = values.clone();
        item_values.push(Value::Integer(
            i64::try_from(query.limit).expect("validated explorer limit fits i64"),
        ));
        item_values.push(Value::Integer(
            i64::try_from(query.offset).expect("validated explorer offset fits i64"),
        ));
        let item_sql = format!(
            "SELECT relative_path, kind, outcome, reason, byte_size, raw_sha256, format_hint
             FROM source_members WHERE {where_sql}
             ORDER BY {order_sql}, relative_path ASC LIMIT ? OFFSET ?"
        );
        let mut statement = self.connection.prepare(&item_sql)?;
        let items = statement
            .query_map(params_from_iter(item_values.iter()), |row| {
                read_member(row, source_id, snapshot_id)
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let groups = if query.group_by.is_some() {
            let group_sql = format!(
                "SELECT outcome, COUNT(*) FROM source_members WHERE {where_sql}
                 GROUP BY outcome ORDER BY outcome ASC"
            );
            let mut statement = self.connection.prepare(&group_sql)?;
            let groups = statement
                .query_map(params_from_iter(values.iter()), |row| {
                    let outcome: String = row.get(0)?;
                    Ok(ExplorerGroupCount {
                        outcome: InventoryOutcome::from_storage(&outcome).map_err(|_| {
                            rusqlite::Error::FromSqlConversionFailure(
                                0,
                                rusqlite::types::Type::Text,
                                "invalid inventory outcome".into(),
                            )
                        })?,
                        count: to_usize(row.get(1)?)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            groups
        } else {
            Vec::new()
        };
        let mut coverage_statement = self.connection.prepare(
            "SELECT category, entries, bytes FROM coverage_records
             WHERE snapshot_id = ?1 ORDER BY category ASC",
        )?;
        let coverage = coverage_statement
            .query_map(params![snapshot_id], read_coverage)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(ExplorerPage {
            items,
            total,
            offset: query.offset,
            limit: query.limit,
            groups,
            coverage,
            incomplete: status != SnapshotStatus::Complete,
            status,
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::{InventoryRequest, Store};

    static TEST_ID: AtomicU64 = AtomicU64::new(0);

    fn root(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "weave-explorer-{label}-{}-{}",
            std::process::id(),
            TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create test root");
        path
    }

    fn remove(path: &Path) {
        fs::remove_dir_all(path).expect("remove test root");
    }

    #[test]
    fn query_validation_applies_bounded_defaults() {
        let query = ExplorerQuery::default();
        assert_eq!(query.limit, 50);
        assert!(query.validate().is_ok());
        assert!(ExplorerQuery {
            limit: 101,
            ..query.clone()
        }
        .validate()
        .is_err());
        assert!(ExplorerQuery {
            text: "x".repeat(MAX_EXPLORER_TEXT + 1),
            ..query.clone()
        }
        .validate()
        .is_err());
    }

    #[test]
    fn query_filter_sort_group_and_pagination_are_deterministic() {
        let store_root = root("store");
        let source_root = root("source");
        fs::write(source_root.join("z.rs"), b"1234").expect("write z");
        fs::write(source_root.join("a.rs"), b"12").expect("write a");
        fs::write(source_root.join("b.txt"), b"12").expect("write b");
        let mut store = Store::open(&store_root).expect("open store");
        let source = store
            .register_approved_root(&source_root, "fixture")
            .expect("register source");
        let snapshot = store
            .inventory(InventoryRequest::new(source.source_id()))
            .expect("inventory source");
        let page = store
            .query_inventory(
                source.source_id(),
                snapshot.id(),
                &ExplorerQuery {
                    sort: ExplorerSort::Size,
                    descending: true,
                    limit: 2,
                    group_by: Some(ExplorerGroup::Outcome),
                    ..ExplorerQuery::default()
                },
            )
            .expect("query")
            .expect("snapshot");
        assert_eq!(page.total, 3);
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].relative_path, "z.rs");
        assert_eq!(page.items[1].relative_path, "a.rs");
        assert_eq!(page.groups[0].count, 3);
        let filtered = store
            .query_inventory(
                source.source_id(),
                snapshot.id(),
                &ExplorerQuery {
                    text: "txt".to_owned(),
                    ..ExplorerQuery::default()
                },
            )
            .expect("filtered query")
            .expect("snapshot");
        assert_eq!(filtered.total, 1);
        assert_eq!(filtered.items[0].relative_path, "b.txt");
        remove(&store_root);
        remove(&source_root);
    }
}
