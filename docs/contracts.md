# Machine contracts and bootstrap code

WEAVE's agent-facing contracts are deliberately small, typed and versioned. Agents should discover an applicable capability, understand its parameters, request an operation by stable reference and receive bounded evidence. They should not need to reread implementations or manufacture commands from prose.

All schemas in `contracts/` use JSON Schema draft 2020-12, disallow undeclared fields at defined object boundaries and are self-contained. Their `https://weave.local/schemas/…` IDs are logical identifiers; validation must load the local registry and never fetch them over the network.

## Contract inventory

| File | Purpose |
|---|---|
| `asset.schema.json` | Asset read model at a pinned view, immutable content, source contribution and evidence |
| `operation.schema.json` | Journaled operation input, state, authorization, budgets and recovery handles |
| `settings.schema.json` | Fully resolved effective global/project/source settings |
| `standard.schema.json` | Draft/approved versioned rules, applicability, exceptions and checker links |
| `template.schema.json` | Parameter schema, renderer, outputs, fixtures, lineage and safe regeneration |
| `harvest-job.schema.json` | Source, selective ingestion, bounded work and explicit non-mutation |
| `source-profile.schema.json` | Reusable source-specific extraction preferences and limits |
| `remediation-plan.schema.json` | Frozen project/library/policy snapshots, proposed changes and validation requirements |
| `agent-result.schema.json` | Compact paginated results, freshness, scope coverage and byte/token accounting |
| `backup-manifest.schema.json` | Consistent checkpoint, object inventory, encryption references and restore prerequisites |
| `diagnostic-event.schema.json` | Redacted structured logs with stage, timing, counters and actionable errors |

`fixtures/catalog.json` declares positive and negative validation cases. The negative fixtures intentionally violate constraints; do not “repair” them into passing examples. Fixtures are synthetic specification examples. Their placeholder hashes, actors and evidence must never be ingested as verified production assets.

The `config/defaults.json`, five `config/profiles/*.json` files and draft `standards/*.json` are validated by the same fixture runner. Their planned settings do not turn on a live server or scheduled task.

## Structural validation is the first gate

A schema validates data shape and certain local invariants. Application code must separately enforce:

1. Actual content hashes, signed manifests where configured, and source authorization.
2. Exact subject/context correspondence and evidence freshness.
3. License decision scope, unresolved dependency closure and current security blocks.
4. Immutability and lifecycle transition legality.
5. Effective policy inheritance and approval scope/expiry.
6. Filesystem containment, symlink handling, archive expansion and redirect boundaries.
7. Real tokenizer-based limits where exact token budgets are promised.
8. Reproducibility and integration checks before adoption or promotion.

A schema containing `source_mutation: false` is a declared contract, not a sandbox. Its implementation must open source roots read-only and independently restrict effect capabilities. A schema saying logs are redacted does not redact a malicious message string; logging adapters must perform the redaction and tests must exercise representative secrets.

## Settings and inheritance

The effective-settings contract is intentionally complete. The runtime keeps **sparse overrides** separately so a value can be inherited or explicitly supplied. Merge precedence is built-in defaults → global → ecosystem/project → source/job, restricted to the keys that scope may change. Scope does not grant permission: a project cannot weaken inherited mandatory security or functional requirements.

- Reset one control removes its override and recomputes the inherited value.
- Reset a section removes overrides under that section.
- Restore project inheritance removes every project override.
- Reset global defaults removes global overrides, with a preview of affected projects.
- Arrays replace as a whole unless a setting defines a documented set operation.
- `false`, `0`, `[]` and permitted `null` values are values, not an instruction to inherit.
- Secrets are references; do not merge decrypted values into persisted effective settings.

The dashboard shows effective value, value origin and whether an override exists. Destructive or operationally disruptive resets are journaled and produce a configuration diff. Mandatory standards use separately recorded time-limited exceptions; a false setting value cannot silently waive them.

The required default LAN target is `http://<LAN-IP>:8767`, listening on `0.0.0.0:8767`, including first-run setup. Native TLS and a reverse proxy are optional; direct authenticated LAN use requires neither SSH tricks nor a proxy. Before setup, only the bounded onboarding page is accessible; entering a cryptographically generated, short-lived one-time setup code establishes the administrator. The code is shown in the local terminal, separate from ordinary logs and QR URLs. Library data, source inventory and administrative APIs remain unavailable until authentication is configured. The startup message and QR code use an actual usable LAN hostname/address, not `0.0.0.0`, and include port `8767`. A second-machine acceptance check must open onboarding and then an authenticated library view. A loopback-only fallback cannot satisfy the LAN release requirement. Host firewalls, reverse-proxy/TLS guidance and detected address ambiguity must produce actionable diagnostics, never a silent bind change.

The runtime data directory defaults to `~/.local/share/weave/data` (respecting the configured XDG data home); installer-managed binaries live separately under `~/.local/share/weave/app`. Uninstall preserves data, configuration and backups.

Backups default to enabled with no destination configured. This is **not ready**, not a successful backup configuration: onboarding/doctor must require a suitable target before a persistent deployment is declared ready. A copy on the same disk is useful for mistakes but does not satisfy independent recovery.

## Token budgets and progressive disclosure

Default proposed budgets are three results, a 6,144-byte compact payload and 1,200 output tokens. Exact byte caps are always enforceable. Token measurement requires the selected model's tokenizer identity; estimates are explicitly labeled, never treated as hard guarantees. Where exact token budgets are required and the tokenizer is missing, return a bounded diagnostic or require a byte-only fallback rather than claiming compliance.

`payload_bytes` counts canonical serialized UTF-8 bytes of the `payload` object. `measured_tokens` records a tokenizer-derived measurement with a nonempty `tokenizer`; its stated scope is the same payload. The transport separately counts the entire final envelope against any advertised total-response limit. Self-referential usage-field sizes must not be confused with payload-only size.

The Rust retrieval helper demonstrates **whole assembled payload** measurement with an injected tokenizer function. Per-card token counts are not additive. Its payload is a JSON array of already-serialized cards; the production envelope layer normalizes the final payload object and checks its own size and total response before delivery. A deterministic synthetic character counter in unit tests verifies this plumbing; it is not presented as an actual model tokenizer.

Result states distinguish `no_match`, `index_incomplete`, `needs_evidence`, `blocked`, `degraded` and `error`. Empty output is never proof that a capability does not exist. Continuation cursors bind the same library/policy/index snapshot and expire. Clients fetch exact source only when needed using a scoped handle.

## Templates and deterministic rendering

The manifest references a separate parameter schema by content digest. It classifies parameters as required, optional, derived, fixed or secret references. JSON Schema `default` is an annotation; it does not automatically write a value. Resolve defaults and derivations explicitly, validate the complete effective parameter object, show its origin, then record its digest with the instance.

Algorithmic invariants remain fixed. A port or project title is often configurable; a cryptographic round constant is not. Secret values never become sample literals. Code should use typed configuration or AST transformation; text rendering must encode for the destination context. HTML escaping, shell quoting and SQL parameterization are different operations.

Output paths are relative and reject traversal, absolute paths, Windows drive/UNC paths and symlink escape at runtime. Regeneration uses original generated base + current user content + new generated output; a conflict is explicit. It never replaces user edits on the basis of a template version number alone.

`fixtures/template-parameters.schema.json` is a minimal standalone example of the parameter shape. It is not an implemented OMP plugin generator.

## Draft standard packs

The initial standards describe token-first design, functional reuse, immutable versions, evidence-gated remediation and the OMP reuse/release interface. They are marked **draft** and have null checker references because the bootstrap does not implement the full checkers. User requirements still guide development; a draft standard must not be displayed as a passed executable certification.

Promotion of a standard binds specific checkers, representative tests, inheritance behavior and applicability. A standard revision is pinned by consumers like any other asset. Recovery uses `WEAVE-RCV-*`; reconciliation uses `WEAVE-RCN-*`, avoiding the `REC` collision in the early brainstorming.

## Rust workspace

The workspace has no third-party dependencies and targets Rust 2021 with minimum Rust 1.85. Product version is `0.0.0` until a product release is qualified.

| Crate | Implemented scope |
|---|---|
| `weave-core` | Pure eligibility guards, immutable operation transition planning and bounded compact-card selection |
| `weave-adapters` | Traits for object storage, catalogue lookup, token counting, sandbox evidence and backup engines |
| `weave-cli` | Honest help/version/status shell and a doctor result explicitly reporting runtime unavailable |

The core receives explicit time and policy context. It does not read files, call networks, infer purity, execute code or evaluate licenses. The boundary must authenticate and validate evidence before passing it into the core. Effect traits are capability contracts, not a completed sandbox.

Run when a Rust toolchain is available:

```bash
cargo test --workspace --locked --offline
cargo run -p weave-cli -- --version
cargo run -p weave-cli -- status --json
```

`weave doctor` intentionally exits `3` with `not_ready`; unknown/unimplemented commands exit `2`; basic help/version/status exit `0`. This prevents a build skeleton from looking like a running library or a verified installation. Full CLI JSON serialization, durable jobs, database migrations, server, dashboard, OMP extension and source analyzers remain roadmap work.

Check formatting and lints when the toolchain is present. A source inspection is not a compiled-test pass. The bootstrap verification report must state exactly which checks ran and which were unavailable.

## Contract change procedure

Treat schemas and persisted models as versioned interfaces. A new required field or changed meaning requires a migration or a new major contract version. Reader capability negotiation rejects unsupported required versions with actionable diagnostics. Backward-compatible optional metadata still needs fixtures and bounded-size tests. Do not silently accept unknown executable instructions through extension fields.

Change a contract, examples, affected code, corresponding acceptance cases and migration notes together. Compute generated manifests after all such changes, and keep implementation test results distinct from unexecuted acceptance specifications.
