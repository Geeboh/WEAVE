# Release engineering and one-line lifecycle

WEAVE must be simple to install once and use from the LAN. A product release must provide a version-pinned installer, one-line install/update/uninstall operations, a clear quickstart, authenticated first-run setup, a usable LAN URL and QR code, diagnostics, migration checks and supported rollback.

**This repository currently contains a bootstrap package, not a published product release.** The installer and packager are implemented and exercised against synthetic local artifacts. No downloadable production release is asserted to exist. The Rust CLI is `0.0.0` and does not run the dashboard yet. Runtime/service launch is a mandatory product-release gate, not an optional future enhancement.

## The intended user experience

After an actual qualified version is published, installation has the form the user requested:

```bash
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0/install.sh | sh -s -- install
```

Here `v0.1.0` is an illustrative pinned version, not a claim that this release is currently downloadable. The published `install.sh` embeds that exact version. Source-tree installers require `--version X.Y.Z` because their version placeholder is intentionally unresolved.

The corresponding operations use the same version-pinned script:

```bash
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0/install.sh | sh -s -- update
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0/install.sh | sh -s -- rollback
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0/install.sh | sh -s -- uninstall
```

A release may also expose these through the authenticated dashboard and CLI, using the same lifecycle operation. Updates must show the target version, release notes, compatibility and recovery status. No system-wide upgrade happens merely because an update notification appears.

For users who prefer to inspect the script first, download it, inspect the contents and its published provenance, then invoke `sh install.sh install`. Do not use an unpinned `latest` URL in release instructions. Checksums protect against accidental or inconsistent bytes; downloading both a file and its checksum from one release is not an independent signature or a proof that the software is safe.

## Installation ownership and layout

Default Linux user-global layout:

| Path | Ownership |
|---|---|
| `$XDG_DATA_HOME/weave/app`, or `~/.local/share/weave/app` | Installer-managed application prefix |
| `app/releases/<version>/weave` | Immutable versioned executable |
| `app/current` / `app/previous` | Atomic symlink pointers to managed versions |
| `app/install-receipt.tsv` | Recorded versions, hashes, prefix and command directory |
| `~/.local/bin/weave` | Managed command symlink |
| `$XDG_DATA_HOME/weave/data` | Runtime catalogue and objects; preserved by uninstall |
| Config and chosen backup destinations | User/runtime data; preserved by uninstall |

The installer does not edit shell profiles. It reports the command directory so the user can put it on `PATH` if needed. Paths with spaces are supported; tabs, carriage returns and newlines are rejected. No `sudo` is invoked. An administrator may explicitly choose `--prefix /opt/weave/app --bin-dir /usr/local/bin` and execute with the required privileges; privilege elevation and service scope remain deliberate decisions.

An existing unrelated `weave` executable or symlink is never overwritten. A nonempty prefix without a matching receipt is refused. Existing receipts must match the supplied prefix and command directory. Failed checksum, archive or version validation leaves the previous installation selected.

The installer creates a private staging directory, obtains an installation lock, downloads or reads a version-pinned artifact, validates it, then prepares the receipt before switching pointers. A pointer rename is atomic on the supported Linux filesystem. This is not a transactional guarantee across arbitrary storage, signals, kernel crashes or service/database migrations: mismatched receipts/pointers produce a diagnostic and require inspection, rather than guessing that an installation is healthy.

Uninstall removes the owned command link, recorded pointer links and **unchanged** recorded executable bytes. Modified release files, unknown files, library data, configuration and backups remain. It does not recursively delete an arbitrary prefix. Changing files inside a managed version creates a modified installation; the tool reports that explicitly rather than overwriting it.

## Supported artifact contract

The first target is `linux-x86_64`. Other targets fail with an actionable message until they have qualified binaries and lifecycle tests.

A release contains:

- `install.sh`, embedding the release version.
- `weave-v<VERSION>-linux-x86_64.tar.gz`.
- `SHA256SUMS` covering archive, installer and release metadata.
- `release-metadata.json`, including version, target, binary digest and preparation status.

The archive contains exactly one regular file named `weave`. Directories, symlinks, hardlinks, duplicate members, extra files and traversal paths are rejected. Extraction streams the sole regular member to a new staging file instead of extracting archive paths. Archive size, executable size, listing time, extraction time and version-probe time are bounded.

The installed executable must answer `--version` with the requested version. A mismatch blocks the update. The installer uses HTTPS on a fixed `Geeboh/WEAVE` release host; it does not accept an arbitrary download URL or execute package installation hooks.

Checksums are verified before inspecting or executing the downloaded executable. A short `--version` probe runs only after that integrity check. For production, sign or attest release provenance and maintain a documented verification trust root. These controls complement code review and release qualification; they do not turn a checksum into an authenticity guarantee.

## Prepare release artifacts

Build a qualified executable on a declared compatible Linux environment, update product metadata from `0.0.0` to the intended version, and run all applicable gates. Then prepare artifacts:

```bash
cargo build --release --locked -p weave-cli
python3 scripts/package-release.py \
  --binary target/release/weave \
  --version 0.1.0 \
  --target linux-x86_64 \
  --output artifacts/v0.1.0
```

The command refuses `0.0.0`, a mismatching executable version, a non-ELF/non-x86-64 production binary, unsupported targets and existing output artifacts. It records deterministic file ownership, modes and timestamps in the archive. Use a pinned build/compiler/compression environment to assess full reproducibility; packaging does not make an arbitrary binary reproducible.

`--allow-script-fixture` is exclusively for local lifecycle tests. Its output metadata is `fixture_only: true` and must never be published as a product release. The packager prepares artifacts; it does not upload, tag, push, publish, change repository settings or imply that release qualification passed.

A final release manifest should include the checked commit, lockfile and toolchain fingerprints, SBOM/license decisions, platform matrix, qualification reports and signatures/attestations. The owner must choose an outbound license before the first distributable release; see [the license decision](../LICENSE-DECISION.md).

## Offline installation and lifecycle tests

A local artifact directory follows the identical archive/checksum contract:

```bash
sh scripts/install.sh install \
  --version 0.1.0 \
  --artifact-dir /absolute/path/to/artifacts/v0.1.0 \
  --prefix /absolute/path/to/test-app \
  --bin-dir /absolute/path/to/test-bin
```

The same explicit paths apply to status, update, rollback and uninstall. `--artifact-dir` never falls back to the network when files are missing.

Run the actual offline installer tests:

```bash
python3 -m unittest discover -s tests -p 'test_install.py' -v
```

The tests create synthetic versioned shell executables in temporary directories. They exercise installation, embedded version pinning, repeated installation, updates, rollback, status, removal, data preservation, unrelated command refusal, malformed receipts, invalid versions, checksum failure, traversal, symlinks, duplicate archive members and deterministic packaging. They do **not** demonstrate production Linux service startup, OMP compatibility, compiled Rust correctness or dashboard accessibility.

## Mandatory first product release gates

1. Clean installation starts or enables the real service with a documented supervisor/lifecycle. Manual-only startup cannot satisfy the promised default experience without an explicit product decision.
2. The service listens on `0.0.0.0:8767` by default and prints `http://<LAN-IP>:8767` plus a usable terminal QR code. No SSH tunneling or reverse proxy is required. Native TLS and proxy integration remain optional.
3. First-run setup is reachable from a second LAN machine, guarded by a short-lived one-time code; no library data is exposed before authentication. The same second machine can authenticate and browse afterwards.
4. Installation/update is global once for the selected scope. Projects are added and configured through the dashboard; no per-project installation is needed.
5. Update stops/drains the existing service, checks compatibility and free space, makes a consistent recovery checkpoint, migrates transactionally where supported, starts the candidate, and performs a bounded health probe before committing the switch.
6. A failed upgrade preserves or recovers the prior working binary and compatible data. A binary pointer rollback is insufficient after an incompatible data migration; the migration plan must require a matching data restore or explicitly block that rollback.
7. Uninstall stops/removes only the installed service and managed command/binary files. It preserves library/configuration/backups by default. Purging those is a separate scoped operation.
8. Fresh install, repeated install, upgrade from supported prior versions, offline install, failed upgrade, rollback and uninstall pass on each supported platform. Test permissions, process locks, interruption and insufficient disk space.
9. Doctor, structured redacted logs and diagnostic ZIP self-analysis work in installed mode. Errors provide actionable next steps and distinguish service, network, auth, database, backup and integration failures.
10. The release includes human-readable quickstart, expected results, prerequisites, one-line lifecycle commands and troubleshooting. The optional online runnable demonstration remains supplemental to working local/LAN operation.

## Promotion and publishing

Use a release branch or PR with recorded evidence and clean status. Confirm version consistency across Cargo metadata, installer embedding, artifact names, release notes and supported migration versions. Keep the approved Git commit immutable and tag it only when the gates pass.

Publishing a release is a distinct action from pushing the bootstrap repository. The current task authorizes the bootstrap push; it does not call for a misleading `v0.1.0` product release or publication of fixture binaries. Once release publication is explicitly requested or covered by an applicable standing release policy, publish exactly the reviewed artifacts and verify the resulting URLs and checksums.
