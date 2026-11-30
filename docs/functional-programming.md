# Functional Reusability: WEAVE-FP-001

## 1. Binding design rule

All code admitted to the curated reuse catalogue must comply with the applicable functional-programming contract. The discovery inventory may retain original code that does not comply, so that it can be inspected and transformed. It must not appear in OMP's default trusted reuse results as though it already satisfies the standard.

Functional compliance means explicit data and dependencies, deterministic pure logic, immutable observable inputs, cohesive composition, and separately declared effects. It does not mean every function uses recursion, currying, or a higher-order abstraction. It does not mean I/O ceases to exist. These are WEAVE design requirements, not an assertion that static tooling can prove arbitrary programs pure.

There are three admitted roles:

| Role | Contract | Example |
|---|---|---|
| Pure atom | Same explicit inputs/environment contract, same result; no external effects or observable mutation | Parse validated bytes into a structured result |
| Composition/capsule | Explicit composition of admitted pieces; declares the combined contract and any effect boundary | Config validation plus migration planning |
| Effect adapter | Implements a narrowly scoped effect port; never labelled pure | Read a file, atomically replace it, call a service |

A capsule containing an adapter is effectful at its external boundary. An adapter is eligible only under the controlled-effects portion of FP-001, not as an exception that lets arbitrary imperative code masquerade as a pure atom. OMP receives this distinction in the compact contract.

## 2. The contract checklist

Every candidate declares input/output types or schemas, preconditions, postconditions, error forms, supported environments, required dependencies, resource assumptions, and observables relevant to compatibility. State includes a pure function's return value and any language-specific semantics such as exceptions, ordering, ownership, and aliasing.

Pure cores must:

- Receive time, randomness, configuration, locale and environment-dependent data as explicit values or state transitions.
- Avoid reading process globals, network/filesystem/database state, ambient credentials and hidden caches.
- Avoid mutation observable by callers, shared globals and other operations.
- Return errors as a documented result or preserve an explicitly documented language error contract.
- Declare integer/overflow, floating-point, Unicode, serialization and ordering assumptions when these affect results.
- Compose through contracts small enough to understand without rediscovering the whole project.

Internal mutation in an implementation language can be observationally pure when ownership prevents it from escaping. If allowed by the selected profile, this needs explicit evidence; the default style prefers immutable data. A `frozen` wrapper does not establish deep immutability of nested lists/maps. A function accepting an injected callback is not pure if the callback performs effects.

Totality is an aspiration and an explicit supported-domain property, not an unsupported universal promise. Define invalid-input behaviour, termination/resource limits, and partial operations. Pure code can still loop forever or exhaust memory. Likewise, a deterministic command string can still be unsafe when an interpreter later executes it.

## 3. Transform before promotion

Functionalization preserves the original source snapshot and creates a derived candidate. It must never rewrite the harvested project merely because the candidate appears useful.

1. Characterize the existing contract and observable behaviour, including errors and mutation relied on by callers.
2. Identify hidden dependencies, shared state, effects and inseparable language/runtime constraints.
3. Extract pure transformations and define typed effect plans/ports.
4. Implement adapters with explicit capabilities and error/idempotency behaviour.
5. Compare the candidate with the intended contract and relevant original behaviour.
6. Publish evidence and unresolved differences; promote only under applicable gates.

Some transformations intentionally change the contract. Removing input mutation from a function whose callers expect mutation is a migration, not a behaviour-preserving cleanup. Record a breaking revision, consumer migration recipe, and tests. If extraction cannot preserve essential behaviour, keep the source as a noncompliant discovery and explain the blocker.

## 4. A pattern to standardize

Separate `plan_change(current_snapshot, desired_state, policy)` from `execute_plan(plan, capabilities)`.

The planner is pure and returns typed operations, preconditions and expected outcomes. The executor checks permissions, verifies the current preconditions, applies allowed operations and emits receipts. The plan is data; it is not a shell script accepted from an untrusted source.

For a file update, the plan names a permitted project-relative path, the expected preimage digest, the replacement object, and recovery metadata. The executor revalidates root containment, symlinks and preimage at use time. It stages writes and records actual effects. The planner's purity does not create a filesystem transaction.

This pattern applies to template rendering, project reconciliation, deployment, settings changes, backup retention, and migrations. A process can be deterministic in deciding what to do while still needing careful handling of failures in doing it.

## 5. Evidence and verification

Start with syntax/effect checks, resolved dependency analysis, lint/type checks, and explicit review of unresolved calls. Use representative contract/regression tests, property-based tests, fuzzing, and differential tests where they answer a concrete risk. Selected critical algorithms may use formal methods with the assumptions and proof scope recorded.

A purity assessment reports `declared`, `statically_assessed`, `tested`, or `formally_proved` evidence as appropriate; it must not manufacture the strongest status merely from absence of known effects. A language without enough semantic support remains uncertain. Runtime observations are bounded to the tested execution and cannot prove the absence of every effect.

Tests should independently encode behaviour. Generating implementation and “proof” from the same model proposal is not sufficient. Keep trusted regression/property fixtures and security invariants separate from candidate-generated tests. For pure logic, include repeatability, input nonmutation/alias checks, boundary cases, resource ceilings, and supported-platform consistency.

## 6. Atomicity and security

“Atomic” in the reuse model means a cohesive independent building block. Transactional atomicity, concurrency safety, and rollback are separate properties with separate mechanisms. A pure function can return confidential information, implement faulty cryptography, validate paths incorrectly, or be a denial-of-service vector. FP reduces reasoning complexity; it is not a 100% security guarantee.

This correction is mandatory in product copy, badges, adoption decisions, and remediation policy. The functional standard works with security, provenance, verification and recovery standards. It cannot waive them.

## 7. Non-code and mixed assets

Text, Markdown, CSS, HTML, schemas, images and configuration are still first-class reusable assets. Apply relevant structure/content/schema/accessibility/security checks instead of declaring them pure functions. Executable embedded code receives the code contract. A Markdown installer command, HTML handler or template expression must not escape analysis simply because its container is a document.

For conversion across languages, retain one behavioural contract and explicitly map semantics, errors, numeric types, encoding and platform constraints. Keep the target implementation experimental until supported checks pass. For caching pure results, keys include implementation revision, complete explicit inputs, configuration/contract and relevant runtime assumptions; secret or user-specific data cannot cross access scopes.
