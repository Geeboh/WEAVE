use weave_core::jobs::{transition, Event, JobMode, JobState, TransitionError};
use weave_core::policy::*;
use weave_core::retrieval::*;

fn fixture() -> (AssetCandidate, ReusePolicy) {
    let revision = "a".repeat(64);
    let context_digest = "b".repeat(64);
    (
        AssetCandidate {
            id: "asset:fixture".into(),
            revision: revision.clone(),
            lifecycle: Lifecycle::Approved,
            is_code: true,
            functional_class: FunctionalClass::PureCore,
            capabilities: vec![],
            provenance_complete: true,
            license_reuse_permitted: true,
            open_security_blockers: 0,
            evidence: Some(Evidence {
                subject_revision: revision,
                context_digest: context_digest.clone(),
                observed_at: 10,
                expires_at: 100,
                contract: Check::Passed,
                security: Check::Passed,
                functional: Check::Passed,
                dependency_closure: Check::Passed,
            }),
        },
        ReusePolicy {
            context_digest,
            allowed_capabilities: vec![],
            allow_effect_adapters: true,
        },
    )
}

#[test]
fn exact_current_evidence_allows_eligible_reuse() {
    let (asset, policy) = fixture();
    assert!(assess_reuse(&asset, &policy, 50).allowed());
}

#[test]
fn stale_wrong_revision_and_missing_evidence_fail_closed() {
    let (mut asset, policy) = fixture();
    assert!(assess_reuse(&asset, &policy, 100)
        .reasons
        .contains(&Rejection::EvidenceStaleOrFuture));
    asset.revision = "c".repeat(64);
    assert!(assess_reuse(&asset, &policy, 50)
        .reasons
        .contains(&Rejection::EvidenceWrongRevision));
    asset.evidence = None;
    assert!(assess_reuse(&asset, &policy, 50)
        .reasons
        .contains(&Rejection::EvidenceMissing));
}

#[test]
fn code_cannot_claim_not_code_or_hide_an_effect() {
    let (mut asset, policy) = fixture();
    asset.functional_class = FunctionalClass::NotCode;
    assert!(!assess_reuse(&asset, &policy, 50).allowed());
    asset.functional_class = FunctionalClass::PureCore;
    asset.capabilities = vec![Capability::Network];
    assert!(assess_reuse(&asset, &policy, 50)
        .reasons
        .contains(&Rejection::PureCoreDeclaresEffects));
}

#[test]
fn adapter_requires_both_classification_and_allowed_scope() {
    let (mut asset, mut policy) = fixture();
    asset.functional_class = FunctionalClass::EffectAdapter;
    asset.capabilities = vec![Capability::FilesystemRead];
    assert!(!assess_reuse(&asset, &policy, 50).allowed());
    policy.allowed_capabilities = vec![Capability::FilesystemRead];
    assert!(assess_reuse(&asset, &policy, 50).allowed());
    policy.allow_effect_adapters = false;
    assert!(!assess_reuse(&asset, &policy, 50).allowed());
}

#[test]
fn unknown_license_or_security_block_cannot_be_overridden_by_rank() {
    let (mut asset, policy) = fixture();
    asset.license_reuse_permitted = false;
    asset.open_security_blockers = 1;
    let card = CandidateCard {
        asset,
        fit_rank: u16::MAX,
        card_json: "{}".into(),
    };
    let result = select_cards(&[card], &policy, 50, budget(), Some(&char_counter)).unwrap();
    assert!(result.ids.is_empty());
    assert_eq!(result.rejected_ineligible, 1);
}

fn budget() -> Budget {
    Budget {
        max_items: 3,
        max_payload_bytes: 30,
        max_payload_tokens: Some(20),
    }
}

#[test]
fn candidate_selection_is_deterministic_and_respects_both_budgets() {
    let (asset, policy) = fixture();
    let mut a = CandidateCard {
        asset: asset.clone(),
        fit_rank: 10,
        card_json: "{\"a\":1}".into(),
    };
    let mut b = a.clone();
    a.asset.id = "asset:a".into();
    b.asset.id = "asset:b".into();
    let forward = select_cards(&[a.clone(), b.clone()], &policy, 50, budget(), Some(&char_counter)).unwrap();
    let reverse = select_cards(&[b, a], &policy, 50, budget(), Some(&char_counter)).unwrap();
    assert_eq!(forward, reverse);
    assert_eq!(forward.ids, vec!["asset:a", "asset:b"]);
    assert!(forward.payload_bytes <= 30);
    assert_eq!(forward.measured_payload_tokens, Some(17));
    assert_eq!(forward.payload_bytes, forward.payload_json.len());
}

// Deterministic synthetic tokenizer tests plumbing, not a real model tokenizer.
fn char_counter(text: &str) -> Option<usize> {
    Some(text.chars().count())
}

#[test]
fn exact_token_budget_never_uses_a_byte_estimate() {
    let (asset, policy) = fixture();
    let card = CandidateCard {
        asset,
        fit_rank: 10,
        card_json: "{}".into(),
    };
    assert_eq!(
        select_cards(&[card], &policy, 50, budget(), None),
        Err(BudgetError::TokenCounterRequired)
    );
}

#[test]
fn tokens_are_counted_for_the_whole_payload_not_added_across_cards() {
    let (asset, policy) = fixture();
    let card = CandidateCard { asset, fit_rank: 10, card_json: "{}".into() };
    let whole_counter = |text: &str| Some(if text == "[]" { 1 } else { 100 });
    let result = select_cards(&[card], &policy, 50, budget(), Some(&whole_counter)).unwrap();
    assert!(result.ids.is_empty());
    assert_eq!(result.skipped_for_budget, 1);
}

#[test]
fn tiny_budget_and_failed_counter_return_errors_not_false_success() {
    let (_, policy) = fixture();
    let mut tiny = budget();
    tiny.max_payload_bytes = 1;
    assert_eq!(select_cards(&[], &policy, 50, tiny, Some(&char_counter)), Err(BudgetError::EmptyPayloadExceedsBudget));
    let failing_counter = |_: &str| None;
    assert_eq!(select_cards(&[], &policy, 50, budget(), Some(&failing_counter)), Err(BudgetError::TokenMeasurementFailed));
}

#[test]
fn apply_job_requires_fresh_scoped_authorization_then_verification() {
    use JobState::*;
    assert_eq!(transition(Queued, JobMode::Apply, Event::Start), Ok(AwaitingApproval));
    assert_eq!(
        transition(AwaitingApproval, JobMode::Apply, Event::Approve { scope_matches: true, inputs_fresh: false }),
        Err(TransitionError::ApprovalInvalid)
    );
    assert_eq!(
        transition(Running, JobMode::Apply, Event::Complete { checks_passed: true }),
        Err(TransitionError::VerificationRequired)
    );
    assert_eq!(
        transition(Verifying, JobMode::Apply, Event::Complete { checks_passed: false }),
        Ok(Failed)
    );
}

#[test]
fn terminal_job_history_is_never_reopened() {
    for state in [JobState::Succeeded, JobState::Failed, JobState::Cancelled] {
        assert_eq!(transition(state, JobMode::Apply, Event::Start), Err(TransitionError::Terminal));
    }
}

#[test]
fn noncode_assets_require_provenance_license_and_current_security_evidence() {
    let (mut asset, policy) = fixture();
    asset.is_code = false;
    asset.functional_class = FunctionalClass::NotCode;
    if let Some(evidence) = &mut asset.evidence {
        evidence.functional = Check::NotRun;
    }
    assert!(assess_reuse(&asset, &policy, 50).allowed());
    asset.provenance_complete = false;
    assert!(!assess_reuse(&asset, &policy, 50).allowed());
}
