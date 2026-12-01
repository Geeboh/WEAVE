#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationOutcome {
    Passed,
    Failed,
    Blocked,
    Unsupported,
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxPolicy {
    pub max_wall_time_ms: u64,
    pub max_output_bytes: u64,
    pub allow_network: bool,
    pub allow_filesystem_write: bool,
    pub allow_untrusted_execution: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationRequest {
    pub subject_revision: String,
    pub plan_digest: String,
    pub tool: String,
    pub environment: String,
    pub tested_scope: String,
    pub policy: SandboxPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReceipt {
    pub verification_id: String,
    pub subject_revision: String,
    pub plan_digest: String,
    pub tool: String,
    pub environment: String,
    pub tested_scope: String,
    pub outcome: VerificationOutcome,
    pub limitations: Vec<String>,
}

pub fn admit_sandbox(request: &VerificationRequest) -> Result<VerificationReceipt, Vec<String>> {
    let mut blockers = Vec::new();
    if !is_digest(&request.subject_revision) {
        blockers.push("subject revision is invalid".to_owned());
    }
    if !is_digest(&request.plan_digest) {
        blockers.push("plan digest is invalid".to_owned());
    }
    if request.tool.trim().is_empty() {
        blockers.push("verification tool is required".to_owned());
    }
    if request.environment.trim().is_empty() {
        blockers.push("verification environment is required".to_owned());
    }
    if request.tested_scope.trim().is_empty() {
        blockers.push("tested scope is required".to_owned());
    }
    if request.policy.max_wall_time_ms == 0 || request.policy.max_wall_time_ms > 86_400_000 {
        blockers.push("wall-time bound is invalid".to_owned());
    }
    if request.policy.max_output_bytes == 0 || request.policy.max_output_bytes > 64 * 1024 * 1024 {
        blockers.push("output bound is invalid".to_owned());
    }
    if request.policy.allow_untrusted_execution {
        blockers.push("untrusted execution is not admitted by default".to_owned());
    }
    if !blockers.is_empty() {
        return Err(blockers);
    }
    let verification_id = format!(
        "verify:{}",
        digest(&format!(
            "{}\0{}\0{}\0{}",
            request.subject_revision, request.plan_digest, request.tool, request.tested_scope
        ))
    );
    Ok(VerificationReceipt {
        verification_id,
        subject_revision: request.subject_revision.clone(),
        plan_digest: request.plan_digest.clone(),
        tool: request.tool.clone(),
        environment: request.environment.clone(),
        tested_scope: request.tested_scope.clone(),
        outcome: VerificationOutcome::Incomplete,
        limitations: vec!["execution result is not claimed by admission".to_owned()],
    })
}

fn is_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn digest(value: &str) -> String {
    let mut state = [0u8; 32];
    for (index, byte) in value.bytes().enumerate() {
        state[index % 32] = state[index % 32]
            .wrapping_add(byte)
            .rotate_left((index % 8) as u32);
    }
    state.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> VerificationRequest {
        VerificationRequest {
            subject_revision: "a".repeat(64),
            plan_digest: "b".repeat(64),
            tool: "cargo-test".into(),
            environment: "offline-linux".into(),
            tested_scope: "unit:planner".into(),
            policy: SandboxPolicy {
                max_wall_time_ms: 10_000,
                max_output_bytes: 1_000_000,
                allow_network: false,
                allow_filesystem_write: false,
                allow_untrusted_execution: false,
            },
        }
    }

    #[test]
    fn sandbox_admission_is_bounded_and_incomplete_until_execution() {
        let receipt = admit_sandbox(&request()).expect("admit");
        assert_eq!(receipt.outcome, VerificationOutcome::Incomplete);
        assert!(receipt.limitations[0].contains("not claimed"));
    }

    #[test]
    fn untrusted_execution_and_missing_bounds_block() {
        let mut request = request();
        request.policy.allow_untrusted_execution = true;
        assert!(admit_sandbox(&request).is_err());
        request.policy.allow_untrusted_execution = false;
        request.policy.max_output_bytes = 0;
        assert!(admit_sandbox(&request).is_err());
    }
}
