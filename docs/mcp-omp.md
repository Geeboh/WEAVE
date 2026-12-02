# MCP and OMP integrations

## MCP

Start the local newline-delimited JSON-RPC server:

```sh
WEAVE_STORE="$HOME/.local/share/weave/data" WEAVE_TOKEN="$TOKEN" weave mcp
```

The server implements MCP protocol `2025-11-25` lifecycle initialize, `tools/list`, and `tools/call`. Advertised tools are `weave_status`, `weave_find`, `weave_get`, `weave_assess`, and `weave_reuse_policy`.

MCP stdout contains JSON-RPC messages only. Logs and failures use stderr. Tool calls share authenticated `/api/v1/` policy and bounded response behavior. Missing or expired credentials return service-auth failures.
`weave_assess` accepts optional `revision_id`, `root`, and `max_payload_bytes` arguments. It remains read-only and bounded; full codebase assessment adapters and remediation planning are not implemented.

## OMP

`integrations/omp/weave.ts` uses the public `ExtensionAPI` root. It registers bounded WEAVE status/find/assess tools and one `weave` command. It calls the authenticated versioned API and reports unavailable services without synthetic success.

Pinned host guide commit is `e69e49b8ef78e8f1d00256c78196fdff76c123b1`. The extension is optional and not bundled as a second runtime.
