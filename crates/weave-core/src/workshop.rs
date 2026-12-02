//! Pure models for functionalization, workshop checks, benchmarks, and conversion.
//!
//! Boundary services own source reads, tool execution, and persistence. This
//! module only validates caller-owned evidence and derives deterministic reports.

use std::collections::BTreeMap;

/// A candidate derived from a source revision without modifying that source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionalizationCandidate {
    pub source_revision: String,
    pub derived_revision: String,
    pub pure_core_units: Vec<String>,
    pub effect_adapter_units: Vec<String>,
    pub capabilities: Vec<String>,
    pub unresolved_dependencies: Vec<String>,
    pub contract_changes: Vec<String>,
    pub source_unchanged: bool,
}

impl FunctionalizationCandidate {
    /// Validate identity and the source-preservation invariant.
    pub fn validate(&self) -> Result<(), FunctionalizationError> {
        if self.source_revision.trim().is_empty() {
            return Err(FunctionalizationError::SourceRevisionRequired);
        }
        if self.derived_revision.trim().is_empty() {
            return Err(FunctionalizationError::DerivedRevisionRequired);
        }
        if !self.source_unchanged {
            return Err(FunctionalizationError::SourceMutationClaimed);
        }
        Ok(())
    }

    /// Syntax or a proposed unit list alone never provides a purity claim.
    pub fn purity_is_unverified(&self) -> bool {
        true
    }
}

/// Build a candidate while preserving the exact source revision identity.
pub fn functionalize_candidate(
    source_revision: impl Into<String>,
    derived_revision: impl Into<String>,
    pure_core_units: Vec<String>,
    effect_adapter_units: Vec<String>,
    capabilities: Vec<String>,
    unresolved_dependencies: Vec<String>,
    contract_changes: Vec<String>,
) -> Result<FunctionalizationCandidate, FunctionalizationError> {
    let candidate = FunctionalizationCandidate {
        source_revision: source_revision.into(),
        derived_revision: derived_revision.into(),
        pure_core_units,
        effect_adapter_units,
        capabilities,
        unresolved_dependencies,
        contract_changes,
        source_unchanged: true,
    };
    candidate.validate()?;
    Ok(candidate)
}

/// Functionalization-specific validation failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionalizationError {
    SourceRevisionRequired,
    DerivedRevisionRequired,
    SourceMutationClaimed,
}

/// Supported workshop actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkshopAction {
    Clean,
    Simplify,
    Optimize,
    Modernize,
    Harden,
    Functionalize,
    ConvertLanguage,
    ConvertTemplate,
    Extract,
}

/// Final status for a workshop report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkshopStatus {
    Passed,
    Failed,
    Incomplete,
    Blocked,
}

/// Outcome retained for one independently observed check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckStatus {
    Passed,
    Failed,
    Unknown,
    Blocked,
}

/// One check outcome and its boundary-supplied explanation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkshopCheck {
    pub name: String,
    pub status: CheckStatus,
    pub reason: String,
}

impl WorkshopCheck {
    pub fn new(name: impl Into<String>, status: CheckStatus, reason: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            status,
            reason: reason.into(),
        }
    }

    pub fn passed(name: impl Into<String>) -> Self {
        Self::new(name, CheckStatus::Passed, "")
    }

    pub fn failed(name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(name, CheckStatus::Failed, reason)
    }

    pub fn unknown(name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(name, CheckStatus::Unknown, reason)
    }

    pub fn blocked(name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(name, CheckStatus::Blocked, reason)
    }
}

/// Deterministic workshop result retaining checks and revision lineage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkshopReport {
    pub action: WorkshopAction,
    pub candidate_revision: String,
    pub status: WorkshopStatus,
    pub reasons: Vec<String>,
    pub checks: Vec<WorkshopCheck>,
    pub lineage: Vec<String>,
}

impl WorkshopReport {
    /// Derive status from actual check outcomes. Missing checks remain unknown.
    pub fn from_checks(
        action: WorkshopAction,
        candidate_revision: impl Into<String>,
        checks: Vec<WorkshopCheck>,
        lineage: Vec<String>,
    ) -> Self {
        let candidate_revision = candidate_revision.into();
        let mut reasons = Vec::new();

        if candidate_revision.trim().is_empty() {
            reasons.push("candidate revision is required".to_owned());
        }
        if lineage.is_empty() {
            reasons.push("lineage is unavailable".to_owned());
        }
        if checks.is_empty() {
            reasons.push("no checks were observed".to_owned());
        }

        for check in &checks {
            if check.status != CheckStatus::Passed {
                if check.reason.trim().is_empty() {
                    reasons.push(format!("{}: outcome is {:?}", check.name, check.status));
                } else {
                    reasons.push(format!("{}: {}", check.name, check.reason));
                }
            }
        }

        let status = if candidate_revision.trim().is_empty() || lineage.is_empty() {
            WorkshopStatus::Blocked
        } else if checks
            .iter()
            .any(|check| check.status == CheckStatus::Blocked)
        {
            WorkshopStatus::Blocked
        } else if checks
            .iter()
            .any(|check| check.status == CheckStatus::Failed)
        {
            WorkshopStatus::Failed
        } else if checks.is_empty()
            || checks
                .iter()
                .any(|check| check.status == CheckStatus::Unknown)
        {
            WorkshopStatus::Incomplete
        } else {
            WorkshopStatus::Passed
        };

        Self {
            action,
            candidate_revision,
            status,
            reasons,
            checks,
            lineage,
        }
    }

    /// Recompute the report status without changing retained evidence.
    pub fn derived_status(&self) -> WorkshopStatus {
        Self::from_checks(
            self.action,
            self.candidate_revision.clone(),
            self.checks.clone(),
            self.lineage.clone(),
        )
        .status
    }
}

/// Measurement series captured under one named environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchmarkSample {
    pub variant: String,
    pub measurements: Vec<u64>,
    pub environment: String,
}

/// Comparison tradeoff. A result never promotes or replaces a variant.
#[derive(Debug, Clone, PartialEq)]
pub enum BenchmarkTradeoff {
    Faster { variant: String, mean_delta: f64 },
    Equivalent,
}

/// Deterministic statistics for the compared variants.
#[derive(Debug, Clone, PartialEq)]
pub struct BenchmarkComparison {
    pub means: BTreeMap<String, f64>,
    pub variance: BTreeMap<String, f64>,
    pub tradeoff: BenchmarkTradeoff,
    pub environment: String,
}

/// Reasons a benchmark comparison cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkError {
    ExactlyTwoVariantsRequired,
    VariantRequired,
    EnvironmentRequired,
    EnvironmentMismatch,
    MeasurementsRequired,
    RepeatedMeasurementsRequired,
    NoisyMeasurements,
}

/// Coefficient-of-variation bound for each measurement series.
pub const MAX_COEFFICIENT_OF_VARIATION: f64 = 0.25;

/// Compare exactly two variants under one environment.
///
/// Measurements are interpreted as lower-is-better values. Population variance
/// is used so repeated calls with the same input produce identical statistics.
pub fn compare_benchmarks(
    samples: &[BenchmarkSample],
) -> Result<BenchmarkComparison, BenchmarkError> {
    if samples.len() != 2 {
        return Err(BenchmarkError::ExactlyTwoVariantsRequired);
    }

    for sample in samples {
        if sample.variant.trim().is_empty() {
            return Err(BenchmarkError::VariantRequired);
        }
        if sample.environment.trim().is_empty() {
            return Err(BenchmarkError::EnvironmentRequired);
        }
        if sample.measurements.is_empty() {
            return Err(BenchmarkError::MeasurementsRequired);
        }
        if sample.measurements.len() < 2 {
            return Err(BenchmarkError::RepeatedMeasurementsRequired);
        }
    }
    if samples[0].variant == samples[1].variant {
        return Err(BenchmarkError::ExactlyTwoVariantsRequired);
    }
    if samples[0].environment != samples[1].environment {
        return Err(BenchmarkError::EnvironmentMismatch);
    }

    let first = statistics(&samples[0].measurements);
    let second = statistics(&samples[1].measurements);
    if is_noisy(first) || is_noisy(second) {
        return Err(BenchmarkError::NoisyMeasurements);
    }

    let mut means = BTreeMap::new();
    means.insert(samples[0].variant.clone(), first.0);
    means.insert(samples[1].variant.clone(), second.0);
    let mut variance = BTreeMap::new();
    variance.insert(samples[0].variant.clone(), first.1);
    variance.insert(samples[1].variant.clone(), second.1);

    let delta = (first.0 - second.0).abs();
    if delta > 0.0 && delta <= first.1.sqrt() + second.1.sqrt() {
        return Err(BenchmarkError::NoisyMeasurements);
    }

    let tradeoff = if first.0 == second.0 {
        BenchmarkTradeoff::Equivalent
    } else if first.0 < second.0 {
        BenchmarkTradeoff::Faster {
            variant: samples[0].variant.clone(),
            mean_delta: second.0 - first.0,
        }
    } else {
        BenchmarkTradeoff::Faster {
            variant: samples[1].variant.clone(),
            mean_delta: first.0 - second.0,
        }
    };

    Ok(BenchmarkComparison {
        means,
        variance,
        tradeoff,
        environment: samples[0].environment.clone(),
    })
}

fn statistics(measurements: &[u64]) -> (f64, f64) {
    let mean =
        measurements.iter().map(|&value| value as f64).sum::<f64>() / measurements.len() as f64;
    let variance = measurements
        .iter()
        .map(|&value| {
            let difference = value as f64 - mean;
            difference * difference
        })
        .sum::<f64>()
        / measurements.len() as f64;
    (mean, variance)
}

fn is_noisy((mean, variance): (f64, f64)) -> bool {
    if variance == 0.0 {
        return false;
    }
    if mean == 0.0 {
        return true;
    }
    variance.sqrt() / mean.abs() > MAX_COEFFICIENT_OF_VARIATION
}

/// One cross-language contract vector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionVector {
    pub input: String,
    pub output: Option<String>,
    pub error: Option<String>,
    pub encoding: String,
}

/// Result status for a conversion contract comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConversionStatus {
    Passed,
    Failed,
    Incomplete,
    Blocked,
}

/// Shared vectors and explicit semantic differences for a conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionContract {
    pub source_language: String,
    pub target_language: String,
    pub shared_vectors: Vec<ConversionVector>,
    pub differences: Vec<String>,
    pub status: ConversionStatus,
}

/// Reasons a conversion comparison cannot align its vectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversionError {
    SourceLanguageRequired,
    TargetLanguageRequired,
    VectorsRequired,
    VectorCountMismatch,
    VectorInputMismatch,
}

/// Compare source and target observations against the same ordered vectors.
///
/// Input identity and vector count are structural requirements and return an
/// error when mismatched. Numeric, error, and encoding differences remain in
/// the contract so callers can inspect the failed scope.
pub fn compare_conversion(
    source_language: impl Into<String>,
    target_language: impl Into<String>,
    source_vectors: &[ConversionVector],
    target_vectors: &[ConversionVector],
) -> Result<ConversionContract, ConversionError> {
    let source_language = source_language.into();
    let target_language = target_language.into();
    if source_language.trim().is_empty() {
        return Err(ConversionError::SourceLanguageRequired);
    }
    if target_language.trim().is_empty() {
        return Err(ConversionError::TargetLanguageRequired);
    }
    if source_vectors.is_empty() || target_vectors.is_empty() {
        return Err(ConversionError::VectorsRequired);
    }
    if source_vectors.len() != target_vectors.len() {
        return Err(ConversionError::VectorCountMismatch);
    }

    let mut differences = Vec::new();
    let mut incomplete = false;
    for (index, (source, target)) in source_vectors.iter().zip(target_vectors).enumerate() {
        if source.input != target.input {
            return Err(ConversionError::VectorInputMismatch);
        }
        if source.output != target.output {
            if source.output.as_deref().is_some_and(is_number)
                && target.output.as_deref().is_some_and(is_number)
            {
                differences.push(format!("vector {index}: numeric output differs"));
            } else {
                differences.push(format!("vector {index}: output differs"));
            }
        }
        if source.error != target.error {
            differences.push(format!("vector {index}: error behavior differs"));
        }
        if source.encoding != target.encoding {
            differences.push(format!("vector {index}: encoding differs"));
        }
        for vector in [source, target] {
            if vector.encoding.trim().is_empty()
                || (vector.output.is_none() && vector.error.is_none())
                || (vector.output.is_some() && vector.error.is_some())
            {
                incomplete = true;
            }
        }
    }

    let status = if incomplete {
        ConversionStatus::Incomplete
    } else if differences.is_empty() {
        ConversionStatus::Passed
    } else {
        ConversionStatus::Failed
    };

    Ok(ConversionContract {
        source_language,
        target_language,
        shared_vectors: source_vectors.to_vec(),
        differences,
        status,
    })
}

fn is_number(value: &str) -> bool {
    value.parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vector(input: &str, output: &str, encoding: &str) -> ConversionVector {
        ConversionVector {
            input: input.into(),
            output: Some(output.into()),
            error: None,
            encoding: encoding.into(),
        }
    }

    #[test]
    fn functionalization_preserves_source_and_stays_unverified() {
        let candidate = functionalize_candidate(
            "source-r1",
            "derived-r1",
            vec!["parse".into()],
            vec!["read_adapter".into()],
            vec!["parse-input".into()],
            vec!["clock".into()],
            vec!["mutation removed".into()],
        )
        .expect("candidate");

        assert_eq!(candidate.source_revision, "source-r1");
        assert!(candidate.source_unchanged);
        assert!(candidate.purity_is_unverified());
        assert_eq!(candidate.unresolved_dependencies, vec!["clock"]);
    }

    #[test]
    fn workshop_report_retains_unknown_and_failed_checks() {
        let report = WorkshopReport::from_checks(
            WorkshopAction::Functionalize,
            "derived-r1",
            vec![
                WorkshopCheck::passed("source-preserved"),
                WorkshopCheck::unknown("purity", "dynamic dependency unresolved"),
                WorkshopCheck::failed("contract", "mutation differs"),
            ],
            vec!["source-r1".into(), "derived-r1".into()],
        );

        assert_eq!(report.status, WorkshopStatus::Failed);
        assert_eq!(report.checks[1].status, CheckStatus::Unknown);
        assert!(report
            .reasons
            .iter()
            .any(|reason| reason.contains("dynamic")));
        assert_eq!(report.derived_status(), WorkshopStatus::Failed);
    }

    #[test]
    fn benchmark_statistics_are_stable_and_noise_is_rejected() {
        let samples = [
            BenchmarkSample {
                variant: "baseline".into(),
                measurements: vec![100, 100, 100],
                environment: "linux-x86_64".into(),
            },
            BenchmarkSample {
                variant: "candidate".into(),
                measurements: vec![80, 80, 80],
                environment: "linux-x86_64".into(),
            },
        ];
        let comparison = compare_benchmarks(&samples).expect("comparison");
        assert_eq!(comparison.means["baseline"], 100.0);
        assert_eq!(comparison.variance["candidate"], 0.0);
        assert_eq!(
            comparison.tradeoff,
            BenchmarkTradeoff::Faster {
                variant: "candidate".into(),
                mean_delta: 20.0,
            }
        );

        let noisy = [
            BenchmarkSample {
                variant: "baseline".into(),
                measurements: vec![1, 100],
                environment: "linux-x86_64".into(),
            },
            BenchmarkSample {
                variant: "candidate".into(),
                measurements: vec![2, 3],
                environment: "linux-x86_64".into(),
            },
        ];
        assert_eq!(
            compare_benchmarks(&noisy),
            Err(BenchmarkError::NoisyMeasurements)
        );
    }

    #[test]
    fn conversion_reports_numeric_error_and_encoding_differences() {
        let source = vec![
            vector("integer", "9007199254740993", "utf-8"),
            ConversionVector {
                input: "failure".into(),
                output: None,
                error: Some("overflow".into()),
                encoding: "utf-8".into(),
            },
            vector("text", "ok", "utf-8"),
        ];
        let target = vec![
            vector("integer", "9007199254740992", "utf-8"),
            ConversionVector {
                input: "failure".into(),
                output: None,
                error: Some("range".into()),
                encoding: "utf-8".into(),
            },
            vector("text", "ok", "utf-16"),
        ];

        let contract =
            compare_conversion("Python", "JavaScript", &source, &target).expect("conversion");
        assert_eq!(contract.status, ConversionStatus::Failed);
        assert!(contract
            .differences
            .iter()
            .any(|difference| difference.contains("numeric")));
        assert!(contract
            .differences
            .iter()
            .any(|difference| difference.contains("error")));
        assert!(contract
            .differences
            .iter()
            .any(|difference| difference.contains("encoding")));
    }

    #[test]
    fn conversion_rejects_mismatched_vector_identity() {
        let source = vec![vector("one", "1", "utf-8")];
        let target = vec![vector("two", "2", "utf-8")];
        assert_eq!(
            compare_conversion("Rust", "Python", &source, &target),
            Err(ConversionError::VectorInputMismatch)
        );
    }
}
