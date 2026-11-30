# Start building WEAVE

This is a complete implementation handoff, not a completed WEAVE installation. The pack version is 1.0.0; the product starts at 0.0.0. Use the files in this repository instead of asking an agent to reconstruct the design from a conversation.

## 1. Prepare a checkout

On the Linux development host:

```sh
git clone https://github.com/Geeboh/WEAVE.git
cd WEAVE
git status --short --branch
```

If you already have a checkout, use it; inspect local changes before pulling. Do not overwrite or reset someone else's work. A worktree is useful when an existing checkout is busy:

```sh
git worktree add ../WEAVE-m1 -b feat/m1-foundation main
```

Use a new, descriptive branch name if that branch already exists. Keep each milestone's changes reviewable. Runtime libraries and user data belong outside the source checkout.

## 2. Validate the handoff

Prerequisites: Python 3.11 or newer and Git. Rust is needed for the Rust foundation; see `rust-version` in `Cargo.toml`. Production dashboard tooling is introduced in M1 with a pinned lockfile rather than preinstalling a speculative dependency tree here.

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r requirements-bootstrap.txt
python scripts/doctor.py
python scripts/verify-pack.py --root .
python -m unittest discover -s tests -v
cargo test --workspace --locked --offline
```

The verifier checks file integrity, JSON Schema contracts, accepted/rejected fixtures, Markdown file links, dependency cycles and requirement-to-acceptance traceability. A PASS does **not** mean the WEAVE application has passed its future product acceptance scenarios.

If Rust is missing, the Python checks can still run. Install a supported Rust toolchain from its official distribution on the development host, then run the Rust checks. A missing toolchain is pending validation, not a pass. No script here silently downloads toolchains or changes system services.

## 3. Start OMP or Codex in the repository

Open the repository with your chosen coding agent. For OMP, start `omp` from this directory using your existing installation. Paste this instruction:

> Follow AGENTS.md and prompts/bootstrap.md. Verify the pack and inspect bootstrap/status.json. Complete the next dependency-ready task toward M1, preserving existing work. Read only the specification and acceptance cases needed for that task. Use an isolated branch/worktree where appropriate, implement and run meaningful checks, then update the status and handoff. Continue through already-authorized routine tasks; pause only for a concrete external-access, destructive, release or product-decision boundary. Do not claim planned product features or acceptance specifications are implemented or tested.

The files are the durable instructions. Avoid pasting every document into the agent context. A task can retrieve its own requirement IDs, schemas and acceptance cases.

## 4. What to build first

First finish any outstanding M0 qualification recorded in [bootstrap/status.json](bootstrap/status.json), including real Rust test/build evidence from the host or CI. Then start the first unfinished M1 task in [bootstrap/roadmap.json](bootstrap/roadmap.json). The first vertical slice must inventory a permitted local folder, retain source attribution and content identity, expose a searchable catalogue through the service/UI, and prove that saved state can be recovered.

Raw discovery is different from curated adoption. An unsupported language may be inventoried, but it cannot be presented as a verified pure function. A source file may be read for scanning; it must never be executed merely because it was discovered.

M2 then demonstrates the central benefit: an agent obtains a suitable existing asset and performs an evidenced reuse with a compact response. Do not delay this until the advanced analysis engine is finished.

## 5. Continue after a task or context reset

Use [prompts/continue.md](prompts/continue.md) for ordinary progress and [prompts/resume.md](prompts/resume.md) after a fresh session. The next agent should need status, current Git state, the next task and relevant evidence—not another full design session.

After a milestone passes its exit gates, use the release and next-milestone prompts listed in [prompts/](prompts/). Product release approval is separate from creating this starter. The current request authorised publishing the bootstrap to GitHub; it did not authorise arbitrary future installations, deployments or deletion of harvested sources.

## 6. Keep records useful

Update task status only against real evidence. Keep brief progress notes in `reports/` locally, and commit durable decisions and milestone evidence where the release workflow requires them. Never store credentials, private source extracts or unredacted logs in this public repository.

After an intentional pack change:

```sh
python scripts/update-manifest.py --root .
python scripts/verify-pack.py --root .
git diff --stat
git diff --check
```

Regenerating the manifest records the files you reviewed; it is not proof of authenticity. Distribution integrity comes from the trusted repository commit/release and, when implemented, signed release provenance.

## 7. Product operation once implemented

The product target is one global installation and a native dashboard at `http://<server-LAN-IP>:8767`. It listens on `0.0.0.0:8767` by default, including first-run onboarding; the terminal prints usable LAN URLs and a QR code. First-run setup requires a one-time owner code, and library access requires authentication. Direct access from a second device must pass before M1 is qualified. SSH tunnels, port forwarding, a reverse proxy and a localhost browser are not prerequisites. Normal configuration, updates, doctor/fix, backup and restore should be available in the UI. No install/update/uninstall one-liner is advertised as working until its clean-machine acceptance tests pass.

The complete product requirements are in [docs/vision.md](docs/vision.md), [docs/dashboard-and-settings.md](docs/dashboard-and-settings.md), and [docs/roadmap.md](docs/roadmap.md).
