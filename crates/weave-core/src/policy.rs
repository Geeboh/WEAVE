//! Eligibility decisions use exact revisions and current evidence, never popularity.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionalClass {
    PureCore,
    EffectAdapter,
    NonCompliant,
    Unknown,
    NotCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    FilesystemRead,
    FilesystemWrite,
    Network,
    DatabaseRead,
    DatabaseWrite,
    Clock,
    Randomness,
    Process,
    Secrets,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifecycle {
    Discovered,
    Candidate,
    Approved,
    Deprecated,
    Archived,
    Quarantined,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Passed,
    Failed,
    Incomplete,
    NotRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationKind {
    Contract,
    Static,
    Security,
    Dependency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationEvidence {
    pub subject_revision: String,
    pub contract_revision: String,
    pub context_digest: String,
    pub kind: VerificationKind,
    pub status: Check,
    pub observed_at: u64,
    pub expires_at: u64,
    pub tested_scope: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmissionInput<'a> {
    pub asset: &'a AssetCandidate,
    pub policy: &'a ReusePolicy,
    pub verification: Option<&'a VerificationEvidence>,
    pub now: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub subject_revision: String,
    pub context_digest: String,
    pub observed_at: u64,
    pub expires_at: u64,
    pub contract: Check,
    pub security: Check,
    pub functional: Check,
    pub dependency_closure: Check,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetCandidate {
    pub id: String,
    pub revision: String,
    pub lifecycle: Lifecycle,
    pub is_code: bool,
    pub functional_class: FunctionalClass,
    pub capabilities: Vec<Capability>,
    pub provenance_complete: bool,
    /// A policy-specific reuse decision; a public repository is not enough.
    pub license_reuse_permitted: bool,
    pub open_security_blockers: u32,
    pub evidence: Option<Evidence>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReusePolicy {
    /// Digest covers analyzers, contract, standards and dependency context.
    pub context_digest: String,
    pub allowed_capabilities: Vec<Capability>,
    pub allow_effect_adapters: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    MissingIdentity,
    MalformedRevision,
    NotApproved,
    MissingProvenance,
    LicenseNotPermitted,
    SecurityBlocked,
    FunctionalClassInvalid,
    PureCoreDeclaresEffects,
    EffectsNotPermitted,
    UnknownCapabilityScope,
    EvidenceMissing,
    EvidenceWrongRevision,
    EvidenceWrongContext,
    EvidenceStaleOrFuture,
    ContractNotPassed,
    ContractVerificationMissing,
    ContractVerificationInvalid,
    ContractVerificationIncomplete,
    SecurityNotPassed,
    FunctionalNotPassed,
    DependenciesNotPassed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eligibility {
    pub reasons: Vec<Rejection>,
}

impl Eligibility {
    pub fn allowed(&self) -> bool {
        self.reasons.is_empty()
    }
}

pub fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Unknowns and stale inputs fail closed. `now` is an explicit UTC epoch input.
/// Passing these guards means eligible under this policy, not proven secure.
pub fn assess_reuse(asset: &AssetCandidate, policy: &ReusePolicy, now: u64) -> Eligibility {
    let mut reasons = Vec::new();
    if asset.id.trim().is_empty() {
        reasons.push(Rejection::MissingIdentity);
    }
    if !is_sha256(&asset.revision) || !is_sha256(&policy.context_digest) {
        reasons.push(Rejection::MalformedRevision);
    }
    if asset.lifecycle != Lifecycle::Approved {
        reasons.push(Rejection::NotApproved);
    }
    if !asset.provenance_complete {
        reasons.push(Rejection::MissingProvenance);
    }
    if !asset.license_reuse_permitted {
        reasons.push(Rejection::LicenseNotPermitted);
    }
    if asset.open_security_blockers != 0 {
        reasons.push(Rejection::SecurityBlocked);
    }
    match asset.functional_class {
        FunctionalClass::PureCore => {
            if !asset.is_code {
                reasons.push(Rejection::FunctionalClassInvalid);
            }
            if !asset.capabilities.is_empty() {
                reasons.push(Rejection::PureCoreDeclaresEffects);
            }
        }
        FunctionalClass::EffectAdapter => {
            if !asset.is_code || asset.capabilities.is_empty() {
                reasons.push(Rejection::FunctionalClassInvalid);
            }
            if !policy.allow_effect_adapters {
                reasons.push(Rejection::EffectsNotPermitted);
            }
        }
        FunctionalClass::NotCode => {
            if asset.is_code || !asset.capabilities.is_empty() {
                reasons.push(Rejection::FunctionalClassInvalid);
            }
        }
        FunctionalClass::NonCompliant | FunctionalClass::Unknown => {
            reasons.push(Rejection::FunctionalClassInvalid);
        }
    }
    if asset
        .capabilities
        .iter()
        .any(|capability| !policy.allowed_capabilities.contains(capability))
    {
        reasons.push(Rejection::UnknownCapabilityScope);
    }
    match &asset.evidence {
        None => reasons.push(Rejection::EvidenceMissing),
        Some(evidence) => {
            if evidence.subject_revision != asset.revision {
                reasons.push(Rejection::EvidenceWrongRevision);
            }
            if evidence.context_digest != policy.context_digest {
                reasons.push(Rejection::EvidenceWrongContext);
            }
            if evidence.observed_at > now
                || evidence.expires_at <= now
                || evidence.expires_at <= evidence.observed_at
            {
                reasons.push(Rejection::EvidenceStaleOrFuture);
            }
            if evidence.contract != Check::Passed {
                reasons.push(Rejection::ContractNotPassed);
            }
            if evidence.security != Check::Passed {
                reasons.push(Rejection::SecurityNotPassed);
            }
            if asset.is_code && evidence.functional != Check::Passed {
                reasons.push(Rejection::FunctionalNotPassed);
            }
            if evidence.dependency_closure != Check::Passed {
                reasons.push(Rejection::DependenciesNotPassed);
            }
        }
    }
    Eligibility { reasons }
}

/// Admission adds the contract-evidence gate without weakening legacy policy checks.
pub fn assess_admission(input: AdmissionInput<'_>) -> Eligibility {
    let mut eligibility = assess_reuse(input.asset, input.policy, input.now);
    if !input.asset.is_code {
        return eligibility;
    }
    let Some(verification) = input.verification else {
        eligibility
            .reasons
            .push(Rejection::ContractVerificationMissing);
        return eligibility;
    };
    if verification.kind != VerificationKind::Contract
        || verification.status != Check::Passed
        || verification.subject_revision != input.asset.revision
        || verification.contract_revision.trim().is_empty()
        || verification.context_digest != input.policy.context_digest
        || verification.observed_at > input.now
        || verification.expires_at <= input.now
        || verification.expires_at <= verification.observed_at
    {
        eligibility
            .reasons
            .push(Rejection::ContractVerificationInvalid);
    }
    if verification.tested_scope.trim().is_empty() {
        eligibility
            .reasons
            .push(Rejection::ContractVerificationIncomplete);
    }
    eligibility
}
