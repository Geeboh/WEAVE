#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskPath {
    ReuseFirst,
    GenerateFirst,
    FailedReuse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskMetrics {
    pub path: TaskPath,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub tool_calls: u32,
    pub backend_model_calls: u32,
    pub retries: u32,
    pub cache_hits: u32,
    pub cache_misses: u32,
    pub wall_time_ms: u64,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineComparison {
    pub reuse_first: TaskMetrics,
    pub generate_first: TaskMetrics,
    pub failed_reuse: TaskMetrics,
    pub reuse_first_total_tokens: u64,
    pub generate_first_total_tokens: u64,
    pub measured_token_delta: Option<i64>,
    pub reuse_first_completed: bool,
}

pub fn compare_baseline(
    reuse_first: TaskMetrics,
    generate_first: TaskMetrics,
    failed_reuse: TaskMetrics,
) -> Result<BaselineComparison, &'static str> {
    validate_metrics(&reuse_first)?;
    validate_metrics(&generate_first)?;
    validate_metrics(&failed_reuse)?;
    if reuse_first.path != TaskPath::ReuseFirst
        || generate_first.path != TaskPath::GenerateFirst
        || failed_reuse.path != TaskPath::FailedReuse
    {
        return Err("baseline paths must be distinct");
    }
    let reuse_total = reuse_first
        .input_tokens
        .saturating_add(reuse_first.output_tokens);
    let generate_total = generate_first
        .input_tokens
        .saturating_add(generate_first.output_tokens);
    Ok(BaselineComparison {
        reuse_first_completed: reuse_first.completed,
        measured_token_delta: Some(generate_total as i64 - reuse_total as i64),
        reuse_first,
        generate_first,
        failed_reuse,
        reuse_first_total_tokens: reuse_total,
        generate_first_total_tokens: generate_total,
    })
}

fn validate_metrics(metrics: &TaskMetrics) -> Result<(), &'static str> {
    if metrics.input_tokens > 10_000_000
        || metrics.output_tokens > 10_000_000
        || metrics.tool_calls > 100_000
        || metrics.backend_model_calls > 100_000
        || metrics.retries > 100_000
        || metrics.cache_hits > 100_000
        || metrics.cache_misses > 100_000
        || metrics.wall_time_ms > 86_400_000
    {
        return Err("baseline metric exceeds bound");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics(
        path: TaskPath,
        completed: bool,
        input_tokens: u64,
        output_tokens: u64,
    ) -> TaskMetrics {
        TaskMetrics {
            path,
            input_tokens,
            output_tokens,
            tool_calls: 2,
            backend_model_calls: 1,
            retries: 0,
            cache_hits: 1,
            cache_misses: 0,
            wall_time_ms: 10,
            completed,
        }
    }

    #[test]
    fn baseline_reports_measured_delta_and_failed_reuse() {
        let report = compare_baseline(
            metrics(TaskPath::ReuseFirst, true, 100, 20),
            metrics(TaskPath::GenerateFirst, true, 100, 100),
            metrics(TaskPath::FailedReuse, false, 100, 10),
        )
        .expect("baseline");
        assert_eq!(report.reuse_first_total_tokens, 120);
        assert_eq!(report.generate_first_total_tokens, 200);
        assert_eq!(report.measured_token_delta, Some(80));
        assert!(!report.failed_reuse.completed);
    }

    #[test]
    fn excessive_metrics_fail_closed() {
        let mut reuse = metrics(TaskPath::ReuseFirst, true, 0, 0);
        reuse.backend_model_calls = 100_001;
        assert_eq!(
            compare_baseline(
                reuse,
                metrics(TaskPath::GenerateFirst, true, 1, 1),
                metrics(TaskPath::FailedReuse, false, 1, 1),
            ),
            Err("baseline metric exceeds bound")
        );
    }
}
