# Maintaining the WEAVE project overview

The repository includes the original promotional PDF and a current three-page overview with an evidence-based **WE ARE HERE** milestone marker.

## Files and ownership

| File | Purpose |
|---|---|
| [WEAVE_Project_Overview.pdf](WEAVE_Project_Overview.pdf) | Current shareable promotional overview |
| [overview-content.json](overview-content.json) | Human-editable feature copy and short timeline labels |
| [overview-build.json](overview-build.json) | Input hashes, generator/font version hashes, PDF digest and current milestone |
| [archive/WEAVE_Project_Overview-original.pdf](archive/WEAVE_Project_Overview-original.pdf) | Original PDF preserved byte-for-byte |
| [archive/original-overview.json](archive/original-overview.json) | Original digest, size and source provenance |
| [../bootstrap/status.json](../bootstrap/status.json) | Authoritative recorded milestone status and evidence references |
| [../bootstrap/roadmap.json](../bootstrap/roadmap.json) | Milestone order, titles, target releases, tasks and acceptance gates |
| [../scripts/build-overview.py](../scripts/build-overview.py) | Deterministic offline generator and drift check |

The build uses fonts bundled with the pinned ReportLab release, so it does not depend on remote fonts or substitute missing system fonts. It uses deterministic PDF metadata and never inserts the current wall-clock time. The `updated_on` date changes only when substantive overview content/status is updated; a no-change check must not generate a daily commit.

## Dot's upkeep scope

Daily upkeep was configured for approximately 08:00 Australia/Hobart, starting 2 December 2026, with notification only when something changes. The task shown in ChatGPT is authoritative for its current enabled state and schedule; repository text is not a scheduler and does not contain credentials or an automation identifier.

Dot should read recent committed changes and the authoritative status/roadmap, then update the brochure only when the feature plan or recorded progress changed. It may edit the brochure's copy, generator/build metadata, current PDF, and associated integrity manifest within the existing authorization. It must not change feature implementation, promote milestone status, approve its own evidence, or edit the immutable original to make the brochure appear current.

A task or merged PR mentioning a milestone is not proof that all its gates passed. Only the committed status backed by the project's release evidence moves the marker. If evidence is contradictory, report the inconsistency and retain the last supported state. Keep planned/experimental/qualified distinctions visible. Do not invent dates, token savings, security guarantees or completed features.

Preserve these prominent requirements: minimum total agent tokens; broad reusable asset coverage; LAN access including first-run onboarding; simple lifecycle commands; functional cores with controlled effects; explicit attribution; and backup/restore from the first persistent release. All broader capabilities remain in the plan even when an early release does not implement them.

## Rebuild and check

From the repository root, with an isolated environment if desired:

```bash
python3 -m pip install -r requirements-docs.txt
python3 scripts/build-overview.py
python3 scripts/build-overview.py --check
```

The build reads the full status and roadmap; do not hard-code the active milestone in the source copy. Changing `current_milestone` changes the marker. Changing target releases or statuses changes the timeline. A roadmap shape other than the supported nine milestones fails explicitly so the layout can be deliberately redesigned.

To create a temporary review without overwriting the committed PDF or build metadata:

```bash
python3 scripts/build-overview.py --output tmp/pdfs/review.pdf
```

`--check` regenerates in memory and compares the PDF bytes and build metadata; it writes nothing and fails if either is stale. This is an integrity/drift check, not visual approval.

## Render and inspect every update

Use Poppler or an equivalent available renderer:

```bash
mkdir -p tmp/pdfs
pdftoppm -scale-to 1400 -png docs/WEAVE_Project_Overview.pdf tmp/pdfs/overview
```

Open **all three pages**, checking legible text, glyphs, line wrapping, card boundaries, headers/footers, no clipping/overlap, and the correct timeline marker. Confirm text extraction includes the intended current milestone. The generator refuses known vertical overflows, but programmatic checks do not replace visual review. If content no longer fits, edit for clarity while preserving coverage; never hide the status qualification in tiny text or silently add pages beyond the user-approved three.

After visual approval, refresh the pack integrity manifest using the repository's [update-manifest.py](../scripts/update-manifest.py), then run [verify-pack.py](../scripts/verify-pack.py) and the relevant documentation gate. Follow their current `--help` interface. Exclude intermediate PNGs and temporary review PDFs from commits.

## Publishing

Before committing, inspect the diff, verify that only authorized maintenance files changed, and re-read the branch head. Preserve unrelated changes. A normal fast-forward push is permitted for this upkeep scope; use the repository's documented branch/PR policy if protected. Never force push or alter the original archived PDF.

If status, source documents, dependencies or permissions prevent a valid update, report the precise blocker and the prepared work. Do not claim the PDF was updated/pushed when it was only generated locally. Keep maintenance commits small and explain which recorded plan or milestone change caused the update.

## Original preservation

The original archive is immutable. Its recorded SHA-256 is `a3771a4072581b607303a337593f28cd0393b6add358a362db880dec3f00e0fb`, with a size of 80,365 bytes. The current overview is a separate derived document. Repair a lost archive only from those verified original bytes; do not replace it with a new render.
