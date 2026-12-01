use weave_core::policy::*;
use weave_core::retrieval::*;

fn indexed(id: &str, verification: Option<VerificationEvidence>) -> IndexedCard {
    let revision = "a".repeat(64);
    let context = "b".repeat(64);
    IndexedCard {
        card: CandidateCard {
            asset: AssetCandidate {
                id: id.to_owned(),
                revision: revision.clone(),
                lifecycle: Lifecycle::Approved,
                is_code: true,
                functional_class: FunctionalClass::PureCore,
                capabilities: Vec::new(),
                provenance_complete: true,
                license_reuse_permitted: true,
                open_security_blockers: 0,
                evidence: Some(Evidence {
                    subject_revision: revision.clone(),
                    context_digest: context.clone(),
                    observed_at: 1,
                    expires_at: 100,
                    contract: Check::Passed,
                    security: Check::Passed,
                    functional: Check::Passed,
                    dependency_closure: Check::Passed,
                }),
            },
            fit_rank: 100,
            card_json: format!(r#"{{"id":"{id}"}}"#),
        },
        verification,
        confidence_bps: Some(9_500),
        coverage_complete: true,
    }
}

fn verification() -> VerificationEvidence {
    VerificationEvidence {
        subject_revision: "a".repeat(64),
        contract_revision: "c".repeat(64),
        context_digest: "b".repeat(64),
        kind: VerificationKind::Contract,
        status: Check::Passed,
        observed_at: 2,
        expires_at: 90,
        tested_scope: "unit:domain".into(),
    }
}

fn policy() -> ReusePolicy {
    ReusePolicy {
        context_digest: "b".repeat(64),
        allowed_capabilities: Vec::new(),
        allow_effect_adapters: true,
    }
}

fn budget() -> Budget {
    Budget {
        max_items: 3,
        max_payload_bytes: 100,
        max_payload_tokens: None,
    }
}

#[test]
fn admission_precedes_rank_and_reports_missing_evidence() {
    let candidates = vec![
        indexed("missing", None),
        indexed("ready", Some(verification())),
    ];
    let result = select_indexed_cards(&candidates, &policy(), 50, budget(), None).expect("select");
    assert_eq!(result.status, FindStatus::Found);
    assert_eq!(result.selection.ids, vec!["ready"]);
    assert_eq!(result.selection.rejected_ineligible, 1);
    assert_eq!(result.confidence_bps, vec![("ready".into(), Some(9_500))]);
    assert!(result
        .limitations
        .iter()
        .any(|item| item.contains("evidence")));
}

#[test]
fn no_match_and_budget_errors_remain_distinct() {
    let no_match = select_indexed_cards(&[], &policy(), 50, budget(), None).expect("select");
    assert_eq!(no_match.status, FindStatus::NoMatch);
    let too_small = Budget {
        max_items: 1,
        max_payload_bytes: 1,
        max_payload_tokens: None,
    };
    assert_eq!(
        select_indexed_cards(&[], &policy(), 50, too_small, None),
        Err(BudgetError::EmptyPayloadExceedsBudget)
    );
}
