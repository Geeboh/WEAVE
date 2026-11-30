# Agent and ecosystem integrations

## Contract boundary

WEAVE is independently useful. Integrations call a versioned API and shared operation layer; they never read its SQLite tables or mutate object files directly. Its canonical records remain local and portable. A companion's absence must not block source inventory, browsing, retrieval or recovery.

The detailed bounded tool/result protocol is in [agent protocol](agent-protocol.md). This document specifies behaviors and ownership. Proposed commands below are design targets; capabilities advertise only implemented operations. The roadmap pins when each behavior becomes usable.

## OMP workflow

An OMP task begins with a capability lookup when its effective reuse policy requires one. The lookup includes task intent, project/environment constraints, relevant standards, expected language/runtime, maximum results and a response budget. WEAVE returns small candidate cards with stable IDs, pinned revisions, contract summaries, compatibility, verification scope, license state, coverage and evidence handles.

The agent can then resolve a candidate, retrieve a contract/schema, request an integration plan or fetch a bounded excerpt. The server carries out supported deterministic rendering and patch preparation without forcing the full implementation through the model. Unsupported transformations remain explicit work items, not guessed server capabilities.

A reuse decision records the selected asset or the reason for new work. “No suitable match,” “incomplete/stale index,” “insufficient evidence” and “service unavailable” are different outcomes. A strict policy must have an honest documented fallback; it cannot force an unsuitable or insecure dependency merely to raise a reuse metric.

## Command surface

The proposed extension registers one `weave` command and parses its subcommands. The human-facing notation is `/weave <subcommand>`; do not register a literal slash in the extension command name.

| Proposed command | Behavior | Earliest milestone |
|---|---|---|
| `/weave harvest [source]` | Preview or harvest the approved current root/folder/source; report coverage. | M2 for local folders; more source adapters in M4 |
| `/weave find <capability>` | Bounded search of suitable assets with exact/structural/semantic evidence. | M2 |
| `/weave assess [root]` | Read-only inventory and reuse/standards opportunity report. | M2 |
| `/weave reconcile [root]` | Compare project and relevant library variants; create a pinned remediation plan. | M3 |
| `/weave plan [assessment]` | Resolve selected findings into an actionable staged integration plan. | M3 |
| `/weave apply <plan>` | Apply authorized selected changes after revalidating preconditions. | M3 |
| `/weave verify <operation>` | Run applicable contracts/checks and report precise verification scope. | M3 |
| `/weave rollback <integration>` | Plan and perform conflict-aware reversal of a WEAVE-managed integration. | M3 |
| `/weave status` | Summarize project, source, active jobs, capability availability and next action. | M2 |
| `/weave reuse-first` | Inspect/set reuse policy within authorized configuration scope. | M2 |

Matching CLI commands use the same backend; command flags are versioned and tested before documentation calls them executable. Additional template/find/schema/instantiate actions can be exposed through generic operation dispatch or lazy tool discovery, rather than permanently loading dozens of verbose tool descriptions into every model context.

## OMP compatibility

The integration must use supported `ExtensionAPI` entry points such as `registerCommand` and `registerTool`, declare its tested host range and avoid volatile internal UI imports. The official extension documentation inspected for this package is pinned at [OMP commit e69e49b8ef78e8f1d00256c78196fdff76c123b1](https://github.com/can1357/oh-my-pi/blob/e69e49b8ef78e8f1d00256c78196fdff76c123b1/docs/extensions.md). This is an integration reference, not evidence that the user's installed OMP version has that exact API.

During M2, inspect the actual installed host/package exports, select and pin the supported host version range, run a minimal extension load test, register a command/tool fixture and exercise install/update/uninstall. Root imports are preferred. Do not bundle a second OMP runtime or deep-import theme helpers to make a sample appear to work. An unsupported host version produces a useful compatibility message and a documented fallback such as the CLI/MCP interface.

## Reconcile: update a codebase from the library

1. Resolve the selected source root, current repository revision, working-tree state and configuration.
2. Build/reuse a scoped inventory and capability map without modifying the project.
3. Retrieve relevant approved alternatives and applicable standards; avoid sending every library implementation to a model.
4. Compare contracts, dependencies, license obligations, resource/performance evidence and context constraints.
5. Rank findings by actual relevance and benefit, with risk and evidence grade.
6. Create a plan pinned to source hashes, library/standard/template revisions and analyzer/settings versions.
7. Prepare only selected changes in a separate worktree or equivalent staging area.
8. Validate the resulting dependency closure and execute permitted checks in an isolated runner.
9. Recheck preconditions before an authorized apply; preserve unrelated changes and journal reversals.
10. Return a compact outcome with changed paths/counts, check results, unresolved risks and evidence/recovery handles.

Each finding states whether improvement is demonstrated, plausible or unassessed. A newer canonical pointer is not by itself a migration reason. A comparison that cannot establish compatibility is an investigation task. Dry run does not mutate target source or install dependencies.

A plan includes explicit conflict groups: mutually exclusive variants, shared changed files and dependency/order constraints. Applying one selected change must invalidate or recompute conflicting planned changes. The rollback engine checks expected post-images and stops on unrelated edits; reversibility is not permission to overwrite work.

## Context profiles and measurements

| Profile | Default information |
|---|---|
| Planner | Capability matches, constraints, coverage, standards and small evidence summaries. |
| Implementer | Pinned contract, parameters, integration recipe, selected diffs and relevant dependencies. |
| Verifier | Check definitions, environment, expected properties, resource limits and evidence locations. |
| Documenter | Approved usage examples, normalized configuration schema and attribution. |

Profiles set defaults but cannot hide required uncertainty or security restrictions. `max_results`, response budgets, cursors and evidence retrieval remain explicit. Compact responses should be machine-readable and reproducible. Token counts must be measured where available; byte/character estimates are labelled and use the actual tokenizer when exact limits matter.

The cost ledger includes WEAVE's own model calls. Budget exhaustion ends a job with a useful partial result and next action, not an infinite retry loop. A repeated identical failed plan can reuse the previous failure evidence until a material dependency changes.

## Optional companion integrations

These are planned interoperability contracts, not assertions that the companions already implement them.

| Companion | WEAVE provides | Companion retains responsibility for |
|---|---|---|
| CANOPY | Versioned capability/health discovery, project adoption/coverage metrics, job progress, deep links and scoped operation calls. | Cross-project dashboard presentation and navigation. |
| NOESIS | Evidence-linked lessons, rejected experiments, adoption outcomes and reusable asset references. | Broader project learning and memory synthesis. |
| FAR | Pinned findings, remediation candidates, contracts and verification evidence. | Its audit/remediation orchestration and user-facing audit policies. |
| Documenter | Approved asset contracts, schema, examples, attribution and template lineage. | Human-facing documentation generation and style management. |
| Embercache | Content/context fingerprints and reusable analysis/cache observations. | Shared caching where its contract is compatible; WEAVE still works with its own local cache. |
| Tersio / context tools | Small typed responses and cost/coverage metadata. | Their context compression or agent-efficiency role; no hard runtime dependency. |
| Context7 / grounded docs | Versioned external dependency documentation references when needed. | External documentation retrieval; harvested code remains separately attributed. |
| Semantic LSP tools | A scoped semantic adapter boundary and analysis fingerprints. | Language-server execution, supported language semantics and version-specific diagnostics. |

### CANOPY handoff

Expose a small discovery document from the authenticated versioned API containing service identity, instance ID, API versions, actual implemented capabilities, dashboard URL, health, auth method and event support. CANOPY may discover this through configured endpoints or a documented local registration mechanism. Discovery must not broadcast credentials or source metadata.

Use semantic versioning for the integration contract, stable operation IDs and tolerant readers for additive fields. Each response carries an API/schema version. Breaking changes require a negotiated new version and migration period. Consumers pin the version they use; providers can support two versions during migration. Contract fixtures and consumer/provider tests prevent manual synchronization work from becoming routine.

Job events carry event ID, operation ID, project ID, sequence/time, state and a compact summary. Support cursor-based catch-up and idempotent handling; a lost event is recovered by querying authoritative job state. Polling is an acceptable first implementation before streaming. A dashboard deep link is convenience, not permission to execute an operation.

CANOPY can expose all declared features through the public operations API when configured and authorized. WEAVE retains enforcement and canonical settings. Do not maintain a second editable copy of its configuration in CANOPY. A companion may render schema-driven controls but submits changes to WEAVE and displays the effective returned state.

## Diagnostic requirements

Every operation emits structured events for initialization, normalized/redacted configuration, stage start/end, progress, resource/throughput observations, warnings, retries, errors, cancellation, recovery and shutdown. Include job/session/correlation IDs, asset/source IDs when permitted, monotonic duration plus UTC timestamps, tool versions and error codes. Do not log raw secrets, full source or excluded webpage text by default.

Diagnostic bundles include a manifest, permitted settings snapshot, capability/tool versions, selected JSONL logs, job/evidence references and reproduction instructions. The user can review scope and redaction before sharing. A diagnostic bundle is not a full backup and should not silently include the entire library.

The ZIP self-analysis command reads archive members through bounded streams without extraction to disk. It validates entry counts/sizes, path names, compression limits and record lengths; parses JSONL incrementally; tolerates explicit unsupported records; correlates timestamps/correlation IDs; identifies missing stages, retries, stalls and failure sequences; and compares runs/build versions. Human-readable findings link to source records and distinguish heuristic suspicion from confirmed causality. Untrusted content is never executed or treated as a prompt.

## Minimal integration acceptance

The first OMP release must demonstrate one local harvest, a compact suitable-match query, contract retrieval, a successful permitted reuse, an explicit no-match/incomplete-index outcome and a read-only codebase assessment. Later releases add planning/apply/rollback. Each integration is tested with a missing companion, an unsupported protocol version, expired credentials, a stale source revision and an interrupted job. Feature discovery must tell the truth in all cases.

## Documentation upkeep and progress reporting

The promotional brochure is a versioned build artifact whose content source and status marker are committed alongside the roadmap. A milestone change requires review of the actual task evidence, status update and regeneration of the brochure. The generated document must distinguish planned features from implemented behavior. A missing compiler/test run or unverified claim remains explicit; a successful documentation check is not product qualification.

A scheduled documentation review may read repository activity, compare the authoritative ledger to committed evidence and update only the documentation/status assets authorized for that schedule. It must not infer completion solely from commit titles, autonomously deploy a release, change application code or widen its own authority. When evidence is insufficient, preserve the previous completion state and report the uncertainty. The schedule and its execution are managed outside the WEAVE runtime unless a later implemented integration explicitly takes ownership.
