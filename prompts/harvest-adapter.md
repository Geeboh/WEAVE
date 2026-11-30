# Implement a harvest adapter

```text
Implement the next roadmap-approved WEAVE source adapter. Read the ingestion,
security, intelligence and functional specs, adapter contract and assigned cases.
Do not build a parallel asset store or trust pipeline.

Define supported source identities, immutable revisions, categories, limits,
credential references, license/provenance fields and coverage states. Use the shared
operation engine for preview, progress, cancellation/resume and idempotence. Scanning
must not run project hooks, package installs or notebooks by default.

Implement strict path/URL/archive containment and bounded resources. For webpage
selection, HTML/CSS with Content off must exclude retained editorial text from
objects, logs, indexes, embeddings and previews; scripts/media/fonts need independent
selection. Document any transient parse and allowed metadata.

Use representative positive and adversarial fixtures. Verify exact exclusions,
source identity, partial/unsupported parsing and interruption behavior. Keep useful
metadata for unsupported formats within retention policy. Return a capability matrix
and actual validation results, not a generic claim to support everything.
```
