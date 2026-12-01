use weave_core::policy::*;

fn asset() -> (AssetCandidate, ReusePolicy) {
    let revision = "a".repeat(64);
    let context_digest = "b".repeat(64);
    (
        AssetCandidate {
            id: "asset:admission".into(),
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
                context_digest: context_digest.clone(),
                observed_at: 1,
                expires_at: 100,
                contract: Check::Passed,
                security: Check::Passed,
                functional: Check::Passed,
                dependency_closure: Check::Passed,
            }),
        },
        ReusePolicy {
            context_digest,
            allowed_capabilities: Vec::new(),
            allow_effect_adapters: true,
        },
    )
}

fn verification(asset: &AssetCandidate, policy: &ReusePolicy) -> VerificationEvidence {
    VerificationEvidence {
        subject_revision: asset.revision.clone(),
        contract_revision: "c".repeat(64),
        context_digest: policy.context_digest.clone(),
        kind: VerificationKind::Contract,
        status: Check::Passed,
        observed_at: 10,
        expires_at: 90,
        tested_scope: "unit:contract-domain".into(),
    }
}

#[test]
fn admission_requires_current_contract_evidence() {
    let (asset, policy) = asset();
    let missing = assess_admission(AdmissionInput {
        asset: &asset,
        policy: &policy,
        verification: None,
        now: 50,
    });
    assert!(missing
        .reasons
        .contains(&Rejection::ContractVerificationMissing));

    let mut evidence = verification(&asset, &policy);
    evidence.subject_revision = "d".repeat(64);
    let wrong_subject = assess_admission(AdmissionInput {
        asset: &asset,
        policy: &policy,
        verification: Some(&evidence),
        now: 50,
    });
    assert!(wrong_subject
        .reasons
        .contains(&Rejection::ContractVerificationInvalid));

    let mut evidence = verification(&asset, &policy);
    evidence.expires_at = 50;
    let expired = assess_admission(AdmissionInput {
        asset: &asset,
        policy: &policy,
        verification: Some(&evidence),
        now: 50,
    });
    assert!(expired
        .reasons
        .contains(&Rejection::ContractVerificationInvalid));
}

#[test]
fn static_or_incomplete_evidence_never_claims_admission() {
    let (asset, policy) = asset();
    let mut evidence = verification(&asset, &policy);
    evidence.kind = VerificationKind::Static;
    assert!(!assess_admission(AdmissionInput {
        asset: &asset,
        policy: &policy,
        verification: Some(&evidence),
        now: 50
    })
    .allowed());
    evidence.kind = VerificationKind::Contract;
    evidence.tested_scope.clear();
    let incomplete = assess_admission(AdmissionInput {
        asset: &asset,
        policy: &policy,
        verification: Some(&evidence),
        now: 50,
    });
    assert!(incomplete
        .reasons
        .contains(&Rejection::ContractVerificationIncomplete));
}

#[test]
fn passing_contract_evidence_allows_pure_core_but_effects_stay_scoped() {
    let (asset, policy) = asset();
    let evidence = verification(&asset, &policy);
    assert!(assess_admission(AdmissionInput {
        asset: &asset,
        policy: &policy,
        verification: Some(&evidence),
        now: 50
    })
    .allowed());

    let mut adapter = asset;
    adapter.functional_class = FunctionalClass::EffectAdapter;
    adapter.capabilities = vec![Capability::Network];
    let adapter_evidence = verification(&adapter, &policy);
    let blocked = assess_admission(AdmissionInput {
        asset: &adapter,
        policy: &policy,
        verification: Some(&adapter_evidence),
        now: 50,
    });
    assert!(blocked.reasons.contains(&Rejection::UnknownCapabilityScope));
}
