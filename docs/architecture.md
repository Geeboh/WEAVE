# Architecture

Status: build specification. The bootstrap repository is a starting point, not a deployed library or a claim that these services exist already.

## 1. The objective and the system boundary

WEAVE helps agents complete verified work with fewer total model tokens. An agent should normally receive a capability, an immutable reference, a compact contract, and an action it can request. Parsing, matching, templating, dependency inspection, patch generation, and routine verification happen in conventional tools. Model analysis is optional, metered, cached, and justified by the reuse it enables.

The product has two inventories. The **Observatory** records what was found and what remains uncertain. The **Curated Library** contains assets admitted for reuse under an applicable policy. Ingesting a file never establishes correctness, ownership, purity, licensing permission, or suitability. Unsupported material remains searchable as an explicitly unanalysed source record, rather than disappearing from the coverage report.

The first implementation is a **modular monolith**: a Rust service with a local SQLite catalogue and an immutable object store, plus an embedded React/TypeScript dashboard. One application service layer serves the CLI, REST, MCP, and OMP adapter. Heavy analyzers run in separate constrained processes. These boundaries allow later splitting without requiring a distributed system at the start.

## 2. Modules and responsibility

| Module | Responsibility | Durable output |
|---|---|---|
| Scout / Harvester | Source discovery, fetch, category selection, incremental ingestion | Source snapshots, coverage, selected objects |
| Insight | Syntax, symbols, graphs, fingerprints, retrieval evidence | Versioned analysis records and graph edges |
| Atomizer | Extract cohesive pure cores and explicit effect adapters | Candidate revisions, contracts, dependency closure |
| Library | Identity, revisions, search, curation, discussions, usage | Assets, immutable revisions, collection membership |
| Template Forge | Parameter discovery, schemas, deterministic rendering | Template revisions, presets, render manifests |
| Standards | Applicable requirements, inheritance, checks, exceptions | Versioned standards and effective-policy snapshots |
| Reconciler | Assess a project and propose adoption of better library assets | Pinned plans, diffs, compatibility evidence |
| Workshop | Clean, simplify, optimize, modernize, harden, convert | Candidate revisions and verification records |
| Synthesis / Evolution | Compose alternatives and compare improvements | Parent contributions, experiments, preferred variants |
| Sentinel | Findings, advisory freshness, isolated repair candidates | Findings, policy decisions, security status |
| Vault | Export, archive, backup, restore, retention | Manifests, snapshots, recovery-drill evidence |
| Bridge | OMP/MCP/CLI/REST and optional ecosystem integrations | Consumer registrations, scoped grants, usage receipts |
| Jobs / Diagnostics | Scheduling, budgets, retries, progress, self-analysis | Operation history, events, diagnostic bundles |

The early implementation needs these as named code boundaries, not eleven daemons. An optional graph engine, model provider, or backup executable must never be required simply to open a previously verified asset.

## 3. Data identity and storage

Use four distinct identifiers:

1. A stable `asset_id` identifies a logical reusable capability across revisions. It does not encode a mutable path.
2. A `revision_id` identifies an immutable asset envelope: content references, contract, dependency pins, provenance, parent revisions, and transformation metadata.
3. A `content_digest` identifies exact bytes with an algorithm prefix, initially SHA-256. A digest is integrity evidence, not permission to reveal the object.
4. A `source_snapshot_id` identifies a source observation at a commit or recorded fetch state. Local dirty trees have an explicit tree digest and cannot claim a clean Git commit represents them.

Preferred/canonical revision pointers are mutable, audited choices scoped to an environment or policy. Adoptions pin revision IDs. Never bind a production consumer silently to the meaning of `latest`. A variant can be preferable for memory while another remains preferable for throughput; they need not be competing revisions of one universal winner.

Initial relational groups:

- `sources`, `source_snapshots`, `source_members`, `coverage_records`;
- `assets`, `revisions`, `revision_objects`, `relations`, `lineage_contributions`;
- `contracts`, `analyses`, `verification_runs`, `findings`, `policy_decisions`;
- `standards`, `standard_bindings`, `templates`, `instantiations`, `adoptions`;
- `users`, `stars`, `ratings`, `comments`, `collections`, `saved_views`;
- `operations`, `operation_events`, `job_leases`, `token_ledger`;
- `settings_layers`, `settings_revisions`, `backup_snapshots`, `restore_runs`.

Implement migrations with foreign keys and explicit schema versions. Large source objects, reports, and patches live in the content store; SQL contains references and compact searchable fields. Store ACL/classification on both references and read paths. Deduplicating equal bytes must not merge permissions or silently expose that another tenant possesses those bytes.

Publish objects before publishing catalogue references: write to a temporary file, compute and verify its digest, flush, atomically rename within the same filesystem, then commit catalogue rows and the operation event in one transaction. Record platform-specific durability limitations. A crash may leave an unreferenced object, which is safe to collect later; it must not leave a committed reference to an unwritten object.

Garbage collection is mark-and-sweep over live revisions, retained history, in-progress operations, export/backup leases, and recovery checkpoints. It has a dry run and a grace period. Redaction is a separate audited workflow because history, caches, and backups may require coordinated treatment.

## 4. State and evidence

An operation follows `queued → running → succeeded | failed | cancelled | blocked`, with optional retry attempts under the same operation ID. Candidate promotion is a separate decision from job completion. A finished parser job can legitimately produce zero promotable assets.

Assets have independent dimensions: lifecycle, trust/promotion state, functional classification, licensing status, vulnerability status, and verification scope. Avoid one misleading green badge. For example, an active asset can be tested for Linux only, have a declared license, and still have an unresolved security finding.

Every analysis attaches:

- subject revision and exact source scope;
- tool, grammar/rule/model version and configuration digest;
- dependency/environment fingerprint and execution restrictions;
- observation time and validity/freshness information;
- evidence object references, result, limitations, and incomplete coverage.

A human judgment and a model hypothesis remain different evidence types. A test pass is evidence for the tested conditions, not a proof for all inputs. Promotion rules consume these dimensions explicitly.

## 5. One job model

Harvest, assessment, functionalization, conversion, templating, synthesis, backup, and restore share job identity, progress, cancellation, resource ceilings, typed errors, resumability, and immutable operation history. Long operations return a compact receipt and progress reference immediately.

Persist an idempotency key derived from the requested operation, pinned inputs, effective settings, and caller scope. Retries reuse the operation rather than creating duplicate work. Workers use leases and heartbeats. An expired worker lease does not justify repeating an irreversible effect; effect receipts and adapter-specific idempotency determine recovery.

Transactions do not span arbitrary filesystems, network systems, and consuming projects. Apply plans stage changes, validate preconditions, persist an effect journal, and commit through narrowly scoped adapters. Cancellation is acknowledged at checkpoints; after an external irreversible effect the system reports the actual outcome and any available compensating action.

Events use an outbox written with the authoritative state change. Webhooks and dashboard events can be delivered more than once; consumers deduplicate event IDs. No integration may assume exactly-once delivery.

## 6. Retrieval and token accounting

Start with exact IDs, hashes, indexed names, capability tags, and SQLite FTS5. Add structural candidate search and contract matching. Optional semantic retrieval expands recall; it does not overrule compatibility, provenance, permissions, or standards.

Candidate eligibility precedes ranking: accessible, permitted for the requested use, applicable language/environment, current trust status, acceptable dependencies, and sufficient verification. Rank eligible variants on evidence and the task's priorities. Include why a match is suitable, limitations, and a reference to larger evidence. Return `index_incomplete` separately from `no_match`.

Response budgets are enforced on serialized output using a declared tokenizer or a documented conservative estimate. Full source and logs require a specific request. Truncation must preserve status, safety-relevant incompatibilities, and continuation references. Persist cost metadata separately from source text.

Measure the full lifecycle: ingestion/model costs, failed candidates, searches, integrations, retries, validation, and maintenance. Compare representative tasks to a recorded baseline and report observed consumption separately from estimated counterfactual savings. Cache keys include input digests, tools, dependency context, policy revision, and relevant privacy scope. Revocation and vulnerability changes invalidate eligibility even if content is unchanged.

## 7. Deployment and platform choices

Run the catalogue and object store on storage local to the service. The dashboard is LAN-accessible; the database is not a file share. SQLite documents that WAL is unsuitable across network filesystems [R06, R07 in references]. A NAS can be a backup target or an explicitly validated object-store adapter, not an assumed safe WAL location.

The default service binds `0.0.0.0:8767` and is available from the LAN from first launch, including onboarding. Print detected LAN URLs and a terminal QR code. Before owner claim, expose only a minimal setup shell guarded by a strong, expiring one-time setup code from the server console; deny every library/source/agent API. Rate-limit claims and consume the code atomically. The QR contains only the LAN URL. Print the expiring owner/setup code separately; never place it in a QR, URL fragment, query string or access log. Onboarding configures base folders, backup destination, accounts and OMP access. Require host/origin checks, support TLS/reverse proxy and run unprivileged. Loopback is an explicit user option, never a silent fallback. The M1 release gate must verify actual reachability and onboarding from a second LAN host. An isolated network namespace provides supplementary CI coverage only and cannot satisfy that final LAN gate. Diagnose firewall/interface/route failures.

Package the dashboard with the server for normal deployment. Containers and native service installation are alternatives. Runtime network access is optional: core browsing, search, local harvesting, and verified reuse work offline. Online operations disclose which source or metadata leaves the host.

## 8. Technical choices and review gates

| Choice | Initial decision | Revisit when |
|---|---|---|
| Backend | Rust workspace, pure domain layer and effect adapters | A measured integration requirement warrants another worker language |
| Catalogue/search | SQLite + FTS5; SQL adjacency relations | Actual concurrent writes/queries exceed measured limits |
| Source storage | Immutable content-addressed objects | Storage migration required; IDs remain stable |
| Dashboard | React/TypeScript, shared data explorer/query contract | UI requirements justify a deliberate ADR |
| Parsing | Tree-sitter adapters, selected grammars | A language needs its native parser for correctness |
| Semantic graphs | SCIP/LSP when available; Joern optional | A specific question justifies analysis cost |
| Embeddings | Optional provider adapter | Measured retrieval benefit exceeds cost and privacy burden |
| Backup | Consistent WEAVE snapshot + restic adapter initially | Destination/support requirements favour a compatible alternative |

Do not pin a speculative package version in prose. Implementation milestones resolve supported versions, capture lockfiles, record licenses, and test adapters against fixtures. The references document verifies technology roles without claiming every language/frontend combination is supported.
