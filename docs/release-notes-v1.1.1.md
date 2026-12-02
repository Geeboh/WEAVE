# WEAVE v1.1.1

## Fixes

- Removes obsolete alpha qualification text from the version-pinned installer.
- Preserves `root`, `revision_id`, and `max_payload_bytes` in MCP `weave_assess` requests.
- Documents that assessment remains bounded and read-only. Full codebase adapters and remediation planning are not implemented.

## Compatibility

MCP and OMP remain optional. Native LAN dashboard, CLI, REST, recovery, and core catalogue use remain independent.
