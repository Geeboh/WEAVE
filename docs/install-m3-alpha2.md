# Install WEAVE M3 alpha.2

Version `0.2.0-alpha.2` includes the verified token-savings correction. Pack version remains `1.0.0`.

## Install published artifact

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0-alpha.2/install.sh | sh -s -- install
```

Use the pinned script for update, rollback, and uninstall:

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0-alpha.2/install.sh | sh -s -- update
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0-alpha.2/install.sh | sh -s -- rollback
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.2.0-alpha.2/install.sh | sh -s -- uninstall
```

The release contains `weave-v0.2.0-alpha.2-linux-x86_64.tar.gz`, `SHA256SUMS`, `release-metadata.json`, and the pinned installer.

## Build and install from this checkout

```sh
cargo build --locked --release -p weave-cli
python3 scripts/package-release.py \
  --binary target/release/weave \
  --version 0.2.0-alpha.2 \
  --target linux-x86_64 \
  --output artifacts/v0.2.0-alpha.2
```

## Token savings contract

WEAVE reports measured savings only when reuse and generation both complete the same verified task. It retains both path totals. When reuse fails and generation takes over, `attempt_total_tokens` counts both attempts and measured savings is absent.

## Native LAN service

```sh
WEAVE_STORE="$HOME/.local/share/weave/data" weave serve
```

The service listens on `0.0.0.0:8767`. Claim the owner from the dashboard before using authenticated operations.

## Alpha limits

- The owner waived the second-LAN-host check for this alpha. The waiver is not pass evidence.
- Context-specific escaping, filesystem execution adapters, verification execution results, MCP, OMP, service-manager lifecycle, and stable qualification remain open.
