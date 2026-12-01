//! Pure standard-pack resolution and requirement drift reporting.
//!
//! Resolution is deterministic. Deprecated packs are ignored. Active packs are
//! ordered by scope from global to ecosystem to project, then by scope, ID, and
//! revision. A child can add requirements, but an inherited requirement stays
//! effective unless a complete, authorized, unexpired exception names its
//! source pack and requirement ID at an applicable scope. Requirements are
//! returned by ID, so neither input order nor popularity can affect the result.

use std::collections::{BTreeMap, BTreeSet};

/// Requirement severity is kept as caller-provided policy data.
pub type RequirementSeverity = String;

/// Requirement source is kept as caller-provided provenance data.
pub type RequirementSource = String;

/// A check reference carried by a standard pack.
pub type StandardCheck = String;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandardRequirement {
    pub id: String,
    pub text: String,
    pub severity: RequirementSeverity,
    pub source: RequirementSource,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandardPack {
    pub id: String,
    pub revision: String,
    pub scope: String,
    pub owner: String,
    pub requirements: Vec<StandardRequirement>,
    pub checks: Vec<StandardCheck>,
    pub deprecated: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandardException {
    pub id: String,
    pub standard_id: String,
    pub scope: String,
    pub weakened_requirement_ids: Vec<String>,
    pub rationale: String,
    pub author: String,
    pub expires_at: u64,
    pub authorized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandardConflict {
    pub requirement_id: String,
    pub retained_text: String,
    pub conflicting_text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolvedStandards {
    pub requirements: Vec<StandardRequirement>,
    pub checks: Vec<StandardCheck>,
    /// Active pack revisions in deterministic lexical order.
    pub pack_revisions: Vec<String>,
    /// Revision of the most specific active pack, or empty when none apply.
    pub revision: String,
    pub applied_exceptions: Vec<String>,
    pub conflicts: Vec<StandardConflict>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequirementChange {
    pub id: String,
    pub pinned_text: String,
    pub current_text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandardDrift {
    pub pinned_revision: String,
    pub current_revision: String,
    pub revision_changed: bool,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<RequirementChange>,
}

impl ResolvedStandards {
    pub fn current_revision(&self) -> &str {
        &self.revision
    }

    pub fn requirement(&self, id: &str) -> Option<&StandardRequirement> {
        self.requirements
            .iter()
            .find(|requirement| requirement.id == id)
    }
}

impl StandardDrift {
    pub fn has_drift(&self) -> bool {
        self.revision_changed
            || !self.added.is_empty()
            || !self.removed.is_empty()
            || !self.changed.is_empty()
    }

    pub fn changed_ids(&self) -> Vec<String> {
        self.changed
            .iter()
            .map(|change| change.id.clone())
            .collect()
    }
}

impl StandardPack {
    pub fn drift_against(&self, current: &ResolvedStandards) -> StandardDrift {
        detect_drift(&self.revision, &self.requirements, current)
    }
}

#[derive(Debug, Clone)]
struct EffectiveRequirement {
    requirement: StandardRequirement,
    pack_id: String,
}

/// Resolve active packs and scoped exceptions at an explicit evaluation time.
///
/// Bare scopes follow `global` → `ecosystem` → `project`. A scoped name such
/// as `project/example` is a child of its slash-separated prefix. Unknown
/// scopes sort after known scopes and only match themselves, except that a
/// known ancestor still inherits into them. Exception validity requires all
/// identity, scope, target, rationale, author, authorization, and expiry data.
pub fn resolve_standards(
    packs: &[StandardPack],
    exceptions: &[StandardException],
    now: u64,
) -> ResolvedStandards {
    let mut ordered_packs: Vec<&StandardPack> =
        packs.iter().filter(|pack| !pack.deprecated).collect();
    ordered_packs.sort_by(|left, right| {
        scope_order(&left.scope)
            .cmp(&scope_order(&right.scope))
            .then_with(|| left.id.cmp(&right.id))
            .then_with(|| left.revision.cmp(&right.revision))
            .then_with(|| left.owner.cmp(&right.owner))
    });

    let mut ordered_exceptions: Vec<&StandardException> = exceptions.iter().collect();
    ordered_exceptions.sort_by(|left, right| {
        left.id
            .cmp(&right.id)
            .then_with(|| left.standard_id.cmp(&right.standard_id))
            .then_with(|| left.scope.cmp(&right.scope))
            .then_with(|| left.expires_at.cmp(&right.expires_at))
            .then_with(|| left.authorized.cmp(&right.authorized))
    });

    let mut effective = BTreeMap::<String, EffectiveRequirement>::new();
    let mut applied_exceptions = BTreeSet::new();
    let mut conflicts = Vec::new();

    for pack in &ordered_packs {
        let valid_exceptions: Vec<&StandardException> = ordered_exceptions
            .iter()
            .copied()
            .filter(|exception| {
                exception_is_complete(exception)
                    && exception.expires_at > now
                    && scope_applies(&exception.scope, &pack.scope)
            })
            .collect();

        let mut removed_ids = BTreeSet::new();
        for (requirement_id, existing) in &effective {
            for exception in &valid_exceptions {
                if exception.standard_id == existing.pack_id
                    && exception
                        .weakened_requirement_ids
                        .iter()
                        .any(|id| id == requirement_id)
                {
                    removed_ids.insert(requirement_id.clone());
                    applied_exceptions.insert(exception.id.clone());
                }
            }
        }
        for requirement_id in removed_ids {
            effective.remove(&requirement_id);
        }

        for requirement in &pack.requirements {
            if requirement.id.is_empty() {
                continue;
            }

            let mut weakened_by_current_pack = false;
            for exception in &valid_exceptions {
                if exception.standard_id == pack.id
                    && exception
                        .weakened_requirement_ids
                        .iter()
                        .any(|id| id == &requirement.id)
                {
                    weakened_by_current_pack = true;
                    applied_exceptions.insert(exception.id.clone());
                }
            }
            if weakened_by_current_pack {
                continue;
            }

            if let Some(existing) = effective.get(&requirement.id) {
                if existing.requirement.text != requirement.text {
                    conflicts.push(StandardConflict {
                        requirement_id: requirement.id.clone(),
                        retained_text: existing.requirement.text.clone(),
                        conflicting_text: requirement.text.clone(),
                    });
                }
                continue;
            }

            effective.insert(
                requirement.id.clone(),
                EffectiveRequirement {
                    requirement: requirement.clone(),
                    pack_id: pack.id.clone(),
                },
            );
        }
    }

    let requirements = effective
        .into_values()
        .map(|entry| entry.requirement)
        .collect();

    let checks = ordered_packs
        .iter()
        .flat_map(|pack| pack.checks.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let pack_revisions = ordered_packs
        .iter()
        .map(|pack| pack.revision.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let revision = ordered_packs
        .last()
        .map(|pack| pack.revision.clone())
        .unwrap_or_default();

    conflicts.sort_by(|left, right| {
        left.requirement_id
            .cmp(&right.requirement_id)
            .then_with(|| left.retained_text.cmp(&right.retained_text))
            .then_with(|| left.conflicting_text.cmp(&right.conflicting_text))
    });

    ResolvedStandards {
        requirements,
        checks,
        pack_revisions,
        revision,
        applied_exceptions: applied_exceptions.into_iter().collect(),
        conflicts,
    }
}

/// Compare one pinned pack against current resolved requirements.
///
/// Only requirement IDs and text participate in requirement drift. Severity and
/// source remain provenance data and do not create false drift. Revision drift
/// is reported separately.
pub fn compare_drift(pinned: &StandardPack, current: &ResolvedStandards) -> StandardDrift {
    detect_drift(&pinned.revision, &pinned.requirements, current)
}

/// Compare a pinned revision and requirements against a current resolution.
pub fn detect_drift(
    pinned_revision: &str,
    pinned_requirements: &[StandardRequirement],
    current: &ResolvedStandards,
) -> StandardDrift {
    let pinned_by_id = requirements_by_id(pinned_requirements);
    let current_by_id = requirements_by_id(&current.requirements);
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();

    for (id, pinned_requirement) in &pinned_by_id {
        match current_by_id.get(id) {
            Some(current_requirement) if current_requirement.text != pinned_requirement.text => {
                changed.push(RequirementChange {
                    id: (*id).to_owned(),
                    pinned_text: pinned_requirement.text.clone(),
                    current_text: current_requirement.text.clone(),
                });
            }
            Some(_) => {}
            None => removed.push((*id).to_owned()),
        }
    }
    for id in current_by_id.keys() {
        if !pinned_by_id.contains_key(id) {
            added.push((*id).to_owned());
        }
    }

    StandardDrift {
        pinned_revision: pinned_revision.to_owned(),
        current_revision: current.revision.clone(),
        revision_changed: pinned_revision != current.revision,
        added,
        removed,
        changed,
    }
}

fn requirements_by_id<'a>(
    requirements: &'a [StandardRequirement],
) -> BTreeMap<&'a str, &'a StandardRequirement> {
    let mut by_id = BTreeMap::new();
    for requirement in requirements {
        if !requirement.id.is_empty() {
            by_id.entry(requirement.id.as_str()).or_insert(requirement);
        }
    }
    by_id
}

fn exception_is_complete(exception: &StandardException) -> bool {
    !exception.id.trim().is_empty()
        && !exception.standard_id.trim().is_empty()
        && !exception.scope.trim().is_empty()
        && !exception.rationale.trim().is_empty()
        && !exception.author.trim().is_empty()
        && !exception.weakened_requirement_ids.is_empty()
        && exception
            .weakened_requirement_ids
            .iter()
            .all(|id| !id.trim().is_empty())
        && exception.authorized
}

fn scope_order(scope: &str) -> (u8, usize, String) {
    let normalized = normalize_scope(scope);
    let parts = scope_parts(&normalized);
    (scope_level(&parts), parts.len(), normalized)
}

fn scope_applies(parent: &str, child: &str) -> bool {
    let parent = normalize_scope(parent);
    let child = normalize_scope(child);
    if parent == child {
        return true;
    }

    let parent_parts = scope_parts(&parent);
    let child_parts = scope_parts(&child);
    if parent_parts.is_empty() || child_parts.is_empty() {
        return false;
    }
    if parent_parts.len() == 1 {
        match parent_parts[0] {
            "global" => true,
            "ecosystem" => scope_level(&child_parts) >= 1,
            "project" => scope_level(&child_parts) >= 2,
            _ => false,
        }
    } else {
        child_parts.starts_with(&parent_parts)
    }
}

fn normalize_scope(scope: &str) -> String {
    scope.trim().to_ascii_lowercase()
}

fn scope_parts(scope: &str) -> Vec<&str> {
    scope
        .split(['/', ':', '>'])
        .filter(|part| !part.is_empty())
        .collect()
}

fn scope_level(parts: &[&str]) -> u8 {
    match parts.first().copied() {
        Some("global") => 0,
        Some("ecosystem") => 1,
        Some("project") => 2,
        Some(_) => 3,
        None => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requirement(id: &str, text: &str) -> StandardRequirement {
        StandardRequirement {
            id: id.into(),
            text: text.into(),
            severity: "required".into(),
            source: "test".into(),
        }
    }

    fn pack(
        id: &str,
        revision: &str,
        scope: &str,
        requirements: Vec<StandardRequirement>,
    ) -> StandardPack {
        StandardPack {
            id: id.into(),
            revision: revision.into(),
            scope: scope.into(),
            owner: "test-owner".into(),
            requirements,
            checks: vec!["check".into()],
            deprecated: false,
        }
    }

    #[test]
    fn child_scope_inherits_strictly_and_adds_requirements() {
        let global = pack(
            "base",
            "r1",
            "global",
            vec![requirement("base.rule", "keep")],
        );
        let project = pack(
            "project",
            "r2",
            "project",
            vec![requirement("project.rule", "add")],
        );

        let resolved = resolve_standards(&[project, global], &[], 10);

        assert_eq!(
            resolved
                .requirements
                .iter()
                .map(|requirement| requirement.id.as_str())
                .collect::<Vec<_>>(),
            vec!["base.rule", "project.rule"]
        );
        assert_eq!(resolved.requirement("base.rule").unwrap().text, "keep");
    }

    #[test]
    fn authorized_unexpired_exception_weakens_matching_inherited_requirement() {
        let global = pack(
            "base",
            "r1",
            "global",
            vec![requirement("base.rule", "keep")],
        );
        let project = pack("project", "r2", "project", Vec::new());
        let exception = StandardException {
            id: "exception-1".into(),
            standard_id: "base".into(),
            scope: "project".into(),
            weakened_requirement_ids: vec!["base.rule".into()],
            rationale: "migration".into(),
            author: "owner".into(),
            expires_at: 20,
            authorized: true,
        };

        let resolved = resolve_standards(&[project, global], &[exception], 10);

        assert!(resolved.requirement("base.rule").is_none());
        assert_eq!(resolved.applied_exceptions, vec!["exception-1"]);
    }

    #[test]
    fn unauthorized_expired_incomplete_and_out_of_scope_exceptions_do_not_weaken() {
        let global = pack(
            "base",
            "r1",
            "global",
            vec![requirement("base.rule", "keep")],
        );
        let project = pack("project", "r2", "project", Vec::new());
        let exceptions = [
            StandardException {
                id: "unauthorized".into(),
                standard_id: "base".into(),
                scope: "project".into(),
                weakened_requirement_ids: vec!["base.rule".into()],
                rationale: "reason".into(),
                author: "owner".into(),
                expires_at: 20,
                authorized: false,
            },
            StandardException {
                id: "expired".into(),
                standard_id: "base".into(),
                scope: "project".into(),
                weakened_requirement_ids: vec!["base.rule".into()],
                rationale: "reason".into(),
                author: "owner".into(),
                expires_at: 10,
                authorized: true,
            },
            StandardException {
                id: "incomplete".into(),
                standard_id: "base".into(),
                scope: "project".into(),
                weakened_requirement_ids: vec!["base.rule".into()],
                rationale: String::new(),
                author: "owner".into(),
                expires_at: 20,
                authorized: true,
            },
            StandardException {
                id: "out-of-scope".into(),
                standard_id: "base".into(),
                scope: "other".into(),
                weakened_requirement_ids: vec!["base.rule".into()],
                rationale: "reason".into(),
                author: "owner".into(),
                expires_at: 20,
                authorized: true,
            },
        ];

        let resolved = resolve_standards(&[project, global], &exceptions, 10);

        assert_eq!(resolved.requirement("base.rule").unwrap().text, "keep");
        assert!(resolved.applied_exceptions.is_empty());
    }

    #[test]
    fn drift_reports_revision_and_requirement_changes() {
        let pinned = pack(
            "base",
            "r1",
            "global",
            vec![
                requirement("changed", "old"),
                requirement("removed", "gone"),
            ],
        );
        let current_pack = pack(
            "base",
            "r2",
            "global",
            vec![requirement("changed", "new"), requirement("added", "new")],
        );
        let current = resolve_standards(&[current_pack], &[], 10);

        let drift = compare_drift(&pinned, &current);

        assert!(drift.revision_changed);
        assert_eq!(drift.added, vec!["added"]);
        assert_eq!(drift.removed, vec!["removed"]);
        assert_eq!(drift.changed_ids(), vec!["changed"]);
        assert_eq!(drift.changed[0].pinned_text, "old");
        assert_eq!(drift.changed[0].current_text, "new");
    }
}
