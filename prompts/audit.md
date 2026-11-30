# Audit an implemented milestone

```text
Audit the current WEAVE implementation against its declared milestone and public
capabilities. Read AGENTS.md, status, the relevant requirements/cases and actual
code. Distinguish implemented, partially implemented, planned and unsupported work.

Review token economy, canonical-store integrity, source trust, authorization,
functional core/effect boundaries, typed contracts, settings resolution, diagnostics,
backup/restore and interface consistency. Inspect real edge cases; do not inflate a
report with hypothetical issues unrelated to the implemented scope.

Verify the actual native LAN behavior from another host when the runtime exists.
Loopback-only tests do not pass that gate. Exercise first-owner claim and pre-claim
API denial. Test lifecycle fixtures, source/target path boundaries, stale plans,
archive limits, template conflicts and rollback where implemented.

Prioritize findings by concrete impact with file references and reproduction. Fix
routine authorized defects and recheck relevant gates; preserve unrelated changes.
Never mark pending acceptance specifications as executed passes. Explain limitations
and exact blocked checks. Produce a concise evidence-linked remediation plan for
remaining work and update status only when justified.
```
