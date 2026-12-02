# WEAVE OMP extension

`weave.ts` is a public-API OMP extension. It uses `registerTool`, `registerCommand`, `setLabel`, and `pi.zod` only.

Pinned host reference: OMP extension guide commit `e69e49b8ef78e8f1d00256c78196fdff76c123b1`.

## Load fixture

Copy `weave.ts` into an OMP extension path and load it with a host in the documented supported range. The extension registers `weave_status`, `weave_find`, and `weave_assess` tools plus one `weave` command. It calls only `/api/v1/` and reports HTTP failures in tool details.

Set `WEAVE_URL` for a non-default service and `WEAVE_TOKEN` after owner claim. Missing credentials remain service-auth failures; the extension does not read SQLite or object files.

The extension is optional. Core WEAVE CLI, MCP stdio, native LAN dashboard, and recovery do not depend on OMP.
