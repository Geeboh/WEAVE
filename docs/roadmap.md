# Build roadmap and release gates

The machine-readable source is [bootstrap/roadmap.json](../bootstrap/roadmap.json). [bootstrap/status.json](../bootstrap/status.json) records actual progress. This document specifies intended delivery; its milestone descriptions do not claim implementation. Package version `1.0.0` and product version `0.0.0` are deliberately separate.

## Delivery strategy

Build a modular monolith, a canonical local store and a narrow end-to-end reuse workflow before broad autonomous features. M1 delivers persistence with basic backup/recovery. M2 is the first useful agent-focused release. Later milestones enrich the same model; they must not require a new catalogue or independent policy engine.

Versions below are planned release targets, not existing GitHub releases. A version tag is created only when its gates have executed evidence. The lifecycle script is introduced with the first packaged alpha, then expanded as server/dashboard capabilities become real. There are no arbitrary calendar promises: each milestone depends on its predecessor's capability and evidence.

| Milestone | Planned release | Outcome |
|---|---|---|
| M0 | `bootstrap-1.0.0` | Bootstrap and build qualification |
| M1 | `0.1.0-alpha.1` | Persistent catalogue, LAN explorer and recovery |
| M2 | `0.1.0-alpha.2` | OMP reuse-first vertical slice |
| M3 | `0.2.0-alpha.1` | Standards, templates and controlled reconciliation |
| M4 | `0.3.0-alpha.1` | Universal harvest and semantic intelligence |
| M5 | `0.4.0-alpha.1` | Workshop and conversion |
| M6 | `0.5.0-beta.1` | Sentinel, evolution and synthesis |
| M7 | `0.6.0-beta.1` | Portable Vault and disaster recovery |
| M8 | `1.0.0` | Ecosystem integration and stable release |

## Progress discipline

A milestone is `planned`, `in_progress` or `done`. `done` requires evidence for all of its exit gates, a reviewed requirement disposition and the exact committed revision. A blocker is recorded with its narrow cause, affected gate, attempted recovery and next action. It is not erased by making the task smaller without updating the contract.

Within a milestone, implement the dependency graph in order and split tasks into bounded steps as evidence requires. Stable task IDs must not be recycled after publication. Every implementation step should have a concrete output and a meaningful check. Do not mirror implementation lines with low-value tests or spend tokens repeatedly running unrelated suites. Run broader gates when a real cross-cutting change warrants them.

Use a separate task branch/worktree for independent contributors, preserve unrelated local changes and stage only intended files. Keep commits coherent and explanatory. Parallelize tasks with disjoint ownership and compatible dependencies; integrate against the current base and inspect the combined result. No force push or history rewrite is implied by a general implementation prompt.

Once a milestone is complete, update the status/next-task record, regenerate the progress brochure, refresh the package manifest through the documented script and rerun relevant checks. The brochure's “We are here” marker follows authoritative status, never a hard-coded calendar estimate.

## M0 — Bootstrap and build qualification

Planned target: `bootstrap-1.0.0`. Dependencies: none.

### Goals

- Consolidate source requirements and correct planning contradictions.
- Validate contracts, examples, links and starter components.
- Preserve an honest boundary between specifications and implemented features.
- Keep the three-page brochure and roadmap marker reproducible from committed status.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M0-T01` | Qualify repository, manifest and contract fixtures | M0 entry gate |
| `M0-T02` | Review requirements, ADRs and acceptance traceability | M0-T01 |
| `M0-T03` | Record baseline evidence and open M1 | M0-T02 |

### Exit gates

- Pack verifier passes against the exact committed tree.
- Runnable starter tests pass; unavailable toolchain checks are explicitly recorded.
- Traceability contains no orphan requirement or acceptance ID.
- The generated overview matches authoritative status and never claims planned work is implemented.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## M1 — Persistent catalogue, LAN explorer and recovery

Planned target: `0.1.0-alpha.1`. Dependencies: M0.

### Goals

- Build SQLite/CAS migrations and operation journals.
- Register allowed source roots and inventory mixed local files without executing them.
- Ship basic authenticated LAN explorer, metadata, social feedback and source coverage.
- Protect valuable state with consistent backup and isolated restore tests.
- Provide the version-pinned lifecycle script for the first packaged alpha; expand service/UI lifecycle as those components arrive.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M1-T01` | Implement canonical store, migrations and immutable revisions | M1 entry gate |
| `M1-T02` | Implement scoped configuration, auth and operation lifecycle | M1-T01 |
| `M1-T03` | Implement allowed-root inventory, hashes and coverage | M1-T02 |
| `M1-T04` | Build shared data explorer and source/asset detail pages | M1-T03 |
| `M1-T05` | Add stars, ratings, comments, lifecycle and project summaries | M1-T04 |
| `M1-T06` | Implement diagnostics, doctor, consistent backup and restore drill | M1-T01, M1-T02 |
| `M1-T07` | Package version-pinned install/update/uninstall/rollback artifacts | M1-T02, M1-T06 |
| `M1-T08` | Qualify the persistent alpha against failure fixtures | M1-T05, M1-T06, M1-T07 |

### Exit gates

- Local corpus inventory is resumable, deterministic and source-bound.
- Search/filter/sort/group and saved views work for exposed collections.
- Private source is inaccessible without authorization.
- Crash consistency and basic backup/restore drill pass.
- Install/update/uninstall/rollback pass valid, corrupt and failed-upgrade fixtures with user data preserved.
- AC-097 remains a final-product UAT gate, not a development-cycle exit gate. Current-cycle waiver decisions belong in `bootstrap/status.json`.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## M2 — OMP reuse-first vertical slice

Planned target: `0.1.0-alpha.2`. Dependencies: M1.

### Goals

- Add one verified language pipeline: choose TypeScript/JavaScript first, Python next by adapter coverage.
- Admit bounded pure code assets with reusable contracts and honest evidence.
- Ship bounded find/get/assess, OMP/MCP capability discovery and token accounting.
- Complete a measured reuse task end-to-end without generating duplicate implementation.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M2-T01` | Add syntax extraction, fingerprints and candidate families | M2 entry gate |
| `M2-T02` | Implement FP admission contract and verification records | M2-T01 |
| `M2-T03` | Implement indexed retrieval, confidence and bounded responses | M2-T02 |
| `M2-T04` | Expose CLI/MCP/OMP find/get/assess/status and reuse policies | M2-T03 |
| `M2-T05` | Implement token ledger, budgets and baseline task harness | M2-T04 |
| `M2-T06` | Qualify the first useful release and self-harvest supported code | M2-T05 |

### Exit gates

- Compact lookup returns compatible verified assets and explicit coverage.
- Unsupported analysis remains unknown, never certified pure.
- Agent source retrieval is progressive and all backend model calls are accounted for.
- The benchmark compares equivalent verified work and includes failed reuse.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## M3 — Standards, templates and controlled reconciliation

Planned target: `0.2.0-alpha.1`. Dependencies: M2.

### Goals

- Make executable standards and schema-driven templates reusable assets.
- Provide codebase comparison, pinned remediation plans and conflict-safe staged adoption.
- Add diagnostic ZIP self-analysis and sandboxed validation.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M3-T01` | Implement standard packs, resolution, exceptions and drift | M3 entry gate |
| `M3-T02` | Implement template schemas, rendering and provenance | M3-T01 |
| `M3-T03` | Implement reconciliation planning and structural recipes | M3-T01, M3-T02 |
| `M3-T04` | Implement staged application, integration journal and rollback | M3-T03 |
| `M3-T05` | Implement sandbox verification and diagnostic archive analyzer | M3-T03 |
| `M3-T06` | Qualify project-starter and update-from-library workflows | M3-T04, M3-T05 |

### Exit gates

- OMP plugin release standard has a real passing and failing fixture.
- Template classification/rendering reject dangerous substitutions and preserve edited outputs.
- Reconcile/apply/verify/rollback handle stale sources and interrupted operations.
- ZIP analysis runs without writing untrusted archive entries to disk.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## M4 — Universal harvest and semantic intelligence

Planned target: `0.3.0-alpha.1`. Dependencies: M3.

### Goals

- Expand source adapters beyond local inventory.
- Add selective web extraction and archive/package containment.
- Enrich syntax with symbols, references, graph evidence and dependency closure.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M4-T01` | Implement upload/archive/package adapters and strict containment | M4 entry gate |
| `M4-T02` | Implement pinned Git/GitHub refs and history adapters | M4-T01 |
| `M4-T03` | Implement webpage/site selection and crawl profiles | M4-T01 |
| `M4-T04` | Implement notebook/document/schema adapters | M4-T01 |
| `M4-T05` | Implement SCIP/LSP enrichment and graph normalization | M4-T02 |
| `M4-T06` | Implement extraction closure, capsules and graph explorer | M4-T05 |
| `M4-T07` | Qualify cross-source harvest/resume and coverage | M4-T03, M4-T04, M4-T06 |

### Exit gates

- Web content exclusion is verified across every durable output.
- Archive/URL resource and network-boundary cases pass.
- Each adapter publishes support level, tool versions and coverage.
- Graph views expose evidence and unresolved edges.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## M5 — Workshop and conversion

Planned target: `0.4.0-alpha.1`. Dependencies: M4.

### Goals

- Implement functionalization and scoped clean/simplify/modernize/harden jobs.
- Add optimization comparisons and contract-based language conversion.
- Preserve all sources, outputs and transformations.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M5-T01` | Implement functionalization recipes and effect adapters | M5 entry gate |
| `M5-T02` | Implement workshop job runners and comparison reports | M5-T01 |
| `M5-T03` | Implement reproducible benchmark comparison | M5-T02 |
| `M5-T04` | Implement first two-language conversion contract runner | M5-T01 |
| `M5-T05` | Qualify workshop promotion and recovery | M5-T03, M5-T04 |

### Exit gates

- Behavior/contract changes are explicit and candidates are never mislabeled proven.
- Benchmark conditions and variance accompany optimization claims.
- Cross-language tests include error, numeric and encoding edge cases.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## M6 — Sentinel, evolution and synthesis

Planned target: `0.5.0-beta.1`. Dependencies: M5.

### Goals

- Add continuous security/dependency analysis and constrained repair candidates.
- Add contextual variant comparisons, synthesis and experimentation ledger.
- Enforce autonomous budgets and promotion/deployment authority.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M6-T01` | Implement vulnerability intelligence and finding deduplication | M6 entry gate |
| `M6-T02` | Implement candidate repair policy and validation evidence | M6-T01 |
| `M6-T03` | Implement evolution ranking and challenge bench | M6-T02 |
| `M6-T04` | Implement synthesis operations and parent lineage | M6-T03 |
| `M6-T05` | Implement gap map, experiment reuse and background budgets | M6-T03 |
| `M6-T06` | Qualify autonomous policy with adversarial cases | M6-T04, M6-T05 |

### Exit gates

- Out-of-policy changes stop at candidate state even with passing tests.
- Compromised revisions cannot regain trust through restore.
- Synthesis retains parent attribution and tests compatibility.
- Background budgets and failure stop conditions work under repeated errors.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## M7 — Portable Vault and disaster recovery

Planned target: `0.6.0-beta.1`. Dependencies: M6.

### Goals

- Expand M1 backup into portable export/archive/import and destination adapters.
- Provide selective/full/merge recovery and documented retained recovery points.
- Create safe offline HTML catalogues and protected-copy policy.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M7-T01` | Implement versioned pack manifests and dependency closure | M7 entry gate |
| `M7-T02` | Implement safe archive browser, offline catalogue and selective import | M7-T01 |
| `M7-T03` | Integrate backup destinations, key recovery and retention | M7-T01 |
| `M7-T04` | Implement replacement-machine/point-in-time restore and drills | M7-T02, M7-T03 |
| `M7-T05` | Qualify corruption, crash and loss recovery | M7-T04 |

### Exit gates

- Restore to a clean machine succeeds from documented prerequisites.
- Import rejects malformed packs and handles conflicts without silent overwrite.
- Retention never destroys the last verified copy while replacing it.
- Recovery readiness reports observed results and missing prerequisites.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## M8 — Ecosystem integration and stable release

Planned target: `1.0.0`. Dependencies: M7.

### Goals

- Finalize global lifecycle installation/update/uninstall and dashboard onboarding.
- Integrate optional CANOPY and companions through versioned discovery APIs.
- Qualify accessible UI, representative scale, full documentation and internal reuse.

### Work breakdown

| Task | Work | Depends on |
|---|---|---|
| `M8-T01` | Implement verified release artifacts and lifecycle commands | M8 entry gate |
| `M8-T02` | Implement companion discovery/adapters and contract tests | M8-T01 |
| `M8-T03` | Qualify accessibility, scalability and self-use | M8-T02 |
| `M8-T04` | Finish user/agent docs, migration and incident runbooks | M8-T03 |
| `M8-T05` | Audit full requirement ledger and release 1.0.0 | M8-T04 |

### Exit gates

- A clean install, upgrade, uninstall and recovery are demonstrated on declared platforms.
- All advertised interfaces and requirements have executed release evidence or an explicit documented exclusion.
- Optional companions can be absent without breaking core use.
- Final performance/token claims cite actual runs and uncertainty.
M8-T05 audit remains open because the repository doctor reports `product_services=not implemented`. Do not mark M8 complete until the service lifecycle and installed operational gates have executed evidence.

The final qualification task links the acceptance cases assigned to this milestone. Those cases are specifications until an implementation runner produces evidence.

## Continue after a release

A released milestone is a stable baseline. Record the release tag/commit and recovery procedure, inspect the next milestone's dependencies and open its first ready task. Do not ask an agent to “finish everything” without a bounded next task or to repeatedly rewrite the architecture. Use [the next-milestone prompt](../prompts/next-milestone.md) and [continue prompt](../prompts/continue.md). The accepted roadmap remains the source of scope; a justified change is recorded in an ADR and the traceability ledger.

## Long-term backlog without scope loss

Advanced graph languages, formal verification, richer package ecosystems, online demos, extra export destinations and specialized variants expand through the same adapters. If a release narrows a capability, record its exact supported subset and move the remainder as an explicit requirement disposition. “All planned features” is a scope ledger, not an instruction to label every adapter production-ready simultaneously.

## Release evidence

The final evidence record identifies code revision, environment/tool versions, executed commands, result files, relevant acceptance IDs, known exclusions and recovery checks. Source/contract fixtures are kept separate from actual user data. No release should claim a synthetic acceptance document proves correctness; no test should require publishing a real release, sending user data to an external model or modifying a live consumer without applicable authorization.
