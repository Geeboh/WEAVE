# Asset model and immutable knowledge

WEAVE stores useful material from every supported source without confusing a discovery with an approved reusable component. The same model covers functions, effects, whole features, HTML, CSS, SVG, text, Markdown, documents, configuration, workflows, schemas, tests, prompts, skills, templates, standards and opaque files.

The initial product uses SQLite for transactional metadata and full-text search, with immutable content-addressed objects on disk. A graph database and vector index are optional derived services. Neither may become the only place where provenance, relationships or approved assets exist.

## Identity and revisions

Three identities serve different purposes:

| Identity | Meaning | Changes when |
|---|---|---|
| `asset_id` | Stable conceptual capability, such as an atomic file writer | A genuinely different capability is created |
| `revision` | SHA-256 of an immutable revision manifest | Content, declared contract, dependencies, effect declaration or immutable attribution changes |
| `object_digest` | SHA-256 of exact stored bytes | Those bytes change |

Human names and paths are labels, never primary identity. A source path can move while an asset remains the same. The catalogue preserves aliases and relocation observations. Multiple assets may reference the same object; deduplication must not collapse independent attribution or access rights.

An asset response is a **read model at a pinned view snapshot**. Its content revision is immutable, while lifecycle, open security findings, evidence availability and recommendations are current observations at that snapshot. The asset JSON contract therefore includes `view_snapshot`: consumers must not interpret an old response as the current security decision.

Canonical revision hashing uses UTF-8 JSON with documented key ordering and explicit schema version; reject non-finite numbers and duplicate keys before canonicalization. Hash the revision manifest body, excluding its own digest, catalogue state, signatures and mutable social metadata. Binary/text object digests always hash the original bytes. Do not normalize line endings before raw-object hashing. A semantic fingerprint is a separate analysis output.

The bootstrap does not yet implement the canonical serializer, object store or migrations. These are M1 deliverables, with collision handling, interrupted-write and snapshot tests.

## Source observations and attribution

Each contribution retains source ID/type, sanitized locator, exact commit or version when available, content digest, path/range, retrieval time, author attribution, license observations and a contribution description. Several origins can contribute to one synthesized asset. Preserve the parents and what came from each; do not assign all credit to the last transforming agent.

For a webpage, keep the authorized page origin and extraction method. Reconstructed behavior or appearance is labeled an observation or generated reconstruction, not recovered original implementation. Source inclusion choices are binding: collecting HTML/CSS without content cannot retain editorial text in a hidden raw-page cache. Transient parser buffers have bounded lifetimes and excluded text is discarded. Store only the selected material and minimal attribution needed to explain origin.

Unknown license status stays unknown. A source being public or downloadable does not grant reuse/distribution permission. License suitability depends on the intended operation and target policy. A legal decision handle records its scope; schema validation is not a license clearance. User-owned material can receive an explicit ownership-based decision without inventing an SPDX identifier.

## Relationships and dependency closure

Relationships are typed, directed and revision-aware:

- `derived_from`: extraction, conversion, synthesis or other transformation lineage.
- `implements`: the standard or interface this revision implements.
- `uses`: a required dependency with a pinned revision.
- `replaces`: a migration recommendation with compatibility evidence.
- `variant_of`: a context-specific alternative, with tradeoffs preserved.
- `template_of`: generalization from a concrete source.
- `consumed_by`: observed adoption in a registered project, with installation receipt.

The read model exposes a compact relationship list. Internally, edges also carry origin, confidence, evidence and creation/removal events. An unresolved call or import is an explicit unresolved edge, not an empty dependency list. Strongly connected components may need extraction as a capsule; an arbitrary split is not an independent atom.

The dependency closure includes runtime code, data, environment assumptions, licenses, native components and integration recipes. Tests and examples may be optional export additions; dependencies required for behavior are mandatory unless the export is clearly marked incomplete.

## Functional classification and evidence

`pure_core` code has deterministic behavior given explicit inputs and no externally observable effects or mutation of caller-owned state. `effect_adapter` code declares unavoidable effects and their capability scope. `noncompliant` and `unknown` material stays available for research/refactoring but is excluded from trusted adoption. `not_code` does not exempt executable snippets embedded in HTML, Markdown, notebooks or workflows.

The classifier derives whether an item is executable from inspected content and context. It must not accept an agent-provided `is_code=false` as authority to bypass functional policy. Decomposition creates a pure core plus explicit adapters where needed; original source remains preserved within authorized retention rules.

Evidence records the exact subject revision, analysis-context digest, kind, result, report handle, observation time and expiry. Context covers tool versions, configuration, language/dependency environment, contract revision and applicable standards. Expired, failed, missing or wrong-revision evidence blocks recommendation. Observed passing tests are evidence under a tested contract, never a proof of all behaviors. Formal results must name assumptions, proof artifact and trusted toolchain.

The small Rust core implements these eligibility guards over trusted structured inputs. It does not discover evidence or validate cryptographic provenance. Parsing, signature checks, license decisions, context construction and sandbox execution are boundary responsibilities.

## Lifecycle, popularity and removal

Content lifecycle and recommendation policy are distinct. A typical path is discovered → candidate → approved; deprecated, archived, quarantined and removed are separate dispositions, not an automatic linear deletion pipeline.

- Discovery is broad; approval is deliberately narrower.
- A security block suppresses a recommendation immediately without deleting history.
- Deprecation recommends a replacement; pinned existing consumers remain visible.
- Archive removes an asset from normal recommendations while preserving recoverable history.
- Removal hides it from ordinary use and records a tombstone.
- Purge is an explicitly authorized operation over retained objects, references and backups; it is never a side effect of a normal scan.

Stars, ratings, collections, human comments and AI annotations use separate append/update records with attribution. Human notes and AI observations remain distinguishable. None can overwrite a machine finding or become executable instructions. Popularity can help rank otherwise eligible assets; it cannot override a security, license, compatibility or scope failure.

## Minimal persistent tables

The implementation migration should establish these entities rather than putting everything in a single JSON column:

| Entity | Key contents |
|---|---|
| `assets` / `asset_revisions` | Stable identity and immutable manifest/object references |
| `source_observations` / `source_contributions` | Source identity, revision, extraction span, attribution |
| `objects` | Digest, length, media type, retention references |
| `relationships` / `dependencies` | Revision-aware typed edges and evidence |
| `evidence` / `findings` | Check results, contexts, freshness, independent security blocks |
| `lifecycle_events` / `promotions` | Approved pointers, deprecations, quarantines and rollback history |
| `standards` / `standard_bindings` | Applicable policy versions and scoped exceptions |
| `template_instances` | Template revision, effective parameters, generated/base/user states |
| `adoptions` / `consumer_snapshots` | Where exact revisions were adopted and verified |
| `annotations` / `ratings` / `stars` | Authored opinions, observations and favorites |
| `jobs` / `job_events` / `approvals` | Input snapshots, authorization scopes, checkpoints and outcomes |
| `settings_overrides` / `saved_views` | Explicit override values and UI preferences |
| `backups` / `restore_runs` | Consistent checkpoints, object inventories and recovery evidence |

Use foreign keys, uniqueness constraints, transaction boundaries, schema migrations and compare-and-swap updates to approved pointers. Store append-only audit sequence numbers for recoverable ordering. Object insertion happens by staged write, digest check and atomic publication; a database transaction then references the completed object. Crash recovery discards unreferenced staging files only after the defined retention grace period.

FTS, embeddings, AST indexes, symbol graphs and recommendation caches are rebuildable by default. Their keys include object/revision, analyzer version, relevant settings and dependency context. Mark unavailable indexes explicitly; do not report “nothing exists” merely because a scan failed.

## Adoption and rollback receipt

An adoption receipt pins project root authorization, initial Git HEAD, working tree digest, chosen asset revisions, effective template parameters, policy snapshot, generated patch digest, verification runs and recovery references. A real project write checks those inputs again immediately before application. User changes since planning produce a stale-plan outcome, not an overwrite.

Rollback restores a supported prior state through a new journaled operation. It does not erase history, revoke already sent network requests, undo a published package or imply transactional atomicity across arbitrary external systems. Capability-specific compensation and limits belong in the receipt. Backups and restore are broader recovery operations and preserve current security blocks.
