# ADR 0001: Rust modular monolith with replaceable adapters

Status: accepted for bootstrap implementation planning.

## Context

WEAVE spans harvesting, reuse, standards and recovery. Splitting every named subsystem into a separately deployed service would add coordination and operating cost before useful reuse exists. The previous design selected Rust for the core and React/TypeScript for the dashboard.

## Decision

Keep a Rust workspace with a pure domain layer, application operations and effect adapters. Serve CLI/REST/MCP/OMP and the dashboard from common operations. Keep heavyweight analyzers and untrusted execution in constrained worker processes. Use SQLite/FTS5 and a content-addressed store initially; graph relations are queryable records, not a mandatory external graph cluster.

Language-specific workers are permitted where an established analyzer requires them. Introduce a new long-running service or datastore only for a measured requirement and a migration/operating plan. Basic offline library access never depends on an embedding/model provider.

## Consequences and evidence

This reduces early deployment burden while preserving module ownership. Modules still require stable contracts and effect boundaries. Test actual concurrency before changing the datastore. The architecture document specifies storage and job invariants. Bootstrap verification must distinguish document/schema checks from actual Rust compilation and runtime qualification; a missing toolchain is reported, never converted into a pass.
