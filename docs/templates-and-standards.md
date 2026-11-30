# Template Forge and Standards

## 1. Reuse at the right level

Prefer an existing dependency or reusable function with explicit configuration when that is simpler than generating another copy. Use templates for file structures, project starters, UI composition, text/documents, configuration, and cases where generation is the intended integration. Every instance records its exact template revision, effective parameters, renderer/dependency version, output digests and adopted standards.

A template can represent one Markdown section or an entire feature capsule. Both are discoverable by capability and expose a small parameter schema so OMP need not read implementation files before deciding whether to use them.

## 2. Convert to Template

The conversion action analyzes project-specific values, classifies them, proposes parameter definitions, renders test examples, and creates a candidate template revision. It does not indiscriminately replace every literal.

| Value | Treatment |
|---|---|
| Product name, path, URL, port, identifiers | Typed parameters with context-specific validation |
| Colour/spacing/font choices | Design tokens or theme references, with accessibility checks |
| Optional capabilities | Feature choices with compatibility constraints |
| Policy knobs such as retry limits | Parameterize only when variability is intentional |
| Derived values | Deterministic derivation from declared inputs; do not ask OMP to fill inconsistent duplicates |
| Algorithmic/protocol/security invariants | Preserve and document as fixed |
| Credentials or private source values | Redact and replace with scoped secret references; never use as sample/default |
| Dependency/backend choice | An allowlisted adapter selection with explicit environment requirements |

The UI shows original value category, proposed name/type, description, required/default status, validation, affected output locations, confidence and fixed/derived/secret markers. Review focuses on ambiguous variability and behavioural changes. The renderer uses AST transformations, typed configuration and context-aware serializers rather than arbitrary text replacement in executable contexts.

## 3. Parameter contract

Use JSON Schema draft 2020-12 as the interoperable parameter contract. Every parameter needs a description and useful example; include bounds, enums, formats where enforced, patterns only when justified, conditional fields, dependent choices, and strict handling of unexpected properties. Resolve references from a pinned local registry; do not fetch arbitrary remote schemas during rendering.

JSON Schema `default` is an annotation, not an instruction for validators to populate a missing field [R08 in references]. WEAVE therefore has an explicit pure resolution stage:

1. Read the caller's values and named preset revision.
2. Apply the documented precedence: template defaults → preset → project values → invocation values, respecting fixed/inherited policy.
3. Compute allowlisted derived values; resolve only secret references, not secret contents in a plan.
4. Validate the complete effective parameter object and cross-field contract.
5. Return effective values with source-of-value metadata and a digest; redact sensitive values.

A required value without a permitted default blocks instantiation with a compact actionable error. OMP may infer declared fields from project metadata but cannot invent user choices or secrets. Parameter inference is separately recorded and can be reviewed. Schema defaults themselves and examples must validate in the bootstrap/release gate even though generic JSON Schema does not force this.

## 4. Deterministic rendering and update

Pin input objects, effective values, renderer version, dependency locks and environment assumptions. Generate into staging, validate paths and content, run relevant checks, then produce a patch/manifest. Templates cannot execute arbitrary hooks. Any effectful post-step is a separate declared capability with authorization and tests.

A generated output stores its base version. Updates use a three-way comparison of the previous generated base, current user files, and newly rendered result. Preserve user changes or report conflicts; do not replace edited files because their names match the template. Unknown base/preimage means a plan requires investigation, not force overwrite.

Tests cover representative presets, required/default/conditional parameters, invalid and injection inputs, reproducibility, standards, and preservation of user edits. An output can be rendered reproducibly while still being incorrect; validation status remains separate.

## 5. Reverse templating and composition

When several implementations share a structure, Template Forge may propose a common template, parameter presets and optional components. Keep each original source/rights record and test the candidate against the meaningful variations. Incompatible semantics remain variants rather than an over-generalized option set.

Composition resolves dependency and contract compatibility before rendering. Record which assets supply each feature and which standards apply. Avoid an unbounded scaffold that includes every subsystem by default. The goal is lower integration and reasoning cost, not a maximal number of toggles.

## 6. Standards are first-class assets

A Standard is a versioned policy with applicability, normative requirements, reference implementations, executable checks, examples, migration guidance, and exception rules. Marking a library asset “Standard” nominates or links it; it does not convert a popularity score into a mandatory organization-wide rule.

The effective policy resolves global → ecosystem → project scopes. A child may add stricter rules. Weakening an inherited requirement requires a recorded authorized exception with rationale, scope and expiry. Detect contradictory requirements rather than choosing whichever file is read last. The dashboard shows effective requirements and where each came from, with reset/inheritance controls per field, section and entire project.

Checks return pass, fail, not_applicable, blocked or unsupported, with evidence. Merely finding a README line containing “install” cannot prove installation works. Standards should distinguish mechanical checks, integration tests, and human judgments. Accessibility, clarity and suitability may require mixed evidence.

## 7. Initial standards register

| Identifier | Purpose |
|---|---|
| WEAVE-CORE-001 | Token-first architecture and honest cost measurement |
| WEAVE-REUSE-001 | Search, evaluate and reuse before new implementation |
| WEAVE-FP-001 | Functional cores, controlled effects and contracts |
| WEAVE-SEC-001 | Security evidence and bounded autonomous remediation |
| WEAVE-VER-001 | Immutable revisions, history and rollback |
| WEAVE-TPL-001 | Schema-driven deterministic templates |
| WEAVE-EVO-001 / WEAVE-SYN-001 | Evidence-based improvement and composition |
| WEAVE-ARC-001 / WEAVE-LIN-001 | Portable archives and contribution lineage |
| WEAVE-AST-001 / WEAVE-GRF-001 / WEAVE-IDX-001 | Structural analysis, graphs, incremental coverage |
| WEAVE-BKP-001 / WEAVE-RCV-001 | Consistent backups and tested recovery |
| WEAVE-RCN-001 / WEAVE-RCN-002 | Codebase comparison and staged application |
| WEAVE-HRV-001 / WEAVE-HRV-002 / WEAVE-SRC-001 | Ingestion, selection, source/rights provenance |
| WEAVE-OMP-001 | Compact agent operations and integration compatibility |

The earlier conversation reused `WEAVE-REC-001` for recovery and reconciliation. This package resolves that collision as `RCV` and `RCN`; import old draft references only with an explicit mapping. Do not silently attach an old ID to the wrong policy.

## 8. First practical standard: OMP plugin releases

A compliant plugin release has clear purpose/prerequisites; documented, verified single-line install/update/uninstall; a minimal quickstart with expected output; optional online runnable demo where feasible; diagnostics/doctor; update and rollback guidance; changelog/version; clean installation, upgrade and removal tests; and attribution/dependency metadata.

One-line commands must refer to real release artifacts or the supported package manager after that path is verified. Do not document a fictional npm package or `curl | shell` endpoint in the bootstrap. Uninstall removes managed installation artifacts and offers an explicit data-retention choice. Updates stage verification and a recovery checkpoint before switching versions.

WEAVE should implement and consume its own standards and shared UI/settings/diagnostic assets. Standard packs for LAN dashboards, data explorers, settings inheritance, diagnostics/bundles, release engineering, documentation and safe automation become reusable project starters. Their adoption is measured by conformance and successful reuse, not by the number of policy documents.
