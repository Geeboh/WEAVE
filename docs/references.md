# Verified technical references

Checked 1 December 2026 for the bootstrap design. These links document existing technology capabilities; WEAVE-specific policies and workflows in this package are proposed design decisions. Pin and test implementation versions at their milestone. No third-party code or documentation is copied wholesale into the package.

## R01 — Tree-sitter

[Official introduction](https://tree-sitter.github.io/tree-sitter/) and [repository](https://github.com/tree-sitter/tree-sitter). Incremental concrete syntax trees support the syntax layer; semantic/effect claims require more analysis. Grammar/binding support differs by language.

## R02 — ast-grep

[Official rewrite guide](https://ast-grep.github.io/guide/rewrite-code.html). Structural search and rewrite recipes are candidates for deterministic transformations; a matching rewrite still needs WEAVE's contract and integration checks.

## R03 — SCIP

[Official protocol repository](https://github.com/scip-code/scip). The older [sourcegraph/scip URL](https://github.com/sourcegraph/scip) currently redirects here. Use SCIP as symbol/reference interchange where a compatible language indexer and build context exist.

## R04 — Language Server Protocol

[Official LSP 3.17 specification](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/). This is a named compatibility baseline, not a claim every server supports every capability. Negotiate capabilities and pin language-server versions.

## R05 — Joern

[Official code property graph documentation](https://docs.joern.io/code-property-graph/). Supports deeper program analysis through its graph representation and tooling. Choose supported frontends for specific jobs rather than requiring a deep graph for every stored file.

## R06 — SQLite backup

[Online Backup API](https://sqlite.org/backup.html) and [API details](https://sqlite.org/c3ref/backup_finish.html). Use a supported database snapshot mechanism; WEAVE must additionally capture a consistent immutable-object closure.

## R07 — SQLite WAL and search

[WAL documentation](https://www.sqlite.org/wal.html) and [FTS5 documentation](https://sqlite.org/fts5.html). WAL requires same-host coordination and is not a network-filesystem deployment design. FTS5 supplies the initial indexed text-search layer.

## R08 — JSON Schema

[Draft 2020-12](https://json-schema.org/draft/2020-12) and [annotations guide](https://json-schema.org/understanding-json-schema/reference/annotations). `default` does not populate absent values during validation. WEAVE explicitly resolves defaults and validates effective parameter/settings objects.

## R09 — restic

[Repository checks](https://restic.readthedocs.io/en/stable/045_working_with_repos.html) and [restore guide](https://restic.readthedocs.io/en/stable/050_restore.html). Structural verification and reading backed-up data are different checks; WEAVE adds application-level restore drills. Resolve a tested engine release at implementation.

## R10 — OSV-Scanner

[Official repository](https://github.com/google/osv-scanner). Candidate dependency-vulnerability adapter. Pin scanner and advisory inputs, preserve coverage/freshness, and do not treat absence of findings as a guarantee.

## R11 — ScanCode Toolkit

[Official documentation](https://scancode-toolkit.readthedocs.io/en/stable/). Candidate source/package license, copyright and provenance scanner. Store detected evidence separately from declared source notices and rights decisions.

## R12 — OWASP SSRF prevention

[Official cheat sheet](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html). Source for fetch-broker threat coverage such as redirects, normalized IP forms, internal/metadata addresses and egress restrictions. WEAVE distinguishes explicit LAN sources from a public-web profile.

## R13 — GitHub contents API

[Official repository contents documentation](https://docs.github.com/en/rest/repos/contents). Repository content/archive retrieval is an API concern, not HTML scraping. Use tree/Git mechanisms where contents listing limits require them; bind ingestion to exact revisions.

## R14 — REUSE

[REUSE specification 3.3](https://reuse.software/spec-3.3/) and [specification index](https://reuse.software/specifications/). Named baseline for per-file copyright/licensing declarations. Future version adoption requires deliberate compatibility review.

## R15 — Model Context Protocol

[Tools specification, 2025-11-25 baseline](https://modelcontextprotocol.io/specification/2025-11-25/server/tools). Tool inputs and outputs have schemas; compact structured output is useful. Count the actual serialized response, including any client-compatible text duplication, rather than assuming structured output is free.

## R16 — Oh My Pi

[Extension guide at reviewed commit e69e49b8ef78e8f1d00256c78196fdff76c123b1](https://github.com/can1357/oh-my-pi/blob/e69e49b8ef78e8f1d00256c78196fdff76c123b1/docs/extensions.md). Verified through the GitHub connector during package preparation. Integration must check the installed OMP API rather than assume the moving main branch matches this baseline. The package's agent protocol document owns detailed commands and extension requirements.

## R17 — User-provided conceptual reference

[Functional programming overview](https://en.wikipedia.org/wiki/Functional_programming). Supplied in the planning conversation as background. The normative WEAVE contract is [functional-programming.md](functional-programming.md); finite tests and purity classifications are never represented as a proof of universal safety.

## Optional adapters requiring a milestone evaluation

Kopia, sqlite-vec/other vector backends, OpenRewrite, Semgrep/Opengrep, specialist secret scanners, document/OCR engines, and other language indexers remain replaceable candidates. Their appearance in brainstorming is not a commitment to install all of them. Evaluate licenses, supported languages/formats, maintained versions, resource cost, offline behaviour and overlap before adding an adapter. Record the decision and a representative contract fixture rather than silently introducing another mandatory subsystem.
