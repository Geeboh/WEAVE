# M3 alpha.1 qualification

Candidate version: `0.2.0-alpha.1`.

Candidate branch: `m3-alpha1`.

## Included

- Versioned standard packs with global, ecosystem, and project scope resolution.
- Authorized, scoped, expiring standard exceptions and requirement drift reports.
- Strict typed template fields, deterministic rendering, redacted secret references, provenance, and three-way update decisions.
- Revision-pinned reconciliation plans with dependency ordering, stale preimage checks, safe paths, and explicit non-equivalence.
- Staged apply receipts with authorization, plan identity, interruption, and rollback state transitions.
- Bounded verification admission and extraction-free diagnostic ZIP self-analysis.
- Existing native LAN dashboard, authenticated API, M2 token ledger, and recovery foundations.

## Evidence

- `cargo test --workspace --locked --offline` passed 77 tests across 12 suites.
- `python3 -m unittest discover -s tests -v` passed 26 tests.
- Clean-tree `python3 scripts/verify-pack.py --root .` passed with 179 files.
- Brochure build and deterministic check passed for current milestone M3.
- Focused standard, template, reconciliation, apply, and verification tests passed.
- Native LAN dashboard and authenticated service routes remain unchanged from the published alpha.2 qualification.

## Open gates

- The owner waived the second-LAN-host check for this alpha. It is not pass evidence and remains required before stable promotion.
- Template rendering is context-neutral. HTML, shell, and other context-specific escaping require a future context-aware adapter.
- Reconciliation and apply models are pure planning and receipt layers. Filesystem execution remains a separately authorized adapter.
- Verification admission returns incomplete until a bounded execution adapter supplies results. It does not claim sandbox execution or security proof.
- MCP and OMP host integrations, service-manager lifecycle, remote backup, live restore, and stable LAN qualification remain open.
- MIT covers original WEAVE code and documentation. Harvested material keeps separate rights and attribution.
