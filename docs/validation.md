# Bootstrap validation record

Prepared 1 December 2026. Scope: bootstrap source integrity, contract examples, traceability, starter utilities and release lifecycle fixtures. This is not production qualification of WEAVE's future server, dashboard or agents.

## Executed locally

| Check | Result | Evidence scope |
| --- | --- | --- |
| Python utility and installer tests | 26 passed | `python3 -m unittest discover -s tests -v` |
| Installer syntax | Passed | `sh -n scripts/install.sh` |
| Schema validation | 36 expectations passed | Positive/negative examples, defaults, profiles and standards |
| Requirement traceability | Checked by pack verifier | 97 requirements, 97 acceptance specifications, 51 tasks across M0-M8 |
| Brochure reproducibility | Passed | `python3 scripts/build-overview.py --check` |
| Brochure visual review | Three pages rendered and inspected | No clipping, overlap or broken glyphs; current milestone M0, bootstrap complete |
| Original brochure preservation | Passed | SHA-256 `a3771a4072581b607303a337593f28cd0393b6add358a362db880dec3f00e0fb`, 80,365 bytes |

The package verifier checks exact hashes, bytes, JSON syntax, schema fixtures, local Markdown links, dependencies and traceability. Its manifest is refreshed after reviewed changes. It is an integrity check, not a code-signing or security guarantee.

The installer tests use temporary local release artifacts and fake version-reporting executables. They exercise checksum failures, archive traversal/links/duplicates, version mismatches, unrelated command refusal, install/update/rollback/uninstall, modified-file preservation, receipt validation and recovery from a late pointer-switch failure. They do not prove deployment of a production server or second-host LAN access.

## Compiler qualification

The authoring environment has no Cargo or rustc, so compiler qualification ran in GitHub Actions with Rust 1.85.0. [Quality run 46532185322](https://github.com/Geeboh/WEAVE/actions/runs/46532185322) passed on source commit `211a42c259af7aaffc74517d345fe76a21c8abf5`: **12 Rust tests passed**, the complete workspace release build succeeded, and the independent Python/package/brochure job passed. The subsequent qualification-record commit changes documentation, status, brochure and its integrity manifest; the qualified Rust and installer source remains unchanged. M0 is complete and M1-T01 is the next task.

No formatting, clippy, vulnerability-scan or performance result is claimed unless separately recorded. Source inspection is not a substitute for compilation.

## Product work still planned

- Native dashboard reachable from a second LAN host, including one-time owner setup and authenticated catalogue access.
- Persistent catalogue, object storage, database migration and verified recovery.
- Real ingestion, structural/semantic analysis, FP qualification and library adoption.
- OMP/MCP/REST operation dispatch, compact retrieval and measured end-to-end token savings.
- Actual production install/service start, update, uninstall and data/schema rollback.
- Automated security remediation, synthesis, language conversion and comprehensive backup/restore.

The 97 acceptance scenarios in `bootstrap/acceptance-cases.json` are future specifications. Their presence and consistency are validated; they have not all been run against an application.

## Repeat the checks

```sh
python3 -m unittest discover -s tests -v
sh -n scripts/install.sh
python3 scripts/build-overview.py --check
python3 scripts/verify-pack.py --root .
cargo test --workspace --locked --offline
cargo build --workspace --release --locked --offline
```

For subsequent changes, retain the exact revision and run URL, update milestone evidence, regenerate the brochure when its source status changes, and refresh the manifest. Re-run the relevant checks for changed implementation. Do not use a prior green workflow as evidence for newly changed source without assessing the difference.
