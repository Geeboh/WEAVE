# M2 alpha.2 qualification

Candidate version: `0.1.0-alpha.2`.

Candidate branch: `m2-alpha2`.

## Included

- Bounded JavaScript and TypeScript lexical syntax summaries with explicit degraded coverage.
- Source-bound raw hashes, conservative normalized fingerprints, and candidate families.
- Exact revision and policy-context contract verification with immutable store records.
- Policy-first indexed retrieval with descriptive confidence and bounded selection.
- Authenticated `/api/v1/` status, capabilities, find, get, assess, and reuse-policy operations.
- Deterministic CLI forms for `find`, `get`, `assess`, `reuse-first`, and `reuse-policy`.
- Persisted token, model-call, retry, cache, payload, and wall-time ledger records.
- Deterministic reuse-first, generation-first, and failed-reuse baseline comparison.

## Evidence

- `cargo test --workspace --locked --offline` passed 58 tests across 12 suites.
- `python3 -m unittest discover -s tests -v` passed 26 tests.
- `python3 scripts/verify-pack.py --root .` passed with 169 files.
- Native service tests covered pre-claim denial, authenticated versioned capabilities, bounded find, metadata-only get, incomplete assess, and reuse-policy degradation.
- CLI and service tests passed with locked offline dependencies.
- The bootstrap manifest, status record, operation registry, and release metadata are versioned with the candidate.

## Open gates

- The owner waived the second-LAN-host check for this alpha. It is not pass evidence and remains required before stable promotion.
- Tree-sitter structural parsing is not implemented. Lexical syntax results are degraded and never prove purity or equivalence.
- Useful indexed candidate population is incomplete. Find reports `index_incomplete` when persisted candidate cards are unavailable.
- MCP and OMP host integrations are explicitly unavailable in this workspace.
- The service has no service-manager lifecycle integration.
- The release uses local backup and metadata-only get disclosure. Remote backup, live restore, and source registration remain open.
- MIT covers original WEAVE code and documentation. Harvested material keeps separate rights and attribution.
