# WEAVE 1.1.0 integration qualification

## MCP

- stdio newline-delimited JSON-RPC server implemented.
- Protocol `2025-11-25` initialize, tools/list, and tools/call implemented.
- Five bounded authenticated tools advertised.
- Unknown methods and tools return protocol errors.
- MCP stdout contains JSON-RPC only.

## OMP

- Public `ExtensionAPI` root used.
- `registerTool`, `registerCommand`, `setLabel`, and `pi.zod` used.
- Status, find, and assess tools plus `weave` command registered.
- Service/auth failures remain explicit.
- Pinned OMP guide commit `e69e49b8ef78e8f1d00256c78196fdff76c123b1`.

## Evidence

- Rust workspace tests: 96 passed.
- MCP JSON-RPC fixture passed initialize, tools/list, and method error checks.
- OMP Bun compilation fixture passed with host package externalized.
- Operation registry and integration documentation match advertised capabilities.
- Existing native LAN dashboard and stable core checks remain green.

MCP and OMP remain optional. Core CLI, REST, dashboard, and recovery do not depend on either integration.
