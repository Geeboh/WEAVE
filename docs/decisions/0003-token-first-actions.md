# ADR 0003: Small agent surface and work outside model context

Status: accepted.

## Context

The prime directive is to reduce total agent tokens. Returning many long tool descriptions, entire source files and repeated progress/log payloads can erase reuse savings.

## Decision

Use a compact discovery/action surface with progressive details and immutable references. Expose commonly needed operations directly; expose rich administration through a bounded operation catalogue rather than registering every feature as a permanently verbose tool. Use deterministic templates, analysis and patches before model generation. Keep source and large evidence behind explicit retrieval.

Measure actual serialized requests/results, prompt/tool schema overhead, background model work, failed attempts, retries and integrations. Tokenizer/model identity accompanies measurements; unmeasured savings are estimates. Budgets may not truncate away material incompatibilities, safety status or evidence limitations.

## Consequences

Bridge needs contracts, output-size tests, batched/idempotent calls and a compact error model. Future integrations can reuse the API without copying business logic. Full task success and verified reuse are the performance criteria, not low token count achieved by omitting required work.
