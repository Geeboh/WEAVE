# Install WEAVE M3 alpha

Version `0.2.0-alpha.1` is the packaged M3 candidate. Pack version remains `1.0.0`.

## Install published artifact

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0-alpha.1/install.sh | sh -s -- install
```

Use the pinned script for lifecycle actions:

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0-alpha.1/install.sh | sh -s -- update
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0-alpha.1/install.sh | sh -s -- rollback
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0-alpha.1/install.sh | sh -s -- uninstall
```

The release contains `weave-v0.2.0-alpha.1-linux-x86_64.tar.gz`, `SHA256SUMS`, `release-metadata.json`, and the pinned `install.sh`.

## Build and install from this checkout

```sh
cargo build --locked --release -p weave-cli
python3 scripts/package-release.py \
  --binary target/release/weave \
  --version 0.2.0-alpha.1 \
  --target linux-x86_64 \
  --output artifacts/v0.2.0-alpha.1
```

Install a local artifact into a test prefix:

```sh
sh scripts/install.sh install \
  --version 0.2.0-alpha.1 \
  --artifact-dir "$PWD/artifacts/v0.2.0-alpha.1" \
  --prefix "$HOME/.local/share/weave/app" \
  --bin-dir "$HOME/.local/bin"
```

## Start the native LAN service

```sh
WEAVE_STORE="$HOME/.local/share/weave/data" weave serve
```

The service listens on `0.0.0.0:8767`. Open the printed LAN URL and enter the one-time setup code. Private data remains denied before owner claim.

## M3 limits

- Template rendering requires context-neutral values. Context-specific escaping is not included.
- Reconciliation and apply currently produce bounded plans and receipts. They do not mutate source files without a future authorized executor.
- Verification admission returns incomplete until a bounded execution adapter supplies a result.
- MCP and OMP integrations remain unavailable.
- The owner waived the second-host LAN check for this alpha. The waiver is not pass evidence and stable promotion requires the direct check.

See `docs/m3-alpha1-qualification.md` for the qualification record.
