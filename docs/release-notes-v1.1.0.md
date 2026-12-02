# WEAVE v1.1.0

## MCP

Adds the local stdio MCP server with negotiated protocol `2025-11-25`, bounded tools/list, and authenticated tools/call for status, find, get, assess, and reuse policy.

## OMP

Adds an optional public-API OMP extension registering bounded WEAVE tools and the `weave` command. It calls the versioned authenticated API and reports unavailable services honestly.

## Compatibility

MCP and OMP are optional. Native LAN dashboard, CLI, REST, recovery, and core catalogue use remain independent.
