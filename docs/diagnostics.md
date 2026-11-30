# Diagnostics that explain failures

Diagnostic logging and ZIP self-analysis are core WEAVE requirements, inherited from the user's wider projects. A useful failure report should explain which operation failed, at which stage, on which immutable inputs, what was attempted, and what can be done next.

## Events

Use the [diagnostic event contract](../contracts/diagnostic-event.schema.json). Persist bounded JSONL with UTC timestamps, run/job/correlation IDs, service and stage, event code, severity, duration, safe counts, relevant version fingerprints and retryability. Human-readable messages are a presentation layer; automation should classify stable codes.

Record initialisation and effective redacted configuration; discovery/parse/index/extract/qualify/promote stages; queue/worker timings; progress and throughput; cancelled/stalled jobs; timeouts, retries and backoff; subprocess exit codes; shutdown and checkpoint completion. A database operation should expose transaction/checkpoint identity without logging source content or query parameters containing secrets.

Capture enough environment metadata to reproduce an analyser or verification run: OS/architecture, tool and parser revisions, relevant dependency digests, resource limits, test corpus version and input hashes. Never record an entire environment or arbitrary command string by default. Redact before persistence, not only when exporting.

## Failure classification

| Code family | Meaning | User-facing response |
| --- | --- | --- |
| `SOURCE_*` | Unavailable root, revoked credentials, scope denied | Show source and permission action; do not widen scope |
| `PARSE_*` | Unsupported language, parse failure, analyser timeout | Keep coverage explicit and retry within bounds |
| `POLICY_*` | Qualification, licensing, authority or budget gate | Show the rule and missing evidence |
| `INTEGRATION_*` | Stale plan, conflicting edit, failed verification | Preserve current work; regenerate or inspect diff |
| `STORAGE_*` | Missing object, corruption, capacity | Stop affected writes and offer verified recovery |
| `LAN_*` | Bind failure, incorrect advertised interface, firewall/routing | Show actual listen address and test from another host |
| `BACKUP_*` | No destination/key, incomplete snapshot, failed drill | Report recovery readiness accurately |

An error object references detailed evidence separately. Agent output contains the next actionable step, not megabytes of logs. Retention, log levels, per-job size limits and redaction policies are configurable under inherited settings.

## Diagnostic bundle

A product bundle will include a versioned manifest, selected JSONL runs, redacted configuration, coverage reports, component versions and optional approved test/benchmark evidence. Each member has a digest, media type, source and sensitivity classification. Stream members; enforce size, count, path and expansion limits. Do not extract or execute anything simply to inspect it.

The product analyser must correlate run IDs and stage timestamps, detect missing terminal events, stalled work, repeated failures and causal sequences, and compare versions under comparable conditions. Clock skew and incomplete logs reduce confidence; they must not become invented timings. Produce a short human report plus structured findings, next actions and supporting evidence handles.

## Working bootstrap utility

The package includes a bounded aggregate inspector:

```sh
python3 scripts/inspect-diagnostics.py /path/to/diagnostics.zip
python3 scripts/inspect-diagnostics.py /path/to/new.zip --compare /path/to/old.zip
```

It streams JSONL inside ZIP files without extraction, counts errors/warnings/stages by run, records timestamp ranges and compares aggregate counts. It rejects path traversal, symlinks, colliding names, oversized members and suspicious compression ratios, and omits raw messages from output. It does **not** implement the future full causal correlation engine. Its executed tests are under `tests/test_bootstrap.py`.

## Doctor and fix

The production `doctor` will be read-only by default. It must check configuration, storage, recoverability, analyzer capability, credentials, network binding and OMP compatibility. `fix` prepares a bounded plan with explicit changes and recovery, applying only authorised remedies. A missing dependency should never trigger a silent global install.

For LAN diagnosis, test the local listener and expose a short verification command/page for a second device. A local `curl localhost` success does not satisfy the mandatory native LAN gate.
