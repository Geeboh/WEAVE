# Contributing to WEAVE

Start with the smallest dependency-ready task in [the roadmap](docs/roadmap.md). A change should improve verified reuse, consistency, recovery, safety or the total cost of agent work. More stored snippets and more AI calls are not success measures on their own.

## Working agreement

- Use descriptive topic branches and small, coherent commits. Inspect existing local changes before making your own. Prefer a worktree when work overlaps.
- Identify requirement IDs and acceptance cases in the PR. Describe the concrete problem, resulting behaviour, evidence and any remaining limits.
- Keep pure decisions separate from effects. Prefer an existing adapter or implementation before adding another framework.
- Add meaningful tests for new behaviour and realistic failure cases. Do not create tests that merely restate code or mark unimplemented acceptance specifications as passing.
- Include observed failures, residual risk and unavailable checks. Do not silently downgrade a gate because the environment lacks a tool.
- Respect retained history and source attribution. Do not copy third-party material into the repository without recording its license and approved purpose.

## Before submitting

Run the checks in [START_HERE.md](START_HERE.md), plus relevant milestone tests. Update the affected contracts, status and documentation together. If milestone status or brochure inputs change, regenerate and inspect the PDF using [its maintenance procedure](docs/brochure-maintenance.md). Refresh the manifest last.

Commit generated release artifacts only when the release workflow calls for them. Keep build output, environments, private source material, backups and diagnostic archives out of Git. The exception is the explicitly requested public project brochure and its original archived edition.

The bootstrap integrity manifest has no signatures. It detects accidental changes against a recorded snapshot; the Git commit and reviewed release provenance are the trust anchors.

## Decisions and completion

Record material architecture changes in `docs/decisions/`. A feature is complete only when its exit gates pass with reproducible evidence. Update `bootstrap/status.json` and name the next task. Leave an actionable handoff when blocked rather than changing unrelated work or repeatedly retrying an external failure.

Do not alter branch protection, repository visibility, collaborators or release publication policy without the owner's request.
