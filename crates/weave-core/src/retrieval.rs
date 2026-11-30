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
