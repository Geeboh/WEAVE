# ADR 0002: Functional compliance with explicit effects and evidence

Status: accepted.

## Context

The user requires all extracted reusable code to follow functional programming so it can be independently reused. The broader library must still support installers, file operations, network features and existing noncompliant sources. Purity does not prove security or transactional atomicity.

## Decision

Preserve raw discoveries in the Observatory. Admit curated code only under WEAVE-FP-001: pure atoms, compositions with declared effects, or narrowly controlled effect adapters. Functionalization creates a derived revision, never silently changes original projects. Report the evidence level and unknown calls; syntax analysis or finite tests cannot become an unrestricted purity proof.

Do not force every FP technique into every function, or fragment a cohesive asset to minimize line count. Use explicit inputs/configuration, immutable observable data, contracts, composition and typed effect plans. Testing and security policy remain independent gates.

## Consequences

A noncompliant discovery can be useful for investigation without being a default OMP recommendation. Effects remain useful and honest. Behaviour-changing cleanup is a migration. Automated remediation is bounded by policy, verification and recovery, never advertised as 100% safe.
