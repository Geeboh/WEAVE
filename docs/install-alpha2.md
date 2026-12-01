# Install the WEAVE M2 alpha

Version `0.1.0-alpha.2` is the packaged M2 candidate. The pack version remains `1.0.0`.

## Install the published artifact

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0-alpha.2/install.sh | sh -s -- install
```

Use the pinned script for lifecycle actions:

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0-alpha.2/install.sh | sh -s -- update
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0-alpha.2/install.sh | sh -s -- rollback
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.1.0-alpha.2/install.sh | sh -s -- uninstall
```

The release contains `weave-v0.1.0-alpha.2-linux-x86_64.tar.gz`, `SHA256SUMS`, `release-metadata.json`, and the version-pinned `install.sh`.

## Build and install from this checkout

```sh
cargo build --locked --release -p weave-cli
python3 scripts/package-release.py \
  --binary target/release/weave \
  --version 0.1.0-alpha.2 \
  --target linux-x86_64 \
  --output artifacts/v0.1.0-alpha.2
```

Install a local artifact into a test prefix:

```sh
sh scripts/install.sh install \
  --version 0.1.0-alpha.2 \
  --artifact-dir "$PWD/artifacts/v0.1.0-alpha.2" \
  --prefix "$HOME/.local/share/weave/app" \
  --bin-dir "$HOME/.local/bin"
```

The installer preserves the catalogue, configuration, and backups during update, rollback, and uninstall.

## Start the native LAN service

```sh
WEAVE_STORE="$HOME/.local/share/weave/data" weave serve
```

The service listens on `0.0.0.0:8767`. Open the printed LAN URL. Enter the one-time setup code shown in the service terminal. Private library data stays denied before owner claim.

Versioned operations use a bearer token after claim:

```sh
WEAVE_TOKEN="$TOKEN" weave status --json
WEAVE_TOKEN="$TOKEN" weave find "capability text" --json
WEAVE_TOKEN="$TOKEN" weave get "$REVISION_ID" --json
WEAVE_TOKEN="$TOKEN" weave assess --json
WEAVE_TOKEN="$TOKEN" weave reuse-first --json
```

The REST equivalents use `/api/v1/`. The response reports incomplete indexing, missing evidence, budget limits, and unavailable MCP or OMP integrations explicitly.

## Alpha limits

- Syntax extraction uses a bounded lexical fallback. It is not Tree-sitter structural parsing.
- Find returns `index_incomplete` until candidate cards are populated by a future indexing operation.
- Get returns metadata and references only. It never returns source bytes.
- MCP and OMP host integrations are unavailable in this workspace.
- The owner waived the second-host LAN check for this alpha. The waiver is not pass evidence and stable promotion requires the direct check.
- The installer lifecycle tests use synthetic artifacts. They do not prove service-manager startup or second-host reachability.

See `docs/m2-alpha2-qualification.md` for the qualification record.
