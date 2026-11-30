# Vault: export, archive, backup and restore

## 1. Distinct promises

| Operation | Purpose | Recovery expectation |
|---|---|---|
| Export | Share selected assets for reuse | Reconstruct the selected asset closure |
| Archive | Preserve history, evidence and decisions | Inspect and import long-term records |
| Backup | Capture a consistent installation state | Restore a supported recovery point |
| Asset rollback | Select an earlier revision as a new event | History remains; current trust checks still apply |
| Integration rollback | Undo a WEAVE-managed project change | Revert only when preconditions hold or produce a conflict plan |

History on the same disk is not a backup. An exported snippet is not a full installation snapshot. Implement a basic consistent backup and isolated restore test in the first milestone that stores valuable persistent data; advanced destinations and incremental retention can follow.

## 2. Portable `.weavepack` format

Specify a versioned logical format using a standard archive container and documented JSON records. The v1 pack includes a manifest; content-addressed objects; asset/revision records; contracts; templates and presets; standards; dependencies; provenance/lineage; optional selected history, comments/ratings, verification and an offline HTML/text catalogue.

The manifest declares format version, pack ID, creation time, selected root revisions, required object digests/sizes, dependency closure policy, omitted/redacted data, compatibility requirements, optional base pack for a delta, and optional signature/encryption envelope metadata. Enumerate exact bytes and paths; an object checksum is not a claim that source code is safe or rights-cleared.

Export profiles cover one asset, template, standard pack, feature capsule, all adopted project assets, a collection, full library, and a delta since a named snapshot. Include attributable notices and applicable licenses. Show confidential fields and external dependencies in the export preview. Default export omits credentials and machine-specific tokens.

Imports inspect the manifest and inventory before writing. Enforce archive safety and size limits, verify digests and optional signatures, resolve delta bases explicitly, and stage into an isolated namespace. Duplicate bytes can deduplicate, but conflicting identities/metadata require a documented merge policy. A foreign trust assertion never bypasses local promotion policy. An unsupported newer format is rejected helpfully rather than partly imported.

## 3. Consistent snapshot protocol

SQLite has a supported online backup API; copying only the live main database file is not an adequate application-level snapshot strategy [R06, R07 in references]. WEAVE must also make the database and object store agree.

Initial implementation:

1. Acquire a snapshot/GC lease and briefly quiesce authoritative writes; drain or checkpoint the writer queue.
2. Finish previously committed object writes and ensure catalogue references point only to durable immutable objects.
3. Use SQLite's backup API to create a staging catalogue. Capture its schema/app version and committed event high-water mark from that copy.
4. Enumerate required objects and versioned configuration from the staging catalogue, including retained history and operation recovery records.
5. Copy/link the immutable closure into the staging snapshot while retaining the GC lease. Verify hashes and counts.
6. Create the manifest, record excluded ephemeral data and secret recovery requirements, and commit the completed snapshot atomically.
7. Resume writes when the selected consistency method permits; hand the completed staging snapshot to the backup engine.
8. Verify the stored copy and persist a receipt with destination/snapshot ID. Release leases after the closure is safely retained.

An optimized online version may remove the write pause after it demonstrates the same invariants: enumerate closure from the completed database snapshot, derive the high-water mark from that snapshot, and prevent concurrent garbage collection from removing referenced objects. Never combine a live database copy with a manifest generated from an unrelated later catalogue state.

Indexes/embeddings may be omitted only if fully reconstructible from retained bytes, contracts, tools and configuration. Mark them rebuildable and explain the added restore cost. Provenance, decisions, adoption pins, human comments and effective policy history are not disposable caches.

## 4. What a full backup contains

Preserve asset content and retained revisions; catalogue/relations; standards/templates/schemas; verification and remediation history; users, ACLs, stars/ratings/comments; source definitions; settings layers and effective versions; adoption/operation journals; and audit evidence. Preserve approved external source snapshots only within retention/rights policies.

Secrets are separately protected. Back up encrypted recoverable secret material only under an explicit key policy, or retain secret references plus a recovery checklist. A readable backup manifest must not expose credentials. Restoring old sessions/tokens should not silently revive access revoked since the snapshot.

Backup health reports recoverable snapshots/time range, last success, last integrity verification, last test restore, bytes, destination health, retained encryption-key requirements, and estimated recovery resources. Distinguish configured from reachable, completed from verified, and verified integrity from tested restoration.

## 5. Engine, destinations and policy

Use an established backup engine through an adapter, initially restic, rather than writing custom cryptography. WEAVE owns application consistency, selection, manifests and recovery checks; the engine owns supported transport, encryption, content storage and retention primitives. Restic distinguishes repository structure checks from reading backed-up data for integrity [R09]. Neither replaces a WEAVE application restore drill.

Support local disk, another LAN host, removable/offline storage and permitted cloud/object destinations. A copy on the same physical volume as the primary remains useful for mistakes but does not protect against that volume's loss. Encourage an independently protected/offline or offsite copy; document which actual failure domains configured destinations cover.

Proposed defaults are daily incremental snapshots, a weekly complete recovery verification/checkpoint, 90-day retention, and longer archives when chosen. “Full” means a complete logical recovery point, even when a deduplicating engine stores only changed chunks. Retention depends on change volume, storage and desired recovery point/objective. Pruning is a separate bounded job that never removes the last verified recovery point without an explicit retained replacement policy.

Keys and recovery instructions must be obtainable independently of the failed installation. Protect at least one backup copy against deletion by the ordinary WEAVE service credential. Backups are useful only if their credentials and keys survive the failure being planned for.

## 6. Restore procedure

1. Select a supported snapshot; verify manifest, authenticity where applicable, checksums, dependencies and required decryption material.
2. Restore to an isolated directory/instance with outbound jobs, external integrations and automatic deployment disabled.
3. Run catalogue integrity/foreign-key checks, object closure verification, schema compatibility and any required staged migration.
4. Recover policies, users, source mappings and secret references. Mark unavailable paths/credentials clearly.
5. Reconcile current revocations/security findings from the independently retained security state or rescan. An old snapshot must not re-enable a revoked token, quarantined asset or vulnerable recommendation by itself. If the current revocation state is unavailable, invalidate recovered credentials and keep privileged jobs/promotion suspended until an administrator re-establishes access and security status; an offline rescan cannot reconstruct lost revocation history.
6. Run representative lookup, template, standard, history, permissions and adoption-metadata checks. Record actual observed evidence.
7. For full replacement, create a checkpoint of current state, stop writers, and switch the installation pointer only after validation. Keep the previous instance until the new one is accepted.
8. Resume jobs and integrations only under the restored-and-reconciled policy, with resumability/idempotency checks.

Selective restore brings the requested object/metadata closure into the current instance as an audited import. Merge restore preserves newer unrelated user work. For integration rollback, check that current files still match the recorded postimage; if edited, stage a three-way reversal/conflict plan. Do not destroy later edits.

## 7. Honest point-in-time recovery

The first release restores named complete snapshots. Arbitrary timestamps between snapshots require a retained replay journal, object retention for every referenced event, ordering, tested migrations and replay semantics. Do not advertise arbitrary point-in-time restore until that implementation and recovery test exist. Show exactly which recovery points are available and the expected loss window.

A snapshot is not a guarantee that external consumer systems, databases or remote effects return to the same time. Capture consumer recovery metadata and state the boundary. Data migrations and external effects may require a supported compensation or separate backup process.

## 8. Restore drills and failure cases

Automated drills restore into isolated environments and test database/object consistency, history/lineage, standards/templates, ACLs, selected asset contracts and Bridge responses. Report duration, data volume, defects, missing credentials, version and policy scope. Test interrupted backups, missing object, corrupt digest, wrong key, absent delta base, incompatible schema, insufficient disk, lost destination, revoked asset and failed migration.

A checksum pass establishes the tested bytes, not application recoverability. A drill that intentionally omits credentials reports that limitation. Never test by overwriting live state. Diagnostic bundles include the manifest, redacted logs and recovery evidence so a failed backup or restore can explain its own failure.
