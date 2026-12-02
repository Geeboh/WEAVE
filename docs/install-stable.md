# Install WEAVE 1.0.0

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v1.0.0/install.sh | sh -s -- install
```

Use the pinned script for update, rollback, and uninstall:

```sh
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v1.0.0/install.sh | sh -s -- update
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v1.0.0/install.sh | sh -s -- rollback
curl -fsSL https://github.com/Geeboh/WEAVE/releases/download/v1.0.0/install.sh | sh -s -- uninstall
```

Start the native service:

```sh
WEAVE_STORE="$HOME/.local/share/weave/data" weave serve
```

The service listens on `0.0.0.0:8767`. Claim the owner through the dashboard before authenticated operations. Core use does not require MCP, OMP, or companion services.

See `docs/stable-qualification.md` for scope, evidence, and exclusions.
