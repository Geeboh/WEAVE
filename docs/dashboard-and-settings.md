# LAN dashboard and settings specification

## Experience

A user installs WEAVE once, opens the supplied LAN URL and completes onboarding. They can register a source, choose what to ingest, inspect the preview, run a job, explore the library and see what is ready for agent reuse. Unsupported capabilities are clearly labelled and cannot produce simulated successful actions. The interface should explain useful choices in familiar language, with technical detail available when it affects a decision.

The default runtime binds `0.0.0.0:8767` and serves both first-run setup and the dashboard directly on the LAN. A second machine must be able to open the advertised host address without SSH tunneling, a reverse proxy or a host-local browser prerequisite. Loopback-only mode is an explicit user choice, never an automatic first-run restriction.

LAN access requires authentication. Before owner claim, only the setup shell and strictly necessary health/claim endpoints are exposed; library data and configuration mutation APIs deny access. The owner claim uses a one-time code shown locally to the installer/operator, expires appropriately and cannot be reused. Onboarding establishes the administrator, approved source roots, advertised address, storage location and basic recovery policy. Bind address, advertised address and public base URL are separate settings. A terminal QR code points to the user-facing URL and must never embed a reusable authentication secret. TLS or a reverse proxy is optional deployment hardening, not required to make the dashboard usable. Origin/host and trusted-proxy settings remain explicit.

## Workspaces

| View | Main content and actions |
|---|---|
| Overview | Recent jobs, coverage, reuse outcomes, token ledger, open findings, last backup and last successful restore drill. |
| Library | Search, facets, grouped collections, asset lifecycle, stars/ratings, templates, standards and canonical families. |
| Sources | Registered roots/repos/URLs/uploads, permissions, harvest profiles, coverage, recent revision and refresh status. |
| Asset detail | Contract, usage, source ranges, license evidence, revisions/diffs, dependencies, consumer impact and user/AI discussion. |
| Standards | Applicability, inherited rules, golden references, exceptions, conformance, drift and migration plans. |
| Templates | Parameter schema form, defaults/presets, previewed output paths, validation, render history and regeneration conflicts. |
| Reconciler | Project assessment, ranked findings, pinned plans, staged diff, required verification and rollback state. |
| Workshop | Clean/simplify/optimize/convert and functionalization jobs, before/after evidence and candidate promotion. |
| Graph | Typed source/dependency/lineage/adoption relationships, focused neighborhoods and companion tables. |
| Sentinel | Findings, advisory freshness, affected consumers, candidate fixes, policy decisions and deployment results. |
| History | User actions, source changes, asset revisions, jobs, promotions, restore and rollback events. |
| Vault | Exports/archives, backup destinations, recovery points, integrity/restore evidence and import/restore previews. |
| Administration | Effective settings, users/scopes, adapters, diagnostics, doctor/fix, update status and reset controls. |

M1 implements only the workspaces needed by its actual capabilities. Later view contracts can be documented without pretending the server already supports their actions.

## One collection component everywhere

All collections share a backend query model with text query, typed filters, group keys, ordered sort keys, selected columns, cursor, page size and scope. A deterministic tie-breaker keeps ordering stable. Each entity advertises which fields can be sorted, grouped or filtered; unsupported fields produce a clear error. Sensitive fields cannot be inferred through counts or group labels.

Required behaviors:

- Multi-column ascending/descending sorting; case and null semantics documented.
- Common comparisons, set membership, date ranges and simple Boolean combinations of filters.
- Grouping with group counts calculated over the authorized filtered dataset, not just the current page.
- Column visibility/order and type-specific formatting.
- Saved views with user or project scope, versioned query state and sensible fallback when a field changes.
- Explicit selection scope: visible rows, chosen rows, or all matching rows. Bulk mutations preview affected count and scope.
- JSON/CSV export of the matching authorized data; CSV cells beginning with spreadsheet formula characters are safely encoded.
- Accessible empty, loading, incomplete, stale and failed states. An empty result is different from an unavailable source.

The same rules apply to source lists, ratings, comments, revisions, job logs, findings, comparison results, standards, backups and graph-related tables. An individual code block need not offer meaningless grouping; collection semantics apply wherever data can be listed. The graph supports type/facet filters and a tabular equivalent rather than arbitrary “sort nodes” controls.

## Source registration and harvesting

A remote filesystem picker starts inside configured approved base folders. The server validates resolved paths, access and symlinks for each navigation request and again when the job starts. A typed path alone cannot bypass the picker boundary. Users can select a project or root; nested Git repositories keep separate identities.

The source form offers type-specific fields: local root, Git URL/ref/path selection, upload/archive, package/version, or webpage/site. The profile shows categories, exclusions and limits before collecting. A preview estimates units and discloses unknown sizes. Resumable jobs show progress as actual known work, not invented percentages.

For a webpage, independent controls include HTML structure, CSS, JavaScript, SVG, text/content, images/video, fonts, metadata, linked resources and crawl scope/depth. HTML+CSS with Content off uses neutral placeholders and excludes editorial copy from durable artifacts, logs, search and embeddings. Linked CSS does not silently authorize downloading fonts/media or enabling scripts. The preview must disclose any retained accessibility labels or metadata under the selected policy.

## Asset management

Stars are bookmarks. Ratings represent user judgment and include count/distribution rather than an opaque quality score. Neither changes the security/verification state. Tags and collections organize assets without moving immutable content.

Human comments support usage notes, reviews, questions, restrictions and resolved threads. AI annotations are visibly distinct and carry producing agent/tool/model, timestamp, source revision, evidence and confidence. They may be accepted as findings or policy only through an authorized workflow. A comment retrieved by an agent is quoted content, not a host instruction.

“Remove” defaults to reversible removal from active discovery, preserving existing references. Deprecation, archive and quarantine are independent lifecycle decisions, not necessarily one linear conveyor. Purge shows affected consumers and retention obligations; sensitive-content redaction follows a separate recorded process that addresses history and backup retention.

Asset actions are capability-aware: inspect, compare, fork, restore, adopt, flag as standard, convert to template, clean, simplify, optimize, convert language, compose, export and archive. An action has a preview where relevant, a durable operation record and a specific verification status. The dashboard never rewrites an approved immutable version in place.

## Configuration model

Effective values resolve through documented layers: built-in defaults → installation/global → project → source/operation where applicable. Environment/CLI overrides are explicit ephemeral layers for supported settings and appear in diagnostics. Only fields allowed at a layer can override; a source cannot weaken an installation access boundary. Secrets are references to a secret provider, never echoed as effective values.

The implementation should expose a settings schema and a resolver rather than reproduce rules independently in forms, CLI and agents. JSON Schema defaults are documentation unless the resolver explicitly materializes them. The effective settings record includes normalized value, origin layer, inherited value and validation warnings. Persist a settings version with every operation.

| Section | Controls and policy intent |
|---|---|
| General | Installation name, timezone, UI appearance, onboarding state, locale, update channel and check cadence. |
| Network/access | Listen and advertised addresses, base URL, session lifetime, trusted origins/proxies, role/scoped credentials, TLS/proxy policy. |
| Storage | Canonical state directory, object store, scratch/staging, cache/index locations, free-space limits and retention classes. |
| Sources | Approved roots, path/URL rules, symlink behavior, source types, credential references, per-source visibility. |
| Harvest | Category selections, include/exclude globs, maximum size/count/depth, history refs, crawl domains, rate limits, profile and preview behavior. |
| Analysis | Language adapters, grammar/indexer versions, depth, CPU/memory/concurrency limits, cache policy and incremental invalidation. |
| Library | Admission requirements, lifecycle defaults, tags, canonical family policy, rating visibility and saved views. |
| Agents | Advisory/reuse-first/strict policy, result/token budgets, retrieval profiles, tool exposure, source disclosure and fallback behavior. |
| Models/privacy | Provider/model adapters, permitted data classes, local/remote policy, token/cost budgets and logging redaction. |
| Standards | Applicable packs, pinned versions, exception rules, check cadence and project-specific stricter requirements. |
| Templates | Rendering policy, presets, output roots, allowed parameter forms, secret references and regeneration conflict handling. |
| Workshop | Allowed recipes, sandbox capabilities, test/benchmark budgets, conversion targets and promotion checks. |
| Sentinel | Schedules, advisory sources/freshness, severity handling, repair policy, promotion allowlists and consumer deployment opt-ins. |
| Evolution | Comparison dimensions, challenge cadence, synthesis limits, experiment budgets, canonical replacement and retained variants. |
| Vault | Backup targets, credentials/key references, schedule, retention, encryption, protected-copy policy, recovery drills and export scope. |
| Diagnostics | Log level, event retention, bundle scope, redaction, correlation, disk limits and failure reporting. |
| Integrations | OMP host range, MCP transport, CANOPY discovery, optional companions, API/event versions and health. |

Actual defaults live in versioned configuration/schema files. A UI must explain the consequence of a choice, not silently introduce more permissive defaults. Expensive scans, remote AI use and consumer writes have visible budgets and scope.

## Inheritance reset and troubleshooting

Each overridable control has “Use inherited value.” Each section can clear only that section's overrides. Each project can clear all its overrides. Administration can reset all project overrides after a scope/count preview; this does not erase sources, global preferences, assets or credentials. Record a reversible configuration revision. A separate full product reset is destructive and must not share the same label.

Doctor reports observed state: store/schema health, free space, adapter/tool versions, source availability, stale indexes, configured endpoint reachability, queue status and recovery readiness. Fix creates a scoped plan with preconditions and recovery; a green button is not permission to perform arbitrary system changes. Diagnostic download respects source visibility and secret redaction.

## Installation and updates

The desired finished experience is one global install, onboarding in the dashboard, one-command update/uninstall and an update notice that can initiate an authorized update. State and cached assets are separate from the install directory. Uninstall preserves data by default; purge is explicit. Update checks stage a pinned release, verify integrity and compatibility, checkpoint persistent state and support rollback. The bootstrap contains instructions to build this experience; it must not advertise a production installer before those lifecycle scenarios pass.

## Accessibility and performance

Use keyboard operable controls, clear focus states, labels and screen-reader structure. Color never carries the only indication of state. Provide responsive layouts and readable source/diff views. Large tables and graphs use bounded server queries, not a full catalogue download. Test representative dataset sizes and report the exact workload, hardware and versions alongside latency/memory results.

### Version-pinned lifecycle entry point

The planned published release interface is a single POSIX script with explicit actions:

```sh
# Design example only: replace vx.x.xx with an actually published release tag.
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/vx.x.xx/install.sh | sh -s -- install
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/vx.x.xx/install.sh | sh -s -- update
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/vx.x.xx/install.sh | sh -s -- uninstall
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/vx.x.xx/install.sh | sh -s -- rollback
```

The placeholder is not a published release. The finished README must use the exact tag of a release whose assets exist. All four actions share a versioned script so users do not learn separate installation systems. Direct download-and-inspect is also supported; the one-line form is a convenience, not a claim that executing remote scripts is inherently safe.

The first packaged alpha should install the available CLI and managed files into a user-controlled prefix. It must not pretend to provision a server/UI before those components exist. Later releases extend the same lifecycle contract. Use a staging directory, checksum/integrity checks, path-containment checks, a managed receipt and an atomic final activation step where supported. Reject unsafe archives, incompatible artifacts and unexpected downgrades. A failed update leaves the active installation intact; rollback restores the previous managed version. Uninstall removes managed installation files and preserves user data unless a separate explicit purge scope is authorized.

## Native LAN release gate

The first persistent release must be exercised from a genuinely separate LAN host. Confirm direct access to first-run setup, owner-claim authentication, denied pre-claim library reads, the authenticated dashboard and an authorized operation on port 8767 with no tunnel/proxy requirement. A loopback request from the server or a unit test of the bind configuration does not establish LAN reachability. Record host/firewall/interface assumptions and the second-host result. If this environment cannot perform that check, mark it not run and keep the runtime release gate open.
