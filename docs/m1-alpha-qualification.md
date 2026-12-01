# M1 alpha qualification

Candidate version: `0.1.0-alpha.1`.

Candidate commit: `1ed8623c101e8d502236d407426574b231860f2a`.

## Passed checks

- `cargo test --workspace --locked --offline` passed 43 tests across 10 suites.
- `python3 -m unittest discover -s tests -v` passed 26 tests.
- `cargo test -p weave-store -p weave-service -p weave-cli --locked --offline` passed 31 tests after recovery work.
- The non-fixture alpha packager produced `fixture_only: false` and `status: prepared_not_published`.
- Local artifact install, version probe, uninstall, and user-data preservation passed.
- Native service smoke reached `192.168.1.107:8767`. `/health` returned `200`. Pre-claim `/api/library` returned `401`.
- Browser smoke claimed the owner and rendered the authenticated dashboard, explorer, curation summary, and planned states without browser errors.
- Backup round-trip, isolated restore, missing-object failure, corrupt-object failure, and diagnostic redaction drills passed.
- `python3 scripts/verify-pack.py --root .` passed with the current source manifest. The exact file count is recorded in `bootstrap/status.json`.

## Open gates

- AC-097 second-host check is waived by the owner for `0.1.0-alpha.1`. It is not pass evidence and must run before a stable release.
- No service-manager startup or update drain check is recorded.
- The alpha uses local backup only. Remote transport, encryption-key recovery, and live restore are not implemented.
- Source registration UI, OMP integration, and broader harvesting remain planned.
- The MIT License covers original WEAVE code and documentation. Harvested material keeps separate rights and attribution.
- This alpha is published with the owner-approved second-host exception. Stable promotion requires the direct second-host check.
