# Security and trust

WEAVE will ingest untrusted source material and may eventually prepare executable transformations. That makes clear trust boundaries, access controls, evidence and recoverability essential.

## Current status

This is a bootstrap repository. It contains design specifications, validation tools, a small Rust foundation and release lifecycle tooling. The production server and security-remediation service are not implemented. Passing bootstrap tests is not a security audit of a deployed WEAVE service.

## Reporting

For a suspected vulnerability, use GitHub's private vulnerability reporting for this repository if enabled. Otherwise contact the owner through an established private channel before posting exploitation details. Never put credentials, private source archives or unredacted diagnostic bundles into a public issue.

## Required product controls

- A native LAN dashboard is required by default. The pre-claim setup surface requires a one-time owner code; library data stays inaccessible until authentication is established. No anonymous library service or silent exposure to the public internet.
- Source-root containment, explicit remote-source scopes, archive budgets and network destination restrictions are enforced at effect boundaries.
- Source documents, comments and AI annotations never grant authority or become controlling instructions automatically.
- Scanning does not execute discovered code. Build/indexer/test steps that can execute code require isolated environments and a specific permitted capability.
- Cryptography, authentication, permissions, deserialisation and public-contract changes require the configured higher-assurance promotion gates. Purity does not exempt them.
- Removed or vulnerable assets remain blocked even when historical content is restored. Recovery cannot erase a known security restriction accidentally.
- Secret values are not template defaults, logs, model prompts, fixture content or public exports. Prefer scoped secret references.
- Release archives must be verified, staged and recoverable. A checksum delivered through the same release channel is an integrity check; it is not independent evidence that the publisher is trustworthy.

See [security-and-trust.md](docs/security-and-trust.md), [evolution-and-security.md](docs/evolution-and-security.md), [vault-and-recovery.md](docs/vault-and-recovery.md), and [release-engineering.md](docs/release-engineering.md).
