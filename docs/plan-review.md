# Consolidated plan review

This document reconciles the full WEAVE design conversation into one implementation direction. Earlier examples and proposed command names remain concept material where they differ from the versioned contracts in this package.

## What is preserved

| Planning area | Consolidated requirement |
|---|---|
| Primary aim | Minimize total agent token use through suitable reuse, deterministic work, small contracts and cached evidence. |
| Scope | Reusable code and all other engineering assets; extensible formats and subsection/multi-file extraction. |
| Human interface | LAN dashboard, source/library exploration and shared sort/filter/group across collection views. |
| Asset management | Attribution, history, rollback, stars, ratings, tags, human comments, AI annotations and reversible removal. |
| Standards | Flag vetted assets as executable standards; inheritance, exceptions, golden examples, drift and remediation. |
| OMP release example | Simple one-line install/update/uninstall, human-readable instructions, runnable quickstart; optional online demo. |
| Functional design | All curated code follows the applicable FP contract; isolate unavoidable effects with explicit capabilities. |
| Workshop | Clean/simplify/optimize/modernize/harden/extract, convert language and convert to template. |
| Template Forge | Documented JSON Schema parameters, invariant/secret handling, presets, deterministic rendering and safe regeneration. |
| Growth | Compare new alternatives, preserve useful variants, merge/recombine/compose and retain complete contribution lineage. |
| Safety | Scheduled security/quality analysis and bounded automatic remediation, with evidence and authority checks. |
| Preservation | Immutable revisions, integration rollback, export/archive, consistent backup and tested restore. |
| Analysis | Tree-sitter, AST, ast-grep, semantic indexes, LSP, code graphs, CPG/dataflow and knowledge graph enrichment. |
| Harvest | Folder/codebase, uploads, Git hosting/history, webpages/sites, archives/packages, notebooks, documents and schemas. |
| Selective ingestion | Independent category controls, including HTML + CSS with textual content excluded. |
| Agent commands | Harvest/find/assess/reconcile/plan/apply/verify/rollback/status and reuse-first policy; typed tools underneath. |
| Operational experience | Global install, onboarding, settings inheritance/reset, doctor/fix, comprehensive logs and ZIP self-analysis. |
| Ecosystem | Optional CANOPY, NOESIS, FAR, Documenter, Embercache and complementary context/semantic tools. |

The machine-readable [requirements ledger](../bootstrap/requirements.json) assigns every requirement to a specification and acceptance scenario. It includes the user's requirements and accepted implementation recommendations, identified separately by `origin`.

## Corrections made before implementation

### Functional programming is a design constraint, not a security proof

Pure functions make isolated reasoning and testing easier. They can still have wrong logic, denial-of-service behavior, unsafe dependencies or security-relevant outputs. A pure planner does not make a multi-file update transactional. The product must report purity evidence separately from functional correctness, security status and recovery guarantees. Effect adapters are an explicit asset class; they are never labelled pure.

### Atomic means cohesive, not microscopic

Extract the smallest useful cohesive capability with its contract and dependency closure. Avoid fragmenting an implementation into hundreds of trivial functions that increase navigation and token cost. Compound capsules can compose pure atoms and declared effect interfaces without hiding dependencies.

### All formats does not mean all parsers on day one

M1 inventories all allowed files and preserves explicit coverage. Format-specific structure and semantic fidelity arrive through adapters. Advanced analysis remains optional. “Unsupported” and “partially analyzed” are first-class states, not success labels.

### A newer implementation is not automatically better

Ranking is context-dependent and evidence-backed. Keep variants when they trade speed for memory, clarity, compatibility or obligations. Structural/semantic similarity proposes a comparison; it is not an equivalence proof. Benchmark noise must not cause repeated promotion and rollback.

### Minimize total tokens, not only one tool response

Model-driven harvesting, summarization, retries and repair count toward cost. Expensive preprocessing needs an amortization case. Small responses must retain essential uncertainty and policy warnings. A stable contract and direct action can avoid transferring source entirely; truncated output without a cursor is not an acceptable optimization.

### Backups belong in the first persistent release

M1 includes consistent snapshots and an isolated restore drill before valuable user metadata accumulates. M7 expands destinations, portable packs and disaster recovery. History, archive and backup address different failure classes and cannot substitute for each other.

### Standards identifiers are unambiguous

Earlier planning used `WEAVE-REC-001` for both recovery and reconciliation. This package reserves `WEAVE-RCV-*` for recovery and `WEAVE-RCN-*` for reconciliation. Existing references from earlier notes are migration aliases only and must not be reused for new records. Other proposed namespaces remain CORE, FP, SEC, VER, REUSE, TPL, EVO, SYN, ARC, LIN, AST, GRF, IDX, BKP, HRV, SRC and OMP.

### User preferences and source authority remain distinct

Ratings, stars and AI annotations inform discovery. They do not grant execution permission or promote a standard. A user's deliberate instruction can be recorded as policy in an authorized workflow; arbitrary text inside an asset or comment cannot become an instruction to an agent simply because it was retrieved.

### Universal UI features share one implementation

All collection views use the same query, sort/filter/group and preference model. Graphs expose accessible table companions and bounded neighborhoods rather than trying to sort a visual layout. The backend validates every query and access scope, including exports and bulk actions.

### One operation model serves every interface

The CLI, REST API, MCP/OMP bridge and dashboard call a common domain/job layer. Do not create separate plan histories or policy logic per interface. Command aliases can support discoverability, but supported operations must be advertised truthfully.

### OMP compatibility must be tested, not assumed

Register one `weave` extension command and dispatch subcommands. Use supported root extension API imports and declare the tested OMP host range. Avoid volatile internal UI imports. MCP is an additional integration path, not a promise that an unbuilt extension is already available.

### Public source is not an automatic reuse license

Track source/license evidence and intended use. Unknown rights remain unknown. Reconstructed designs, observed patterns and directly extracted code have different provenance. Excluding content from a webpage harvest includes durable storage, logs, embeddings and previews, not merely hiding the text in the UI.

### Bootstrap truth is explicit

The package version is `1.0.0`; the product begins at `0.0.0`. A JSON acceptance scenario is a specification. Only an executed test with recorded evidence is a pass. A compile check unavailable in the delivery environment is recorded as not run, not silently converted to success.

## Review recommendations incorporated

1. Deliver a narrow useful OMP path early, with a language capability matrix and source-coverage reporting.
2. Separate canonical data from reconstructible search/graph/embedding indexes.
3. Pin revisions in plans, adoptions, templates and standards; use preconditions at apply time.
4. Treat every autonomous activity as a budgeted job with cancellation, retry limits and evidence retention.
5. Keep tests and source analysis isolated from host authority; scanning never invokes project hooks.
6. Build recovery and diagnostics alongside persistence, rather than adding them after autonomous writes.
7. Retain human decisions and rejected experiments so future agents avoid repeating failed work.
8. Keep optional companions independently versioned; discover capabilities instead of hard-coding their installation paths.
9. Define clean install/upgrade/uninstall as release scenarios and preserve user data by default.
10. Measure successful reuse and failed reuse, not catalogue size as a proxy for value.

## Decisions left deliberately configurable

The package supplies initial policies, not irrevocable personal preferences: source roots, ports, model providers, storage destinations, retention, scan cadence, reuse mode, release approval, telemetry, data sharing and language priorities. The roadmap uses TypeScript/JavaScript for the first semantic slice because OMP assets benefit directly; a different first language requires an explicit scoped decision and adjusted fixtures, not a redesign of the model.

Any package license remains a repository-owner decision unless an existing repository license resolves it. Harvested assets retain their own obligations independently of the WEAVE implementation license.
