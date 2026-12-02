# Install WEAVE M4 alpha.1

Version `0.3.0-alpha.1` is the packaged M4 candidate. Pack version remains `1.0.0`.

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.3.0-alpha.1/install.sh | sh -s -- install
```

Lifecycle actions use the same pinned script:

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.3.0-alpha.1/install.sh | sh -s -- update
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.3.0-alpha.1/install.sh | sh -s -- rollback
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v0.3.0-alpha.1/install.sh | sh -s -- uninstall
```

The native service listens on `0.0.0.0:8767`. Claim the owner through the dashboard before authenticated operations.

M4 archive and web models are bounded and extraction-free. They do not fetch, execute, or write harvested source. Network adapters and archive extraction remain future authorized boundaries.

The owner waived the second-LAN-host test for this alpha. The waiver is not pass evidence.
