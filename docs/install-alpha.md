# Install the WEAVE M1 alpha

Version `0.1.0-alpha.1` is the first packaged M1 candidate. The pack version remains `1.0.0`.

## Install a published artifact

Use the pinned installer after the release assets exist:

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0-alpha.1/install.sh | sh -s -- install
```

Use the same pinned script for lifecycle actions:

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0-alpha.1/install.sh | sh -s -- update
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0-alpha.1/install.sh | sh -s -- rollback
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0-alpha.1/install.sh | sh -s -- uninstall
```

The published asset must contain `weave-v0.1.0-alpha.1-linux-x86_64.tar.gz`, `SHA256SUMS`, `release-metadata.json`, and the version-pinned `install.sh`.

## Build and install from this checkout

Build the CLI and package it locally:

```sh
cargo build --locked --release -p weave-cli
python3 scripts/package-release.py \
  --binary target/release/weave \
  --version 0.1.0-alpha.1 \
  --target linux-x86_64 \
  --output artifacts/v0.1.0-alpha.1
```

Install the local artifact into a test prefix:

```sh
sh scripts/install.sh install \
  --version 0.1.0-alpha.1 \
  --artifact-dir "$PWD/artifacts/v0.1.0-alpha.1" \
  --prefix "$HOME/.local/share/weave/app" \
  --bin-dir "$HOME/.local/bin"
```

The installer preserves the catalogue, configuration, and backups during update, rollback, and uninstall. It refuses an unrelated `weave` command, unsafe archive members, checksum mismatches, version mismatches, and malformed receipts.

## Start the native service

Run the installed CLI:

```sh
WEAVE_STORE="$HOME/.local/share/weave/data" weave serve
```

The service listens on `0.0.0.0:8767` by default. Open the printed LAN URL from another device. Enter the one-time setup code shown in the service terminal. The dashboard denies library data before the owner claim.

## Alpha limits

- The alpha supports a local SQLite catalogue, immutable revisions, approved-root inventory, authenticated explorer, curation records, local backup, restore drills, and diagnostics.
- The alpha does not provide a service manager, source registration UI, remote backup transport, encryption-key recovery, live restore, OMP integration, or stable-release second-host qualification. The owner waived the second-host check for this alpha; the waiver is not pass evidence.
- The installer lifecycle tests use synthetic artifacts. They do not prove service startup or LAN reachability.
- Do not treat a public source as licensed for reuse. WEAVE preserves unknown rights as unknown.

See [release engineering](release-engineering.md) for artifact rules and [dashboard settings](dashboard-and-settings.md) for the native LAN contract.
