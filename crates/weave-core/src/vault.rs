use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackManifest {
    pub schema_version: String,
    pub pack_id: String,
    pub revision: String,
    pub object_digests: Vec<String>,
    pub dependencies: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackClosure {
    pub manifests: Vec<String>,
    pub missing: Vec<String>,
    pub limited: bool,
}
pub fn close_pack(root: &PackManifest, all: &[PackManifest], max: usize) -> PackClosure {
    let mut seen = BTreeSet::new();
    let mut missing = Vec::new();
    let mut stack = vec![root.pack_id.clone()];
    while let Some(id) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        if seen.len() > max {
            return PackClosure {
                manifests: seen.into_iter().take(max).collect(),
                missing,
                limited: true,
            };
        }
        if let Some(m) = all.iter().find(|m| m.pack_id == id) {
            for d in &m.dependencies {
                stack.push(d.clone());
            }
        } else if id != root.pack_id {
            missing.push(id);
        }
    }
    PackClosure {
        manifests: seen.into_iter().collect(),
        missing,
        limited: false,
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportDecision {
    Preserve,
    Replace,
    Conflict,
    Reject,
}
pub fn import_decision(existing: Option<&str>, incoming: &PackManifest) -> ImportDecision {
    if incoming.schema_version.is_empty()
        || incoming.pack_id.is_empty()
        || incoming.revision.is_empty()
    {
        return ImportDecision::Reject;
    }
    match existing {
        None => ImportDecision::Preserve,
        Some(revision) if revision == incoming.revision => ImportDecision::Preserve,
        Some(_) => ImportDecision::Conflict,
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionState {
    pub verified_copies: usize,
    pub requested_delete: usize,
}
pub fn retention_delete(state: RetentionState) -> Result<RetentionState, &'static str> {
    if state.verified_copies <= 1 && state.requested_delete > 0 {
        return Err("last verified copy is protected");
    }
    Ok(state)
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReadiness {
    pub ready: bool,
    pub missing: Vec<String>,
}
pub fn restore_readiness(
    has_manifest: bool,
    has_objects: bool,
    has_destination: bool,
) -> RestoreReadiness {
    let mut missing = Vec::new();
    if !has_manifest {
        missing.push("manifest".into());
    }
    if !has_objects {
        missing.push("objects".into());
    }
    if !has_destination {
        missing.push("destination".into());
    }
    RestoreReadiness {
        ready: missing.is_empty(),
        missing,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closure_is_bounded_and_reports_missing() {
        let r = PackManifest {
            schema_version: "1".into(),
            pack_id: "a".into(),
            revision: "r".into(),
            object_digests: vec![],
            dependencies: vec!["missing".into()],
        };
        let c = close_pack(&r, &[r.clone()], 10);
        assert_eq!(c.missing, vec!["missing"]);
    }
    #[test]
    fn import_conflict_and_retention_fail_closed() {
        let m = PackManifest {
            schema_version: "1".into(),
            pack_id: "a".into(),
            revision: "new".into(),
            object_digests: vec![],
            dependencies: vec![],
        };
        assert_eq!(import_decision(Some("old"), &m), ImportDecision::Conflict);
        assert!(retention_delete(RetentionState {
            verified_copies: 1,
            requested_delete: 1
        })
        .is_err());
    }
    #[test]
    fn readiness_reports_prerequisites() {
        assert!(!restore_readiness(true, false, true).ready);
    }
}
