# Evolution, synthesis, Workshop and Sentinel

## 1. Preserve experience; improve for a stated context

WEAVE grows when new sources, benchmark results, user feedback or successful adoptions reveal a better implementation. “Newer” is a discovery signal, not proof of superiority. Compare correctness, security, clarity, simplicity, maintainability, performance, memory, portability, licensing and integration cost separately.

Preferred variants are selected for a declared environment and objective. A small readable implementation can remain the default while a faster specialized one serves a known workload. Preserve the previous version, comparison evidence, attribution and why a trade-off was accepted. Stars/ratings are opinion signals, while tested properties and vulnerabilities are evidence; neither should impersonate the other.

## 2. Common improvement pipeline

All improvement actions operate on pinned immutable revisions and create candidate revisions:

1. Find related assets and retrieve existing experiments to avoid repeating failed work.
2. Define the proposed advantage, preserved behavioural contract, workload, cost budget and acceptance gate.
3. Generate a candidate with deterministic recipes first; use a model only where needed and authorized.
4. Record all parents and each parent's contribution, including mixed provenance/licenses.
5. Verify against trusted tests, policy and target environment; compare resource costs and intended benefits.
6. Promote within an allowlisted policy, keep as a variant, or reject with evidence.
7. Create separate adoption plans for interested consumers; do not mutate their pinned versions.

An experiment identity includes parents, recipe/model version, input/settings/dependency fingerprints, benchmark definition and target environment. Reuse valid results and stop retries after the configured budget. A later tool/rule change can justify a new experiment without erasing the old one.

## 3. Workshop actions

| Action | What it may claim after validation |
|---|---|
| Clean | Formatting/lint/import cleanup with required behaviour checks |
| Simplify | Reduced measured/documented complexity or duplication while preserving the intended contract |
| Optimize | Workload-specific improvement supported by benchmark evidence |
| Modernize | Adoption of a supported idiom/API with compatibility/migration evidence |
| Harden | A named security invariant or failure mode is addressed within the checks' scope |
| Functionalize | Pure core/effect boundary contract is satisfied at the reported evidence level |
| Convert language | Target implementation satisfies a mapped contract under supported tests |
| Convert template | Variability has an explicit validated schema and reproducible renderer |

The UI provides one initiating action, then shows progress, diff, evidence, limitations and candidate status. “One button” does not mean silent replacement of the approved revision. Existing policy can authorize qualified autopromotion without repeated prompts; unresolved scope stays blocked with a useful reason.

## 4. Synthesis operations

Merge compatible improvements; recombine strategies; generalize variation into parameters; specialize for an environment; decompose a large feature; compose atoms into a capsule; unify a duplicate family; or transplant a capability to a new platform/language. These actions share the improvement pipeline.

A synthesis DAG records parent revision and contributed file/range/semantic role. Some inputs are reference-only ideas; others supply actual implementation. Preserve that distinction. Do not deduplicate licenses by choosing a convenient parent, remove notices, or assume AI rewriting eliminates source obligations. Incompatible rights or unverifiable semantics block the corresponding reuse/promotion, while metadata remains available for investigation.

Language conversion compares integer/overflow behaviour, floating point, Unicode, ordering, errors, ownership/lifetimes, async/concurrency, standard-library behaviour and platform APIs. No automatic “equivalent” label follows from compiling the output. Unsupported dependencies/effects produce a partial/experimental result with a migration requirement.

## 5. Challenge Bench, gap map and ledger

Challenge Bench runs repeatable, bounded comparisons of candidate and incumbent on the same pinned environment. Include warm/cold states, realistic input sizes, adversarial cases, memory, distributions/uncertainty and a predefined improvement threshold. Performance noise must not cause repeated version churn. Track regressions outside the headline metric.

The knowledge-gap view prioritizes capabilities repeatedly implemented or searched unsuccessfully, high-cost agent tasks, inconsistent standards and failed reuse. It should recommend extraction or consolidation where expected future value is greatest. Do not continuously rewrite low-demand assets just because an idle model is available.

The evolution ledger stores successful and failed experiments, reasons, benchmark conditions, decisions, promotions, consumer outcomes and rollbacks. AI notes carry producing model/agent, time, input scope, confidence method and evidence. Users can comment separately and resolve/dispute an observation without altering immutable history.

## 6. Sentinel scope and cadence

Sentinel watches source patterns, dependency advisories, secret exposure, license changes, unsafe templates, functional drift and expired verification. Use specialist tools through adapters: for example OSV-Scanner for dependency vulnerability inputs and ScanCode for source/rights metadata [R10, R11 in references]. Scanner output is a finding with scope and limitations, not a certification.

Default target cadence: incremental checks on changes, nightly changed-asset/security refresh, weekly bounded reconciliation, and targeted rescans for relevant new advisories. These are proposed product schedules, not ChatGPT automations created by this package. All schedules obey privacy/egress controls, resource budgets and offline behaviour. Display advisory freshness and last successful run; offline stale data cannot claim current security clearance.

Scan discovery records and curated assets with different consequences. A vulnerable discovery does not become trusted because its repair job succeeded. A newly affected approved asset can be removed from recommendations immediately while history remains readable to authorized users.

## 7. Autonomy policy

| Mode | Allowed behaviour |
|---|---|
| Observe | Analyze and report; no repair candidate generated |
| Candidate | Generate isolated fixes and verify; do not change preferred/adopted versions |
| Promote | Promote allowlisted narrow fixes after complete policy gates |
| Deploy | Apply specified change classes only to opted-in consumers, with their test/rollback policy |

Begin with Candidate mode. Promotion/deployment scope is an explicit configuration contract, not a model's judgment about whether the user would probably approve. Previously granted authorization persists within its scope; the implementation should not interrupt on routine work already covered by policy.

At minimum, automated promotion requires current source/dependency/policy pins, complete relevant functional/security checks, an independent trusted regression/security fixture, satisfied provenance/rights rules, compatible contracts, retained recovery evidence, and a change class permitted by policy. Authentication, authorization, cryptography, public API changes and data migrations require a stricter path unless a specifically established policy governs that exact class.

## 8. Remediation and rollback limits

A fix is accepted for the named finding only after the exploit/regression condition and contract tests behave as intended. Candidate-generated tests complement, but do not replace, independent fixtures. Failure or uncertainty keeps the candidate out of recommendations; the incumbent's existing finding remains visible rather than magically resolved.

A rollback is a new audited selection or consumer change. Restoring a known vulnerable revision does not restore its old “safe” badge. Current revocations/findings and deny rules remain effective after restoring old catalogue state. Irreversible external effects may need compensating actions rather than rollback; describe this in the plan.

The system must never claim functional programming, a signature, a passing test suite, or an automated patch makes remediation 100% safe. FP and verification reduce uncertainty; scoped effects, staged adoption, monitoring and tested recovery contain remaining risk.
