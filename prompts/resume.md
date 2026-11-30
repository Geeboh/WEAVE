# Resume after interruption or context loss

```text
Resume WEAVE using committed state and surviving work; do not assume previous
processes, temporary credentials, running jobs or test results still exist.

Read AGENTS.md, START_HERE.md, bootstrap/status.json, the active roadmap task and
its evidence. Inspect Git status/branches/worktrees. Identify incomplete edits,
operation journals and any temporary artifacts before recreating work.

Reconcile what is actually implemented with the ledger. Preserve useful changes;
do not discard or overwrite user work. Re-run only checks invalidated by changes or
missing evidence. An interrupted check is not a pass. Resolve a stale task claim
with the evidence and record the correction.

Continue the next safe, dependency-ready step. Use existing source, contracts and
small evidence summaries to conserve tokens. If an essential toolchain is missing,
record the precise prerequisite and finish other ready work instead of inventing a
success. Keep the native LAN, FP, source trust, rollback and token-budget contracts.

When status changes, regenerate the overview using the documented build-overview
command, refresh the manifest and run scripts/verify-pack.py --root .
Report where the work resumed, what changed, what was verified and the next task.
```
