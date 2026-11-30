# Acceptance and traceability

## Purpose

[requirements.json](../bootstrap/requirements.json) contains the consolidated user requirements and design recommendations. Each item has a stable ID, source classification, milestone, owning specification and acceptance IDs. [acceptance-cases.json](../bootstrap/acceptance-cases.json) contains given/when/then specifications. [roadmap.json](../bootstrap/roadmap.json) assigns those cases to qualification tasks. These documents specify expected product behavior; none is an executed test report.

The bootstrap verifier validates identifiers, references, structural integrity, local links and the available contract examples. Its success means the package is internally coherent within the checks performed. It does not mean harvesting, the LAN dashboard, backups, OMP integration or Sentinel are implemented.

## Evidence model

For each implemented acceptance case, record:

- Case ID and implementation revision.
- Environment, dependencies, toolchain and relevant effective policy.
- Input fixture identity and assumptions, with no real credentials.
- Executed check or manual procedure and result artifact.
- Observed outcome, failures and uncovered portions of the contract.
- Reviewer/runner identity and timestamp where appropriate.

Use `passed`, `failed`, `not_run`, `blocked` or `not_applicable` in execution records with reasons. `not_applicable` requires an approved scope explanation. Do not count an unavailable toolchain as a pass. A test can support a bounded claim; it cannot prove general absence of vulnerabilities or behavioral equivalence for all programs.

## Meaningful test layers

| Layer | What it establishes |
|---|---|
| Pure core tests | Contract resolution, state transitions, path/selection logic, budgets and deterministic decisions under explicit inputs. |
| Schema/fixture validation | Required fields, type/enum/bounds rules and rejection of representative malformed inputs. |
| Adapter tests | Scoped filesystem/network behavior, version/coverage reporting and stable normalized facts. |
| Integration tests | Persistence, shared API behavior, OMP compatibility, staging and recovery of real sequences. |
| Security/failure tests | Explicit threat cases, denied capabilities, stale plans, malformed archives and interrupted writes. |
| Property/fuzz tests | Invariants across generated inputs within a declared domain; parser/renderer edge cases. |
| Benchmarks | Measured performance/resource changes for a declared workload/environment, with variance. |
| Restore drills | Reconstructible state and usable data/API behavior from a checkpoint in isolation. |
| Manual accessibility/usability | Key human workflows, keyboard access and clear explanations on declared platforms. |

## Mandatory failure scenarios

1. A source changes between assessment and apply: reject or re-plan before changing the project.
2. An agent finds no matches while source coverage is incomplete: return incomplete coverage, not certainty that the capability is absent.
3. A webpage harvest excludes content but the text appears in a log or embedding: fail the selection/privacy scenario.
4. A ZIP contains escaping paths, links, oversized records or expansion bombs: reject boundedly without extraction/execution.
5. A test attempts network or files outside its capability scope: deny and report; do not silently grant access to make it pass.
6. A pure function consumes unbounded resources: purity status cannot waive the resource/security gate.
7. An automatic fix passes tests but lies outside its promotion/deployment authority: retain a candidate only.
8. A library revision is revoked after an old backup: restoring the backup must not silently restore that revision's trust.
9. A checksum-valid backup misses a referenced object: the restore drill fails.
10. A regenerated template conflicts with user edits: preserve edits and show a merge conflict rather than overwrite.
11. A tool response cannot fit its token budget: emit an explicit bounded continuation/error without dropping essential policy state.
12. A failed release update occurs after staging: preserve the current installation and its managed receipt; user data is intact.

## Qualification sequence

Start with the bootstrap checks documented in START_HERE. For M1 and later, execute the milestone's case set after the responsible implementation tasks pass their focused tests. Expand testing only to address a concrete remaining risk or release gate. Preserve raw evidence with concise summaries so agents do not reread large logs unnecessarily.

The product's release report should count requirements with actual qualifying evidence, pending/blocked requirements and deliberately deferred capability subsets. Every publicly advertised supported behavior must have evidence appropriate to its risk. Scheduled documentation upkeep must use these records before advancing the roadmap marker.

## Stable identifiers and changes

Keep existing IDs stable. A corrected case retains its ID and version history when its purpose is the same. A new independent behavior receives a new ID. If a requirement splits, retain the original with a documented disposition and link the successors. Adjust milestone ownership and gates together; never drop a difficult case to make a release appear complete.

The initial delivery contains 97 linked requirement/specification pairs. This count will change as accepted design decisions are refined; automated integrity checks should inspect the data, not depend on a permanently fixed count.
