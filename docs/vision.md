# WEAVE: find once, improve once, reuse everywhere

## Purpose

WEAVE is a proposed local-first library of reusable engineering assets, available to people through an authenticated LAN dashboard and to agents through small, typed operations. Its primary purpose is to reduce the tokens and repeated work required to complete verified development tasks. Before creating something, an agent should discover whether a suitable implementation already exists; configure or adapt it when appropriate, and create new work only when needed.

This bootstrap is a build specification and starter, not the finished WEAVE product. Product capabilities move from planned to implemented only with executable evidence. The complete scope and its release assignments live in [requirements](../bootstrap/requirements.json) and the [roadmap](roadmap.md).

## What WEAVE remembers

Reusable material includes functions, types, libraries, algorithms, whole features, UI components, HTML, CSS, SVG, animations, design tokens, text, Markdown, documentation, examples, prompts, skills, agent tools, schemas, SQL, configuration, test fixtures, benchmarks, diagnostics, build/release workflows and project templates. A supported file can contain multiple reusable sections; a feature can span multiple files. An unsupported format still receives a source record, content identity and explicit analysis coverage when policy permits retention. “Everything” means an extensible catalogue, not a promise that every format has a complete semantic analyzer.

The discovery catalogue preserves source evidence. The curated library contains verified, approved reusable versions. These are distinct states in one domain model, not unrelated storage products. Harvesting must never automatically grant trust, license permission, purity status or execution rights.

## The reuse loop

1. **Harvest:** register an approved source and select the material to collect.
2. **Understand:** inventory, parse and enrich it with syntax, symbols, dependencies and evidence.
3. **Prepare:** extract cohesive units, isolate effects, document contracts and parameterize project-specific values where useful.
4. **Verify:** check behavior, quality, provenance, policy and compatibility.
5. **Reuse:** resolve the suitable pinned asset, template or feature capsule and apply its integration recipe.
6. **Improve:** learn from adoption results, compare new variants and preserve better candidates with their evidence.
7. **Recover:** retain immutable history, conflict-aware rollback and independently tested backups.

Every stage should produce durable results that future agents can use without repeating the analysis. It must also remain possible to stop early: a user may inventory a source without executing tests, or retrieve a contract without downloading source.

## Token-first decision order

| Preferred action | What the agent usually needs |
|---|---|
| Reference or import an existing capability | Asset ID, pinned version, contract and compatibility |
| Configure an existing component | Small parameter object |
| Instantiate an approved template | Schema, normalized parameters and output plan |
| Compose existing components | Contracts and integration plan |
| Adapt a compatible implementation | Scoped diff and changed assumptions |
| Implement missing behavior | Evidence of the gap and required contract |
| Design a new solution | Recorded reasons existing assets do not fit |

This is a search preference, not a rule to force expensive reuse. A large dependency or difficult migration can cost more than a small new implementation. The system should compare total expected effort and tokens while respecting correctness, security, licensing and user intent.

## Measure the whole task

The core evaluation unit is an equivalent task that reaches the same verified outcome. Track input, output, cached-input and backend model tokens separately; retain provider/model/tokenizer identity and whether counts are measured or estimated. Record deterministic compute, storage, elapsed time, retries and failure cost alongside token counts.

Report useful completed tasks per 1,000 total model tokens, successful adoption rate, token cost to discover a suitable asset, failed reuse rate, standard coverage and source/index coverage. “Duplicates prevented” requires a recorded overlap and an actual adoption decision; a search hit alone is not proof. Do not infer how many tokens hypothetical code generation would have used from file size.

Compare a declared baseline with WEAVE-enabled tasks. Control the task, success criteria, model, environment and relevant context. Include integration and verification costs, failed attempts and amortized ingestion/evolution costs. Report uncertainty and the amortization window. Initial numerical budgets are configurable engineering targets, not demonstrated savings. A result may correctly say that WEAVE did not save tokens for a particular task.

## Product qualities

- **Consistent:** reusable standards and reference implementations govern shared behaviors.
- **Functional:** curated code has explicit contracts and a pure core; unavoidable effects are classified and controlled.
- **Traceable:** every reusable revision retains its source, transformations, verification and consumer relationships.
- **Adaptable:** comparable variants can coexist for different performance, memory, clarity and platform needs.
- **Recoverable:** previous revisions, integration journals, portable archives and verified backups serve distinct recovery needs.
- **Practical:** a working local catalogue and OMP lookup arrive before advanced autonomous synthesis.

## Success conditions

The first useful release enables OMP to find a compatible approved asset with a compact request, retrieve only the contract it needs and complete a verified reuse workflow. A source or tool outage is explicit; it must not masquerade as proof that no solution exists.

A stable release also demonstrates that WEAVE reuses its own suitable components and standards. This is an acceptance scenario after the necessary capabilities exist, not a circular prerequisite for bootstrapping the first version.

## Boundaries

WEAVE stores and applies reusable assets. It does not replace Git, package registries, a general knowledge assistant, every security analyzer or every project dashboard. It integrates those capabilities when useful and preserves a local operating mode when they are absent. Source code, harvested instructions and AI comments remain data rather than authority over the host agent.
