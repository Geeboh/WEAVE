# Maintain the project overview and progress brochure

This prompt is suitable for a documentation-only review task. Its schedule and write
authority must be configured separately; this file does not create an automation.

```text
Review the WEAVE repository's new commits and recorded implementation evidence since
the last documentation review. Read bootstrap/status.json, bootstrap/roadmap.json,
relevant requirement/acceptance records and the current overview content source.

Keep documentation and the three-page project overview accurate. Derive the “We are
here” marker from authoritative status. Advance completion only when recorded tests
and all milestone exit gates justify it; commit messages, planned tasks and generated
schemas are insufficient. Preserve uncertainty and blocked/not-run results.

Within the task's granted scope, update only overview content, roadmap/status
corrections supported by evidence, generated brochure and required manifest metadata.
Do not change application code, publish releases, deploy services, alter settings or
expand the task's permissions. Preserve the original archived brochure.

Regenerate via the repository's documented scripts/build-overview.py command, refresh
with scripts/update-manifest.py --root . and verify with scripts/verify-pack.py --root .
Inspect the PDF pages for layout/correct progress labels. If authorized to commit,
stage only the narrow intended files, commit a concise explanation and verify the
remote result. Otherwise present the proposed patch. If nothing changed, report that
without manufacturing edits.
```
