//! Budgeted retrieval over already prepared compact cards.
//! Semantic retrieval and tokenization belong to replaceable adapters.

use crate::policy::{assess_reuse, AssetCandidate, ReusePolicy};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateCard {
    pub asset: AssetCandidate,
    /// Higher is better; producer must document its compatibility ranking.
    pub fit_rank: u16,
    /// Valid JSON compact card supplied by a typed serializer, never source code.
    pub card_json: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub max_items: usize,
    pub max_payload_bytes: usize,
    pub max_payload_tokens: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub ids: Vec<String>,
    /// Exact assembled JSON array; envelope overhead is a separate transport gate.
    pub payload_json: String,
    pub payload_bytes: usize,
    /// Whole payload tokenization, never a sum of per-card token counts.
    pub measured_payload_tokens: Option<usize>,
    pub rejected_ineligible: usize,
    pub skipped_for_budget: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetError {
    EmptyPayloadExceedsBudget,
    TokenCounterRequired,
    TokenMeasurementFailed,
}

/// Stable order: fit, then exact serialized bytes, then stable ID/revision.
/// Popularity is deliberately absent. Never equates byte counts with tokens.
/// `count_tokens`, when supplied, must measure the complete argument with the
/// request's named tokenizer. The transport must count its final envelope too.
pub fn select_cards(
    candidates: &[CandidateCard],
    policy: &ReusePolicy,
    now: u64,
    budget: Budget,
    count_tokens: Option<&dyn Fn(&str) -> Option<usize>>,
) -> Result<Selection, BudgetError> {
    let measure = |text: &str| -> Result<Option<usize>, BudgetError> {
        match count_tokens {
            Some(counter) => counter(text)
                .map(Some)
                .ok_or(BudgetError::TokenMeasurementFailed),
            None if budget.max_payload_tokens.is_some() => Err(BudgetError::TokenCounterRequired),
            None => Ok(None),
        }
    };
    let empty_tokens = measure("[]")?;
    if budget.max_payload_bytes < 2
        || match (budget.max_payload_tokens, empty_tokens) {
            (Some(maximum), Some(actual)) => actual > maximum,
            _ => false,
        }
    {
        return Err(BudgetError::EmptyPayloadExceedsBudget);
    }
    let mut ranked: Vec<&CandidateCard> = candidates
        .iter()
        .filter(|card| assess_reuse(&card.asset, policy, now).allowed())
        .collect();
    let rejected_ineligible = candidates.len() - ranked.len();
    ranked.sort_by(|left, right| {
        right
            .fit_rank
            .cmp(&left.fit_rank)
            .then_with(|| left.card_json.len().cmp(&right.card_json.len()))
            .then_with(|| left.asset.id.cmp(&right.asset.id))
            .then_with(|| left.asset.revision.cmp(&right.asset.revision))
    });
    let mut result = Selection {
        ids: Vec::new(),
        payload_json: "[]".into(),
        payload_bytes: 2,
        measured_payload_tokens: empty_tokens,
        rejected_ineligible,
        skipped_for_budget: 0,
    };
    for candidate in ranked {
        if result.ids.contains(&candidate.asset.id) {
            continue;
        }
        if result.ids.len() >= budget.max_items {
            result.skipped_for_budget += 1;
            continue;
        }
        let separator = if result.ids.is_empty() { "" } else { "," };
        // Check length before allocating the proposed payload.
        let byte_total = result
            .payload_bytes
            .checked_add(separator.len())
            .and_then(|total| total.checked_add(candidate.card_json.len()));
        if !byte_total.is_some_and(|total| total <= budget.max_payload_bytes) {
            result.skipped_for_budget += 1;
            continue;
        }
        let mut proposed = result.payload_json.clone();
        proposed.pop();
        proposed.push_str(separator);
        proposed.push_str(&candidate.card_json);
        proposed.push(']');
        let tokens = measure(&proposed)?;
        if match (budget.max_payload_tokens, tokens) {
            (Some(maximum), Some(actual)) => actual > maximum,
            _ => false,
        } {
            result.skipped_for_budget += 1;
            continue;
        }
        result.ids.push(candidate.asset.id.clone());
        result.payload_bytes = proposed.len();
        result.payload_json = proposed;
        result.measured_payload_tokens = tokens;
    }
    Ok(result)
}

use crate::policy::{assess_admission, AdmissionInput, VerificationEvidence};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedCard {
    pub card: CandidateCard,
    pub verification: Option<VerificationEvidence>,
    /// Descriptive ranking evidence. It never authorizes reuse.
    pub confidence_bps: Option<u16>,
    pub coverage_complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindStatus {
    Found,
    NoMatch,
    NeedsEvidence,
    BudgetTooSmall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindResult {
    pub status: FindStatus,
    pub selection: Selection,
    pub confidence_bps: Vec<(String, Option<u16>)>,
    pub coverage_complete: bool,
    pub limitations: Vec<String>,
}

pub fn select_indexed_cards(
    candidates: &[IndexedCard],
    policy: &ReusePolicy,
    now: u64,
    budget: Budget,
    count_tokens: Option<&dyn Fn(&str) -> Option<usize>>,
) -> Result<FindResult, BudgetError> {
    let mut admitted = Vec::new();
    let mut rejected = 0;
    for candidate in candidates {
        if assess_admission(AdmissionInput {
            asset: &candidate.card.asset,
            policy,
            verification: candidate.verification.as_ref(),
            now,
        })
        .allowed()
        {
            admitted.push(candidate.card.clone());
        } else {
            rejected += 1;
        }
    }
    let mut selection = select_cards(&admitted, policy, now, budget, count_tokens)?;
    selection.rejected_ineligible += rejected;
    let confidence_bps = admitted
        .iter()
        .map(|candidate| {
            (
                candidate.asset.id.clone(),
                candidates
                    .iter()
                    .find(|indexed| indexed.card.asset.id == candidate.asset.id)
                    .and_then(|indexed| indexed.confidence_bps),
            )
        })
        .collect::<Vec<_>>();
    let status = if selection.payload_bytes == 2 && budget.max_payload_bytes < 2 {
        FindStatus::BudgetTooSmall
    } else if selection.ids.is_empty() && rejected > 0 {
        FindStatus::NeedsEvidence
    } else if selection.ids.is_empty() {
        FindStatus::NoMatch
    } else {
        FindStatus::Found
    };
    let coverage_complete = candidates
        .iter()
        .filter(|candidate| selection.ids.contains(&candidate.card.asset.id))
        .all(|candidate| candidate.coverage_complete);
    let mut limitations = Vec::new();
    if rejected > 0 {
        limitations.push("some candidates failed admission evidence".to_owned());
    }
    if !coverage_complete && !selection.ids.is_empty() {
        limitations.push("selected candidate coverage is incomplete".to_owned());
    }
    Ok(FindResult {
        status,
        selection,
        confidence_bps,
        coverage_complete,
        limitations,
    })
}
