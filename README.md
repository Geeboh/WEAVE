# WEAVE

## Find once. Improve once. Reuse everywhere.

**The universal reuse and standards engine for AI-assisted development.**

WEAVE will collect useful implementations from our projects and other permitted sources, understand what they do, and give agents an efficient way to use them again. Its primary goal is to **reduce the total tokens required to finish verified work**, including discovery, integration, checking and retries.

An agent should ask for a capability, receive a small set of suitable asset references, and have WEAVE configure or integrate the chosen implementation. It should not have to regenerate a working solution or repeatedly read an entire repository.

**Repository status:** bootstrap package **1.0.0**; product **0.0.0**. This repository contains the consolidated design, build plan, contracts, prompts, validation tools and a small Rust foundation. The production dashboard, ingestion services and OMP integration are planned work. Nothing in this package claims they are already running.

### Start building

Read [START_HERE.md](START_HERE.md), run the package checks, then give your coding agent [the bootstrap prompt](prompts/bootstrap.md). The authoritative backlog is [the roadmap](docs/roadmap.md); [bootstrap/status.json](bootstrap/status.json) identifies the next task.

```sh
git clone https://github.com/Geeboh/WEAVE.git
cd WEAVE
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r requirements-bootstrap.txt
python scripts/verify-pack.py --root .
python -m unittest discover -s tests -v
```

With a compatible Rust toolchain installed:

```sh
cargo test --workspace --locked --offline
cargo run -p weave-cli -- --help
```

## The full vision

| Area | Planned capability |
| --- | --- |
| **Universal harvesting** | Folders, repositories, uploads, GitHub, webpages, archives, packages, notebooks, documents and APIs. Select exactly what to collect: HTML and CSS, for example, with article content excluded. |
| **Everything reusable** | Functions, modules, complete features, HTML, CSS, SVG, text, Markdown, schemas, tests, scripts, installers, workflows, configurations, prompts and templates. Unknown formats still receive a safe inventory record. |
| **A useful LAN dashboard** | Browse, search, sort, filter, group and save views throughout. Manage sources, jobs, standards, graphs, settings, diagnostics and recovery from one place. |
| **Human and agent curation** | Stars, ratings, tags, separate user and AI comments, warnings, reversible removal, source attribution, licenses and immutable history. |
| **Reuse before creation** | Compact agent lookups, typed contracts, reusable recipes, selective retrieval and backend adoption. CLI, REST, MCP and OMP share operations. |
| **Codebase reconciliation** | Harvest a codebase; assess it against the library; produce a prioritised improvement plan; prepare, verify and apply selected changes with recovery records. |
| **Functional building blocks** | Pure, immutable, explicit code contracts; small composable units; effectful I/O isolated in declared adapters. Raw discoveries cannot masquerade as qualified reusable code. |
| **Standards and templates** | Flag canonical implementations as Standards. Convert project-specific values into documented JSON Schema parameters. Generate consistent project starters and releases. |
| **Workshop and conversion** | Clean, simplify, optimise, modernise, harden, extract, and convert to another language. Preserve lineage; validate contracts and benchmark claimed performance gains. |
| **Deep intelligence** | Tree-sitter, AST search, ast-grep, symbol/type indexes, SCIP/LSP, call/dependency graphs, optional code property graphs, semantic retrieval and Git history. |
| **Evolution and synthesis** | Learn from newer, clearer, cleaner or faster examples. Merge, recombine, compose, specialise and consolidate while preserving useful variants and all contributing sources. |
| **Sentinel** | Periodic security and dependency checks, isolated repair candidates, configurable promotion policy, compatibility gates and consumer impact reports. |
| **Vault** | Portable exports, archives, full and incremental backups, restore drills, selective recovery, history and rollback. Basic recoverability begins with persistent storage. |

Functional programming improves isolation and verification; it does not prove security, equivalence or transactional atomicity. Automated changes remain subject to explicit evidence and bounded policy.

## Agent experience

The proposed OMP command is `/weave`, with subcommands including `harvest`, `find`, `assess`, `reconcile`, `plan`, `apply`, `verify`, `rollback`, `status` and `reuse-first`. These are the target interface, not commands implemented by the bootstrap CLI.

The default search returns references and short compatibility summaries. Full code, large graphs and verbose evidence remain outside model context until requested. Deterministic analysis and patching run in WEAVE. Saved analyses are invalidated by source, dependency, analyser and policy changes.

## Repository map

| Location | Purpose |
| --- | --- |
| [AGENTS.md](AGENTS.md) | Working rules for implementing this repository |
| [docs/plan-review.md](docs/plan-review.md) | Consolidation, corrections and decisions across the original plan |
| [docs/architecture.md](docs/architecture.md) | Service boundaries, storage, jobs and technology choices |
| [docs/roadmap.md](docs/roadmap.md) | Releases, milestones, dependencies and exit gates |
| [bootstrap/requirements.json](bootstrap/requirements.json) | Traceable requirements linked to acceptance specifications |
| [bootstrap/acceptance-cases.json](bootstrap/acceptance-cases.json) | Future product acceptance scenarios; not executed tests |
| [contracts/](contracts/) and [fixtures/](fixtures/) | Validated schemas and positive/negative examples |
| [config/](config/) and [standards/](standards/) | Configuration and initial machine-readable standards |
| [crates/](crates/) | Rust pure core, boundary traits and honest CLI foundation |
| [apps/](apps/) and [api/](api/) | Dashboard boundary and operation catalogue |
| [prompts/](prompts/) | Bootstrap, resume, milestone, audit and release instructions |
| [scripts/](scripts/) and [tests/](tests/) | Package verification, prerequisite checks and bounded diagnostic ZIP inspection |
| [docs/validation.md](docs/validation.md) | What was actually checked, and what remains pending |

## Initial useful release

M1 creates a persistent local catalogue, LAN explorer, attribution and basic backup. M2 adds compact OMP reuse. Later milestones add broader harvesting, standards, templates, reconciliation, transformations, synthesis and security automation. Read the roadmap before assuming a planned feature belongs in the first release.

All integrations with CANOPY, NOESIS, FAR, Documenter and Embercache are optional, versioned boundaries. WEAVE must work on its own.

## Contributing and licensing

See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md) and [LICENSE-DECISION.md](LICENSE-DECISION.md). An outbound license remains an owner decision before redistribution or a product release. Harvested materials retain their own source and licensing conditions.
