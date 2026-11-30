# Continue the active milestone

```text
Continue WEAVE from the repository's current state; do not restart the design.
Read AGENTS.md, bootstrap/status.json and the latest concise progress evidence.
Inspect Git state and the exact current task/dependencies in bootstrap/roadmap.json.
Use only relevant specs/contracts and reuse existing code/tests/helpers first.

Select the next dependency-ready task in the active milestone. Check whether an
in-progress task already has working changes before creating another implementation.
Preserve unrelated edits and coordinate disjoint work when using parallel agents.
Implement, run focused meaningful checks, and continue ready work without asking
for routine confirmation. Keep capability discovery truthful and unsupported actions
explicit. Record not-run/blocked checks honestly.

Update task evidence and next_task. Advance a milestone only when all its exit gates
have evidence. On a milestone change regenerate the brochure via the documented
scripts/build-overview.py invocation; refresh and verify the pack:
  python3 scripts/update-manifest.py --root .
  python3 scripts/verify-pack.py --root .

Stay within standing authorization; a new production deployment, destructive purge
or external write without authorization remains a separate boundary. Do not make
those boundaries a reason to stop safe local implementation. Return a concise result
with actual checks, blockers, changed paths/commits and the next ready task.
```
