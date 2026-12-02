#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimStatus {
    Implemented,
    ExplicitlyExcluded,
    OptionalUnavailable,
    Planned,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StableClaim {
    pub id: String,
    pub status: ClaimStatus,
    pub evidence: Vec<String>,
    pub limitation: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StableAudit {
    pub version: String,
    pub claims: Vec<StableClaim>,
    pub blockers: Vec<String>,
}
impl StableAudit {
    pub fn complete(&self) -> bool {
        self.blockers.is_empty()
            && self.claims.iter().all(|c| {
                !c.id.is_empty()
                    && (!c.evidence.is_empty()
                        || matches!(
                            c.status,
                            ClaimStatus::ExplicitlyExcluded
                                | ClaimStatus::OptionalUnavailable
                                | ClaimStatus::Planned
                        ))
            })
    }
}
pub fn audit_release(version: &str, claims: Vec<StableClaim>) -> StableAudit {
    let mut blockers = Vec::new();
    if version.is_empty() {
        blockers.push("version required".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for c in &claims {
        if !ids.insert(&c.id) {
            blockers.push(format!("duplicate claim {}", c.id));
        }
        if c.id.is_empty() {
            blockers.push("claim id required".into());
        }
    }
    StableAudit {
        version: version.into(),
        claims,
        blockers,
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleReceipt {
    pub operation: String,
    pub version: String,
    pub data_preserved: bool,
    pub health_checked: bool,
    pub rollback_supported: bool,
}
pub fn validate_lifecycle(receipt: &LifecycleReceipt) -> Result<(), &'static str> {
    if receipt.operation.is_empty() || receipt.version.is_empty() {
        return Err("identity required");
    }
    if !receipt.data_preserved || !receipt.health_checked || !receipt.rollback_supported {
        return Err("lifecycle evidence incomplete");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audit_accepts_evidence_or_explicit_disposition() {
        let a = audit_release(
            "1.0.0",
            vec![
                StableClaim {
                    id: "lan".into(),
                    status: ClaimStatus::Implemented,
                    evidence: vec!["smoke".into()],
                    limitation: "".into(),
                },
                StableClaim {
                    id: "mcp".into(),
                    status: ClaimStatus::OptionalUnavailable,
                    evidence: vec![],
                    limitation: "optional".into(),
                },
            ],
        );
        assert!(a.complete());
    }
    #[test]
    fn lifecycle_requires_preservation_health_and_rollback() {
        let r = LifecycleReceipt {
            operation: "upgrade".into(),
            version: "1.0.0".into(),
            data_preserved: true,
            health_checked: true,
            rollback_supported: true,
        };
        assert!(validate_lifecycle(&r).is_ok());
    }
}
