#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskPath {
    ReuseFirst,
    GenerateFirst,
    FailedReuse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskMetrics {
    pub task_id: String,
    pub path: TaskPath,
    pub verified: bool,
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
    pub attempt_total_tokens: u64,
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
    let same_verified_task = reuse_first.completed
        && generate_first.completed
        && reuse_first.verified
        && generate_first.verified
        && !reuse_first.task_id.is_empty()
        && reuse_first.task_id == generate_first.task_id;
    let attempt_total = reuse_total.saturating_add(generate_total);
    Ok(BaselineComparison {
        reuse_first_total_tokens: reuse_total,
        generate_first_total_tokens: generate_total,
        attempt_total_tokens: attempt_total,
        measured_token_delta: same_verified_task
            .then_some(generate_total as i64 - reuse_total as i64),
        reuse_first_completed: reuse_first.completed,
        reuse_first,
        generate_first,
        failed_reuse,
    })
}

fn validate_metrics(metrics: &TaskMetrics) -> Result<(), &'static str> {
    if metrics.task_id.trim().is_empty() {
        return Err("baseline task identity is required");
    }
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
            task_id: "task-1".into(),
            verified: completed,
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
        assert_eq!(report.attempt_total_tokens, 320);
        assert!(!report.failed_reuse.completed);
    }
    #[test]
    fn incomplete_or_mismatched_paths_have_no_savings_but_keep_attempt_total() {
        let mut reuse = metrics(TaskPath::ReuseFirst, false, 10, 0);
        reuse.task_id = "task-1".into();
        let mut generate = metrics(TaskPath::GenerateFirst, true, 100, 100);
        generate.task_id = "task-1".into();
        let report = compare_baseline(reuse, generate, metrics(TaskPath::FailedReuse, false, 0, 0))
            .expect("baseline");
        assert_eq!(report.reuse_first_total_tokens, 10);
        assert_eq!(report.generate_first_total_tokens, 200);
        assert_eq!(report.attempt_total_tokens, 210);
        assert_eq!(report.measured_token_delta, None);

        let mut verified_reuse = metrics(TaskPath::ReuseFirst, true, 20, 10);
        verified_reuse.task_id = "task-a".into();
        let mut verified_generate = metrics(TaskPath::GenerateFirst, true, 20, 30);
        verified_generate.task_id = "task-b".into();
        assert_eq!(
            compare_baseline(
                verified_reuse,
                verified_generate,
                metrics(TaskPath::FailedReuse, false, 0, 0),
            )
            .expect("baseline")
            .measured_token_delta,
            None
        );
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
