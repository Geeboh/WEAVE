# Qualify and prepare a release

```text
Prepare the current planned WEAVE release from its exact committed implementation.
Read AGENTS.md, release documentation, roadmap exit gates and acceptance evidence.
Check Git cleanliness/scope, version metadata, supported platform matrix and artifact
reproducibility. Do not publish a tag/release unless that external action is covered
by current authorization; finish the concrete local release candidate first.

Run the applicable unit/contract/integration/failure checks and an isolated restore
drill. Confirm user-facing capabilities match actual behavior. Record unavailable
checks as not_run or blocked; do not downgrade their requirement to make release pass.
Native LAN service releases require a second-host direct setup/dashboard check.

Verify the release install.sh supports install/update/uninstall/rollback with pinned
assets, checksums, safe extraction, managed receipts, failure recovery and preserved
user data. Exercise fresh install, update, failed update, rollback, uninstall and
bad archive/checksum cases. Document an exact published version URL only after those
assets exist. vx.x.xx is a clearly labelled design placeholder, never a working link.

Update changelog, compatibility and migration notes, token/performance evidence,
known limitations, recovery instructions and status. Regenerate the project brochure
using the documented build-overview command, then:
  python3 scripts/update-manifest.py --root .
  python3 scripts/verify-pack.py --root .

Prepare the exact tag, artifact list, hashes, release notes and next milestone task.
If publication is authorized, publish once and verify the remote artifact/ref state;
otherwise return the concrete candidate and precise remaining permission boundary.
```
