use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub source: String,
    pub rule: String,
    pub subject_revision: String,
    pub severity: String,
    pub message: String,
    pub status: FindingStatus,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingStatus {
    Open,
    Resolved,
    Suppressed,
    Revoked,
}
impl Finding {
    pub fn identity(&self) -> String {
        format!("{}:{}:{}", self.source, self.rule, self.subject_revision)
    }
}
pub fn deduplicate_findings(findings: &[Finding]) -> Vec<Finding> {
    let mut map = BTreeMap::new();
    for f in findings {
        map.entry(f.identity()).or_insert_with(|| f.clone());
    }
    map.into_values().collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairCandidate {
    pub id: String,
    pub parent_revision: String,
    pub derived_revision: String,
    pub finding_ids: Vec<String>,
    pub declared_effects: Vec<String>,
    pub standards_passed: bool,
    pub tests_passed: bool,
    pub policy_blocked: bool,
}
pub fn admit_repair(candidate: &RepairCandidate) -> Result<(), &'static str> {
    if candidate.parent_revision.is_empty() || candidate.derived_revision.is_empty() {
        return Err("lineage required");
    }
    if candidate.policy_blocked {
        return Err("policy blocked");
    }
    if !candidate.standards_passed {
        return Err("standards evidence required");
    }
    if !candidate.tests_passed {
        return Err("test evidence required");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvolutionVariant {
    pub revision: String,
    pub measurements: Vec<f64>,
    pub challenge_passed: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct EvolutionComparison {
    pub means: BTreeMap<String, f64>,
    pub variance: BTreeMap<String, f64>,
    pub promoted: Option<String>,
    pub reason: String,
}
pub fn compare_evolution(
    variants: &[EvolutionVariant],
) -> Result<EvolutionComparison, &'static str> {
    if variants.len() < 2 {
        return Err("two variants required");
    }
    let mut means = BTreeMap::new();
    let mut variance = BTreeMap::new();
    for v in variants {
        if v.measurements.len() < 2 {
            return Err("repeated measurements required");
        }
        if !v.challenge_passed {
            return Ok(EvolutionComparison {
                means,
                variance,
                promoted: None,
                reason: "challenge failed".into(),
            });
        }
        let mean = v.measurements.iter().sum::<f64>() / v.measurements.len() as f64;
        let var = v
            .measurements
            .iter()
            .map(|x| (x - mean) * (x - mean))
            .sum::<f64>()
            / v.measurements.len() as f64;
        means.insert(v.revision.clone(), mean);
        variance.insert(v.revision.clone(), var);
    }
    let best = means
        .iter()
        .min_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .map(|(id, _)| id.clone());
    Ok(EvolutionComparison {
        means,
        variance,
        promoted: best,
        reason: "challenge passed; promotion remains policy-bound".into(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SynthesisRecord {
    pub id: String,
    pub parent_revisions: Vec<String>,
    pub derived_revision: String,
    pub compatible: bool,
    pub failures: Vec<String>,
}
pub fn validate_synthesis(record: &SynthesisRecord) -> Result<(), &'static str> {
    if record.parent_revisions.len() < 2 || record.derived_revision.is_empty() {
        return Err("complete parent lineage required");
    }
    if !record.compatible {
        return Err("compatibility failures block synthesis");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetStop {
    pub max_errors: u32,
    pub errors: u32,
    pub stopped: bool,
}
impl BudgetStop {
    pub fn record_error(&mut self) {
        self.errors = self.errors.saturating_add(1);
        self.stopped = self.errors >= self.max_errors;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn findings_deduplicate_and_revocations_remain_visible() {
        let f = Finding {
            source: "scan".into(),
            rule: "R1".into(),
            subject_revision: "a".into(),
            severity: "high".into(),
            message: "x".into(),
            status: FindingStatus::Revoked,
        };
        assert_eq!(deduplicate_findings(&[f.clone(), f.clone()]).len(), 1);
        assert_eq!(deduplicate_findings(&[f])[0].status, FindingStatus::Revoked);
    }
    #[test]
    fn repair_policy_blocks_even_passing_tests() {
        let c = RepairCandidate {
            id: "x".into(),
            parent_revision: "a".into(),
            derived_revision: "b".into(),
            finding_ids: vec!["f".into()],
            declared_effects: vec![],
            standards_passed: true,
            tests_passed: true,
            policy_blocked: true,
        };
        assert!(admit_repair(&c).is_err());
    }
    #[test]
    fn evolution_requires_challenges_and_reports_variance() {
        let a = EvolutionVariant {
            revision: "a".into(),
            measurements: vec![10., 10.],
            challenge_passed: true,
        };
        let b = EvolutionVariant {
            revision: "b".into(),
            measurements: vec![20., 20.],
            challenge_passed: true,
        };
        let c = compare_evolution(&[a, b]).expect("compare");
        assert_eq!(c.promoted, Some("a".into()));
        assert_eq!(c.variance["a"], 0.);
    }
    #[test]
    fn synthesis_requires_all_parents_and_budget_stops() {
        let s = SynthesisRecord {
            id: "s".into(),
            parent_revisions: vec!["a".into()],
            derived_revision: "d".into(),
            compatible: true,
            failures: vec![],
        };
        assert!(validate_synthesis(&s).is_err());
        let mut b = BudgetStop {
            max_errors: 2,
            errors: 0,
            stopped: false,
        };
        b.record_error();
        b.record_error();
        assert!(b.stopped);
    }
}
