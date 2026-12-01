# M3 alpha.2 qualification

Candidate version: `0.2.0-alpha.2`.

This release includes the verified token-savings correction merged after alpha.1.

## Included

- Scoped standard packs, templates, pinned reconciliation, staged apply receipts, and bounded verification admission.
- Token ledger comparison that reports savings only when reuse and generation complete the same verified task.
- Separate reuse and generation totals plus `attempt_total_tokens` for failed-reuse takeover paths.
- Explicit incomplete and mismatched-task results with no false savings.
- Native LAN dashboard, authenticated operations, recovery, and diagnostics from prior qualified releases.

## Evidence

- `cargo test --workspace --locked --offline` passed 78 tests.
- `python3 -m unittest discover -s tests -v` passed 26 tests.
- Clean-tree pack verification passed.
- Brochure build and deterministic check passed.
- Installer lifecycle and native LAN dashboard claim smoke passed.
- PR CI passed after the ledger fix.

## Open gates

- The owner waived the second-LAN-host check for this alpha. It is not pass evidence and remains required before stable promotion.
- Context-specific escaping, filesystem execution adapters, verification execution results, MCP, OMP, service-manager lifecycle, remote backup, live restore, and stable LAN qualification remain open.
- MIT covers original WEAVE code and documentation. Harvested material keeps separate rights and attribution.
