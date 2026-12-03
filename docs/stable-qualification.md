# WEAVE 1.1.2 development-cycle qualification

Version `1.1.2` is the current development-cycle baseline. M8 operational qualification remains in progress.

## Release audit

- Native LAN dashboard, authenticated operations, immutable catalogue, recovery, diagnostics, standards, templates, reconciliation, verification, archive containment, workshop, vault, and evolution foundations are implemented.
- Optional MCP and OMP integrations are explicitly unavailable and do not block core use.
- External feeds, execution adapters, remote destinations, key recovery, and full language runners remain documented exclusions rather than advertised stable features.
- AC-097 is not a development-cycle requirement. Retain the real second-LAN-host test for final-product UAT; current-cycle records must not claim final-product qualification.
- The M8-T05 audit reports `product_services=not implemented`; service lifecycle and installed operational gates remain open.

## Final-product UAT gate

AC-097 remains open until final-product UAT records a genuinely separate LAN host, firewall, and interface assumptions, plus:

- Direct setup-shell access at the advertised LAN address on port `8767`.
- Denied pre-claim library and configuration access.
- One-time owner claim and code reuse rejection.
- Authenticated dashboard and API access after claim.
- No SSH tunnel, reverse proxy, or host-local browser prerequisite.

This final-product UAT gate remains outside current development requirements.

## Evidence

- Rust workspace tests, Python tests, clean pack verification, brochure check, installer lifecycle, and native LAN dashboard smoke passed on the release artifact.
- Release metadata, checksums, tag identity, and CI are verified.
- Original source, rights, lineage, policy, recovery, and diagnostic limits remain explicit.

## Stable scope

Stable means the advertised local native service and documented bounded operations. Excluded integrations remain unavailable and cannot silently execute or claim support.
