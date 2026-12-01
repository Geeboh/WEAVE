use std::collections::BTreeMap;

use crate::reconcile::{check_stale, PlanStatus, ReconcilePlan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyState {
    Prepared,
    Staged,
    Applied,
    Verified,
    RolledBack,
    Blocked,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyEvent {
    Stage,
    Apply,
    Verify,
    Interrupt,
    Rollback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReceipt {
    pub operation_id: String,
    pub plan_id: String,
    pub plan_digest: String,
    pub state: ApplyState,
    pub rollback_ref: Option<String>,
    pub blockers: Vec<String>,
}

pub fn prepare_apply(
    plan: &ReconcilePlan,
    current_path_digests: &BTreeMap<String, String>,
    authorized_scope: &str,
    operation_id: &str,
) -> ApplyReceipt {
    let mut blockers = Vec::new();
    if plan.status != PlanStatus::Ready {
        blockers.push("plan is not ready".to_owned());
    }
    if plan.plan_id.is_empty() || plan.plan_id != format!("WEAVE-RCN-{}", plan.digest()) {
        blockers.push("plan identity does not match plan content".to_owned());
    }
    if check_stale_for_changes(plan, current_path_digests) {
        blockers.push("pinned preimage is stale".to_owned());
    }
    if authorized_scope.trim().is_empty() {
        blockers.push("authorized scope is required".to_owned());
    }
    if operation_id.trim().is_empty() {
        blockers.push("operation identity is required".to_owned());
    }
    blockers.sort();
    blockers.dedup();
    let state = if blockers.is_empty() {
        ApplyState::Prepared
    } else {
        ApplyState::Blocked
    };
    ApplyReceipt {
        operation_id: operation_id.to_owned(),
        plan_id: plan.plan_id.clone(),
        plan_digest: plan.digest(),
        state,
        rollback_ref: Some(format!("rollback:{}", plan.digest())),
        blockers,
    }
}

pub fn transition_apply(receipt: &ApplyReceipt, event: ApplyEvent) -> ApplyReceipt {
    let mut next = receipt.clone();
    if receipt.state == ApplyState::Blocked {
        return next;
    }
    next.state = match (receipt.state, event) {
        (ApplyState::Prepared, ApplyEvent::Stage) => ApplyState::Staged,
        (ApplyState::Staged, ApplyEvent::Apply) => ApplyState::Applied,
        (ApplyState::Applied, ApplyEvent::Verify) => ApplyState::Verified,
        (ApplyState::Staged | ApplyState::Applied, ApplyEvent::Interrupt) => {
            ApplyState::Interrupted
        }
        (ApplyState::Interrupted | ApplyState::Applied, ApplyEvent::Rollback) => {
            ApplyState::RolledBack
        }
        _ => ApplyState::Blocked,
    };
    next
}

fn check_stale_for_changes(plan: &ReconcilePlan, current: &BTreeMap<String, String>) -> bool {
    plan.changes
        .iter()
        .any(|change| current.get(&change.path) != Some(&change.preimage_digest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reconcile::{plan_reconciliation, PinnedSource, StructuralRecipe};

    fn plan() -> (ReconcilePlan, BTreeMap<String, String>) {
        let digest = "a".repeat(64);
        let replacement = "b".repeat(64);
        let mut paths = BTreeMap::new();
        paths.insert("src/a.txt".into(), digest.clone());
        let source = PinnedSource::new("source-1", paths.clone());
        let recipe = StructuralRecipe {
            id: "recipe-1".into(),
            revision: "recipe-rev".into(),
            input_paths: vec!["src/a.txt".into()],
            output_path: "src/a.txt".into(),
            replacement_digest: replacement,
            dependency_recipe_ids: Vec::new(),
            equivalence_claim: false,
        };
        (
            plan_reconciliation(&source, &paths, &[recipe], "standard-1", &[]),
            paths,
        )
    }

    #[test]
    fn stale_preimage_blocks_and_valid_plan_transitions_with_rollback() {
        let (plan, paths) = plan();
        let receipt = prepare_apply(&plan, &paths, "project/demo", "op-1");
        assert_eq!(receipt.state, ApplyState::Prepared);
        let staged = transition_apply(&receipt, ApplyEvent::Stage);
        let applied = transition_apply(&staged, ApplyEvent::Apply);
        let interrupted = transition_apply(&applied, ApplyEvent::Interrupt);
        assert_eq!(
            transition_apply(&interrupted, ApplyEvent::Rollback).state,
            ApplyState::RolledBack
        );

        let mut stale = paths;
        stale.insert("src/a.txt".into(), "c".repeat(64));
        assert_eq!(
            prepare_apply(&plan, &stale, "project/demo", "op-2").state,
            ApplyState::Blocked
        );
    }
}
