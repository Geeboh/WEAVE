# Insight: structural and semantic intelligence

## 1. Different representations answer different questions

Tree-sitter produces concrete syntax trees with incremental updates; WEAVE derives language-specific semantic views and normalized AST-like fingerprints from those trees [R01 in references]. Do not describe all parser nodes as resolved symbols. A matching identifier string is not necessarily a call to the same function.

| Representation | Useful question | Limitation |
|---|---|---|
| Bytes/text/tokens | Have we seen these bytes, words or shapes? | Formatting or naming differences can hide equivalence |
| Syntax tree | Which declarations, expressions and imports exist? | Scope/types/effects may remain unresolved |
| Symbol/reference index | Where is a definition, and what refers to it? | Coverage depends on indexer and build context |
| Call/dependency graph | What must travel with this asset? | Dynamic dispatch/reflection can be unknown |
| CFG/dataflow/taint/CPG | How can data or control reach a sensitive operation? | Frontend/model limits and false findings remain |
| Asset knowledge graph | What implements a standard, derives from an asset, or is consumed by a project? | Relationships require evidence and scope |
| Behavioural contract/tests | Does this implementation satisfy these properties under tested conditions? | Finite tests do not prove all behaviours |

The asset graph links evidence produced by other representations. It does not copy every parser node into a mandatory global graph database.

## 2. Progressive analysis

1. **Inventory:** language/MIME, source digest, license hints, source revision, file/classification metadata. All formats have coverage records.
2. **Syntax:** grammar-backed declarations, subregions, imports, comments/docs, structural fingerprints, parse errors. Embedded JS/CSS regions preserve source byte offsets and encoding.
3. **Semantic:** SCIP or native/LSP adapters resolve symbols, types and references against a pinned environment. Missing dependencies and unresolved edges are explicit.
4. **Deep:** selected Joern/other dataflow, taint, effect and extraction-boundary analysis on useful or risky candidates.
5. **Verification:** focused regression/property/fuzz/differential tests, security checks and workload-specific benchmarks for proposed reuse or transformation.

Tree-sitter and ast-grep supply syntax and structural rewriting; SCIP is a code intelligence interchange; LSP adds language-service interactions; Joern offers code property graphs [R01–R05]. These are adapters with capability/version records. The initial release supports a selected set well, while preserving inventory-only support elsewhere.

Start with Rust, TypeScript/JavaScript, Python, HTML, CSS, Markdown, JSON and common configuration formats according to milestone scope. A language support matrix separately records inventory, parsing, symbols, effect analysis, refactoring, conversion, and verification support. No “all languages supported” badge based only on file ingestion.

## 3. Canonical analysis envelope

An analysis is keyed by exact content and context: source snapshot; analyzer and parser grammar version; query/rule pack; compile flags, features and platform; dependency lock/build context; effective analysis policy. It records duration, resource use, coverage, unresolved symbols, parse recovery/errors, and evidence references.

Scope locations include repository identity, snapshot ID, normalized relative path, byte start/end, and language/encoding. Line/column values are convenience metadata. A moved file receives a new location linked by content/lineage evidence; a symbol is not identified solely by the current line number.

The graph edge envelope includes source node, target node, edge type, context/revision, evidence ID, resolution status, and optional confidence. Examples are `calls`, `imports`, `reads`, `writes`, `implements`, `uses`, `derived_from`, `equivalent_candidate`, `supersedes`, `tested_by`, `conforms_to`, and `consumed_by`.

Confidence is not permission. A `0.99` model similarity score must never be treated as equivalence or authority to patch. Avoid fake precision: deterministic resolution is labelled resolved, a model hypothesis inferred, and unresolved edges unknown. Store model scores only with their scoring method.

## 4. Matching without losing meaningful differences

Use multiple stages to produce a short candidate set:

- Exact digests deduplicate identical stored bytes.
- Normalized syntax ignores safe surface variation such as formatting, while retaining a separate mapping to original text.
- Structural fingerprints find renamed/reorganized patterns; record which normalization rules were applied.
- Contract/capability search compares declared inputs, outputs, errors, environments and guarantees.
- Optional embeddings retrieve conceptually related implementations.
- Differential tests compare observable behaviour on explicitly selected data.

Never normalize away security-relevant literals, overflow choices, validation order, error semantics, Unicode handling, encoding, platform conditions or dependency versions and then claim equivalence. Sensitive semantic differences remain features in comparison. Tests sample the accepted contract domain and adversarial/error cases; the original implementation can itself be wrong.

Duplicate families preserve all sources, variants, licenses and decisions. Consolidation recommends a canonical implementation for a stated context, rather than deleting inconvenient alternatives. Track why a candidate was rejected and invalidate that decision only when its relevant inputs change.

## 5. Extraction boundary analysis

For a candidate function/feature:

1. Resolve free variables, imported types/functions, constants, macros/generated code, resources and environment assumptions.
2. Compute a conservative dependency closure and identify cycles/strongly connected components.
3. Mark time, randomness, filesystem, network, database, subprocess, global state, mutation, and nondeterministic iteration dependencies.
4. Split cohesive pure transformations from effect ports and interpreters. A callback argument is not automatically a pure dependency.
5. Attach tests, schemas, examples, licenses and integration instructions to the extracted asset.
6. Explain unresolved dependencies and the smallest useful unit that can be verified.

Outputs are pure atoms, compositions/capsules, or explicit effect adapters. The smallest line count is not the target: a coherent parser with a stable contract can be more reusable than fifty fragments that require extensive agent reasoning to assemble.

## 6. Impact and reconciliation

A proposed change traverses current adoption pins, templates/instantiations, standards/golden references, and transitive dependency edges. It includes coverage limits. A project that copied code without registering adoption may only be an inferred consumer; report the discovery method instead of claiming the graph is complete.

A plan records old/new revision IDs, affected files and preimage hashes, dependency changes, expected standard/purity/security effects, tests, estimated token/work cost, rollback mechanism, and authorization scope. Re-run relevant graph analysis after patching and check consumer tests. A newer library implementation is a candidate, not automatic evidence of benefit.

The Graph Explorer and all companion lists share search/filter/group/sort/saved-view semantics. Graph queries have node/depth/time limits and continuation tokens; OMP requests the small dependency slice it needs rather than receiving the whole graph.

## 7. Cache and correctness controls

Cache syntax by content+grammar; semantic results additionally depend on dependency/build context; eligibility depends on current policy and findings. Use reverse invalidation edges for imported declarations and public contracts. Never reuse a cached “safe to adopt” decision solely because source bytes are unchanged.

Do not build an expensive global index before delivering useful exact/keyword search. Measure query recall, false match rate, stale result rate, parser coverage, analysis cost, and successful reuse. Cache embeddings by source, chunking/normalization, model/version and privacy scope; deleting or redacting a source invalidates all derived representations.

Analyzer subprocesses are untrusted workloads too. Restrict their filesystem, egress, CPU, memory and runtime; language servers and indexers can invoke compilers or read project settings. Disable automatic dependency installation and repository command hooks. Native grammar plugins are executable code and require installation policy rather than arbitrary loading from a harvested repository.
