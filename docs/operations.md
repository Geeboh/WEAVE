# Deployment and operating model

## Native LAN access

WEAVE is a standalone service with a native HTTP dashboard. The normal address is `http://<server-LAN-IP>:8767`. Default binding is `0.0.0.0:8767`; actual LAN interfaces and usable URLs are shown at launch, together with a terminal QR code. `0.0.0.0` is a listen address, not a URL for the user to open.

First-run setup is also reachable directly over the LAN. A single-use, expiring owner code is delivered through the local install/launch output. Only the minimal setup shell is available before claim; source lists, settings, assets, jobs and credentials stay inaccessible. Rate-limit attempts and make owner creation atomic. Never put a reusable credential in logs or a QR link.

No SSH tunnel, forwarding command, localhost browser or external reverse proxy is required. Optional native TLS and reverse-proxy support can add transport protection. An explicitly selected loopback-only profile is allowed, but it cannot silently replace the default LAN mode.

The installer/release gate must prove a second host can reach onboarding, authenticate and browse. Test unauthenticated denials as well. For containers and LXCs, the native service must listen on their LAN interface; report routing/firewall problems rather than claiming reachability from a localhost check. Avoid altering host firewall/router settings automatically.

## Layout and service ownership

Keep application releases separate from runtime configuration, the catalogue, immutable objects, job scratch space and backup destinations. The installer owns only its documented application paths and links. User data survives update, uninstall and binary rollback.

The production service runs as a constrained user, not as root merely to scan files. Only explicitly selected source roots are readable. Separate scan, test-runner, remote-fetch and restore capabilities; a parse job should not inherit an unrestricted shell.

The M1 Linux release must install and start a persistent service under the selected user/system manager and verify native LAN access. The current bootstrap installer installs a CLI artifact only; the future server and service-manager layer are an explicit M1 task and release gate. See [release-engineering.md](release-engineering.md).

## Configuration and onboarding

The dashboard configures source roots, allowed remote destinations, storage, identity/authentication, advertised URL, job limits, parsers, model privacy, backup destinations and test recovery. Explain each setting in plain language, show its effective value and origin, and offer reset of one control, one section or all project overrides.

An enabled backup setting without a configured destination is **not ready**. A configured model with missing credentials is **unavailable**. A missing parser is **unsupported**. These states must be clear in both the UI and compact agent response.

## Health and maintenance

Use a minimal liveness response without library details. Authenticated readiness includes database/object-store state, queue capacity, required migrations, source coverage, access policy, recovery readiness and advertised LAN address. API clients use versioned capabilities and tolerate optional adapters being absent.

A graceful shutdown stops claiming jobs, records checkpoints, cancels or drains active work within its deadline, closes transactions, and leaves restartable jobs with explicit state. Source watchers periodically reconcile because event streams can lose changes. Model and analyser failures do not block read-only browsing of previously qualified assets.

Updating requires a compatible release, verified artifact, pre-migration snapshot and recoverable cutover. A binary rollback cannot reverse arbitrary schema changes or external effects. Check schema compatibility and perform a tested data restore when needed. Keep security quarantine/revocation overlays effective during recovery.

## Storage budgets

Separate policies control source retention, immutable revisions, verified assets, graph/index caches, generated candidates, test outputs, logs and backups. Present deduplicated physical size and logical asset size separately. Garbage collection traverses live references and retention roots, respects backup snapshots and quarantines, and provides a reviewable plan before irreversible removal.

## Release channels and support

Default to explicit stable release selection when stable releases exist. Development/pre-release channels are opt-in. The UI should show installed and available versions, compatibility, change summary and update result. Show the same lifecycle operations through the CLI and dashboard; neither should implement a separate updater.

See [the settings specification](dashboard-and-settings.md), [the threat model](security-and-trust.md) and [recovery design](vault-and-recovery.md) for detailed requirements.
