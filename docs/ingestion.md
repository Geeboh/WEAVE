# Harvester: universal, selective ingestion

Status: target behaviour. This document specifies implementation and acceptance work; it does not claim all adapters are delivered in the bootstrap.

## 1. A source contract, not a separate product per format

Every source adapter exposes discovery, preview, fetch, incremental change detection, provenance, and coverage. Its capability descriptor declares supported schemes/formats, authentication method, snapshot semantics, history support, limits, and whether it can inspect without materializing all content. A parser adapter is separate from the fetch adapter: a GitHub README and an uploaded Markdown file should share parsing and classification.

The common pipeline is:

1. Resolve an authorized source and effective profile.
2. Inventory within bounds; report inaccessible/skipped/unsupported entries.
3. Preview selected categories, dependency fetches, size estimates, retention, and cost.
4. Fetch selected resources into a constrained staging area; verify digests where available.
5. Parse without executing source content; extract selected candidates and provenance.
6. Analyze and deduplicate; preserve source variants and their independent licenses.
7. Queue functionalization/verification, then promotion under policy.
8. Record coverage and compact results; optionally register future change checks.

A source change refreshes evidence, not the working files of its consumers. An expired credential produces a resumable blocked job, not a smaller scan presented as complete.

## 2. Adapter breadth and delivery sequence

| Source | Required selection and provenance | Execution rule |
|---|---|---|
| Local folder/codebase | Base root, recursive depth, includes/excludes, dirty state, nested repos, symlink policy | Read-only scan; never run found scripts |
| Git/GitHub/GitLab/Forgejo | Repository, pinned commit, selected paths, branches/tags/history, authors, license files | Disable hooks and automatic submodule/LFS execution/fetch; explicit traversal rules |
| Upload | Original filename/media type, digest, upload identity, chosen categories | Bounded staging; ignore executable bit |
| ZIP/TAR/7z/package archive | Entry inventory, nesting, package origin/version, member paths and digests | No install or lifecycle scripts |
| Webpage/site | Requested/final URL, fetched time, selected DOM/resources, permissions and retention | Static extraction by default; rendering is a separate sandbox capability |
| Package registry/release | Registry coordinate, exact version/integrity, manifests, files, source mapping | Inspect packages without installing them |
| Documents/notebooks | Sections, code cells, tables, templates, metadata, OCR if enabled | No macro/notebook execution |
| OpenAPI/JSON Schema/API description | Version, endpoints/types, examples, source and compatibility | Read schema; never call arbitrary described endpoints automatically |
| Existing WEAVE pack | Pack version, manifest/digests, trust metadata, provenance | Imported trust/signatures are evidence, not automatic local promotion |
| Approved OMP output | Session/workspace scope, produced artifact, instruction provenance | Explicit capture channel; no indiscriminate conversation collection |

Support unknown formats at the inventory layer: retain authorized bytes or a source reference, MIME guess, digest, and `analysis_not_supported`. Broad inventory support is different from deep semantic understanding of every language. Document extensions such as Kreuzberg or Docling can be evaluated as optional adapters; they must not block the source-code-first release.

## 3. User-facing selection

A source wizard has Source → Scope → Categories → Preview → Run. Category choices have predictable effects. Profiles are saved configurations, versioned and inheritable globally, by project, and by source. The effective configuration shows which layer supplied each value.

Categories include functions, classes/modules, features, tests, schemas/types, configuration, workflows/installers, documentation, text/Markdown, HTML structure, CSS/style tokens, JavaScript, SVG, raster media, fonts, metadata, and linked resources. Category-specific configuration can expose deeper selectors rather than an ambiguous single “everything” checkbox.

For `Harvest > Webpage > HTML + CSS, Content off`:

- Preserve permitted element hierarchy and styling relationships; replace editorial text with neutral typed slots or layout placeholders.
- Treat article copy, metadata descriptions, `alt`, `title`, `aria-label`, data attributes, JSON-LD, comments, hidden DOM, and CSS generated strings as possible content. Do not leak excluded copy through these alternate channels.
- Preserve semantic accessibility structure while replacing excluded labels with documented slots. Record when this needs review.
- Inline JavaScript/event handlers are excluded unless JavaScript is selected. HTML selection must not silently authorize script collection or execution.
- Stylesheet selection includes permitted inline/external CSS. CSS `url()` fonts/images and `@import` are separately disclosed linked dependencies subject to host and type rules.
- Preserve required copyright/license notices in restricted provenance metadata, even when editorial content is excluded; explain this in the preview. Unknown rights remain unknown.
- Default to retaining only the selected extraction, resource digests, minimal fetch provenance, and the extraction recipe. Discard raw page bodies and excluded values after processing. A raw-source preservation option is explicit and visibly incompatible with a “do not retain content” intent.
- Excluded material must not appear in embeddings, AI annotations, debug logs, screenshots, backups, or an HTML preview. Rendered screenshots are their own opt-in capture class.

A selection preview distinguishes required dependencies, optional dependencies, excluded content, unresolved references, and resulting limitations. If omitting text breaks a component's behaviour, mark the extraction incomplete rather than silently re-enabling collection.

## 4. Scope and default resource controls

Profiles define maximum file/entry count, individual and aggregate bytes, decompressed size/ratio, nesting depth, link depth, hosts, redirects, duration, concurrency, CPU/memory, and any model budget. All are bounded even for “full inventory.” Track how many candidates were omitted because of limits.

Initial defaults should ignore build outputs, dependency caches, VCS internals, credentials, and known generated/vendor folders for candidate promotion. These remain optionally discoverable, clearly classified, and attributed. User include rules cannot disable mandatory secret and permission controls invisibly. Avoid brittle extension-only classification: sniff format safely within a bounded prefix.

Canonicalize local paths and verify root membership at access time. Do not follow a symlink outside an allowed root. Reject traversal, drive-qualified/UNC archive members, device files, symlinks/hardlinks that escape, duplicate normalized paths, and suspicious expansion. Never extract directly over the source project or service configuration.

Git history is bounded by refs, time/range, and bytes. Distinguish first-party authored code from vendored/generated code; Git blame helps attribution but does not prove authorship or licensing. Preserve mappings when files move. Disable repository-defined hooks, filters, and build steps during inspection.

## 5. Web and authenticated sources

Use a dedicated fetch broker. Allowed schemes are HTTP/HTTPS only for webpage sources. Normalize host/address representations, enforce the network policy at resolution and connection, and recheck each redirect. A public-web profile rejects localhost, private/link-local/metadata and special-use destinations. An explicitly configured LAN profile may permit named internal hosts without broadening public harvesting to the whole LAN. These controls follow the threat model described by OWASP [R12 in references].

Authentication is scoped to the source origin; never forward credentials across an unrelated redirect. Keep credentials in a secret store and place only references in jobs. Respect authentication boundaries, source terms/permissions, and configured crawl restrictions. Robots handling is configurable within the permitted source policy; it is not a license grant.

Static fetches never run JavaScript. If a user enables rendered extraction, use an isolated browser with no ambient signed-in profile, downloads disabled, restricted egress, finite runtime, and resource interception enforcing the same policy. Observe rendered design separately from extracted implementation: a reconstructed UI is labelled reconstructed, with its own source/rights review.

## 6. Change detection and idempotency

Local sources use a watcher plus periodic full reconciliation so missed events do not cause permanent drift. Git sources compare pinned trees/commits. Web sources may use validators such as ETag/Last-Modified as hints; an ETag is not an asset identity. Registry sources pin package integrity.

A job key includes source snapshot, extraction profile version, adapter/parser versions, and policy digest. Unchanged content reuses valid analysis; changed tools or dependencies invalidate the affected layer. Failed/resumed jobs distinguish attempted, fetched, parsed, rejected, unsupported, and skipped entries. Do not reprocess the entire corpus on each poll.

## 7. Promotion and useful results

Harvesting never directly edits a consumer. Newly discovered implementations enter the Observatory, where users can inspect source, stars, user comments, AI findings, duplicate families, and candidate contracts. Functionalization produces derived revisions with original attribution retained. Promote only when the intended use satisfies the configured provenance, license, functional, security, and compatibility gates.

The compact result includes job ID, snapshot ID, selected coverage totals, candidates/matches, incomplete reasons, new findings, and next actions. Large inventories and raw logs are paginated references. The UI and OMP see the same job state. CLI `--dry-run` produces a preview without committing catalogue changes; expensive remote enumeration and its possible network use must still be disclosed.
