# ADR 0004: Immutable revisions and consistent recoverable snapshots

Status: accepted.

## Context

WEAVE needs source/history, rollback, export/archive and full backup/restore. These are related but distinct promises. A database copied independently of objects is not necessarily recoverable.

## Decision

Publish immutable content before transactional catalogue references. Keep mutable preferred pointers with audit history and adoption pins. Snapshot the catalogue through a supported API and capture its exact object/configuration closure under a GC lease. First persistent release includes backup and isolated restoration. A mature backup engine handles encryption/transport, while WEAVE owns application consistency.

Restore named recovery points first. Arbitrary point-in-time recovery is deferred until event/object retention and replay have their own tests. Keep current revocation/quarantine controls effective through restores. Use RCV identifiers for recovery and RCN for reconciliation; retire the ambiguous earlier draft REC usage.

## Consequences

Migration, snapshot, garbage collection and restore need coordinated leases and failure tests. Backups cannot live exclusively in the same failure domain. Encryption keys must be recoverable independently. Purge/redaction must cover derivatives and backup policy without pretending immutable history makes sensitive data disappear.
