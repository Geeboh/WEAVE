//! Immutable transition planning. Boundary services persist accepted events with
//! compare-and-swap sequencing; these functions never change a running job.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    AwaitingApproval,
    Verifying,
    Succeeded,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobMode {
    ReadOnly,
    Candidate,
    Apply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Start,
    RequestApproval,
    Approve { scope_matches: bool, inputs_fresh: bool },
    BeginVerification,
    Complete { checks_passed: bool },
    Fail,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionError {
    Terminal,
    InvalidTransition,
    ApprovalInvalid,
    VerificationRequired,
}

/// Apply jobs must pass the approval state (which may use standing policy),
/// then verify. This machine does not grant authorization or execute effects.
pub fn transition(
    state: JobState,
    mode: JobMode,
    event: Event,
) -> Result<JobState, TransitionError> {
    use Event::*;
    use JobState::*;
    if matches!(state, Succeeded | Failed | Cancelled) {
        return Err(TransitionError::Terminal);
    }
    match (state, event) {
        (_, Fail) => Ok(Failed),
        (_, Cancel) => Ok(Cancelled),
        (Queued, Start) if mode == JobMode::Apply => Ok(AwaitingApproval),
        (Queued, Start) => Ok(Running),
        (Running, RequestApproval) => Ok(AwaitingApproval),
        (
            AwaitingApproval,
            Approve {
                scope_matches: true,
                inputs_fresh: true,
            },
        ) => Ok(Running),
        (AwaitingApproval, Approve { .. }) => Err(TransitionError::ApprovalInvalid),
        (Running, BeginVerification) => Ok(Verifying),
        (Running, Complete { checks_passed: true }) if mode == JobMode::ReadOnly => {
            Ok(Succeeded)
        }
        (Verifying, Complete { checks_passed: true }) => Ok(Succeeded),
        (Verifying, Complete { checks_passed: false }) => Ok(Failed),
        (Running, Complete { .. }) => Err(TransitionError::VerificationRequired),
        _ => Err(TransitionError::InvalidTransition),
    }
}
