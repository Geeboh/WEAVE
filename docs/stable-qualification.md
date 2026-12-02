# WEAVE 1.1.1 development-cycle qualification

Version `1.1.1` is the current stable development-cycle release.

## Release audit

- Native LAN dashboard, authenticated operations, immutable catalogue, recovery, diagnostics, standards, templates, reconciliation, verification, archive containment, workshop, vault, and evolution foundations are implemented.
- Optional MCP and OMP integrations are explicitly unavailable and do not block core use.
- External feeds, execution adapters, remote destinations, key recovery, and full language runners remain documented exclusions rather than advertised stable features.
- The second-LAN-host check is deferred to final-product UAT. The current development cycle carries an owner-approved waiver, which is not final-product qualification evidence.

## Final-product UAT gate

AC-097 remains open until final-product UAT records a genuinely separate LAN host, firewall, and interface assumptions, plus:

- Direct setup-shell access at the advertised LAN address on port `8767`.
- Denied pre-claim library and configuration access.
- One-time owner claim and code reuse rejection.
- Authenticated dashboard and API access after claim.
- No SSH tunnel, reverse proxy, or host-local browser prerequisite.

The current-cycle waiver does not close this gate.

## Evidence

- Rust workspace tests, Python tests, clean pack verification, brochure check, installer lifecycle, and native LAN dashboard smoke passed on the release artifact.
- Release metadata, checksums, tag identity, and CI are verified.
- Original source, rights, lineage, policy, recovery, and diagnostic limits remain explicit.

## Stable scope

Stable means the advertised local native service and documented bounded operations. Excluded integrations remain unavailable and cannot silently execute or claim support.
