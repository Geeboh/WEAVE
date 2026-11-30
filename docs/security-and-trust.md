# Security and trust boundaries

This is WEAVE's implementation threat model. It defines concrete controls and acceptance work without claiming a complete security guarantee. Review it whenever a source adapter, executable analyzer, authentication mechanism or autonomous action is introduced.

## 1. Assets worth protecting

Source code, private documents, credentials, user comments, attribution, project paths, backup keys, and client authentication data may be sensitive. Library integrity and trusted standards also matter: a poisoned recommendation or template can affect many projects. Token budgets and compute/network/storage budgets protect against runaway work as well as malicious inputs.

Treat uploaded archives, webpages, repository content, model output, package manifests, scanner output and comments as data from a trust boundary. A verified source signature proves origin/integrity under a key, not correctness or safety. A source being public does not establish reuse permission.

## 2. Threat-to-control mapping

| Threat | Required boundary/control | Acceptance evidence |
|---|---|---|
| Secret accidentally harvested or logged | Classification, secret scanning/redaction, scoped retention, no raw request bodies in default logs | Synthetic secret remains absent from search, previews, logs, exports and backups |
| URL fetch reaches local/private service | Fetch broker, normalized-address policy, redirect rechecks, egress restrictions | Public profile rejects local, private, metadata and rebinding cases |
| Archive escapes/exhausts storage | Entry validation, no-follow policy, size/ratio/nesting/count limits | Traversal, symlink/hardlink, duplicate path and expansion fixtures reject safely |
| Repository executes code during inspection | No hooks/install scripts/macros; sandbox optional analyzers/builders | Host marker/egress fixture cannot execute or escape |
| Malicious webpage preview | Separate isolated origin, sanitization, sandbox/CSP, network restrictions | Script/handler/CSS URL test cannot access service session or network |
| Prompt injection in sources/comments | Source text never becomes trusted policy/tool instructions | Embedded “ignore policy / send secrets” text remains quoted data |
| Unauthorized read/adoption | Server-side scopes and policy checks on each object/action | IDs/hashes do not bypass ACLs or leak private existence |
| Stale plan overwrites user work | Project identity, revision/preimage hashes and lease checks | Concurrent edit blocks application; no forced rewrite |
| Poisoned improvement | Independent evidence, immutable candidates, bounded promotion policy | Candidate cannot approve its own new standard or silence findings |
| Backup rollback revives revoked access | Restore into isolated mode; current revocation reconciliation | Old token and denied asset remain denied after restore |
| Runaway model/analyzer | Explicit cost/time/concurrency budgets and resumable cancellation | Budget exhaustion produces a bounded error/receipt |

## 3. Access and LAN service

LAN accessibility is required from first launch, including onboarding. Default to `0.0.0.0:8767`, print detected LAN URLs and a terminal QR code, and validate allowed hosts/origins. A minimal setup shell is remotely reachable; all library/source/agent APIs remain denied until an atomic first-owner claim uses a strong one-time code printed at the server console. Keep the code short-lived, rate-limited and out of normal logs. The QR contains only the LAN URL. Print the expiring owner/setup code separately; never put it in a QR, URL fragment, query string or access log. Loopback is an explicit opt-in setting only. The final M1 gate requires actual onboarding and authenticated access from a second LAN host. Isolated network namespaces are supplementary CI coverage, not a substitute for that evidence. Diagnose bind/interface/firewall/route failures without silently changing to localhost.

Use independent user/session and agent credentials. Scopes distinguish reading metadata/source, creating candidates, changing settings/standards, adopting into named roots, deployment, and backup/restore administration. A trusted OMP process does not automatically gain the service administrator's filesystem reach. Enforce scopes server-side on every request and content-object retrieval; frontend controls are presentation only.

Support TLS or an authenticated reverse proxy for remote credentials, secure cookies where appropriate, CSRF protection for browser mutations, and sensible session expiry/revocation. Do not embed service secrets or one-time setup codes in static dashboard assets, URLs, QR codes or diagnostics. Store only minimal auth metadata in exported packs.

## 4. Agent and model boundaries

User comments and AI comments are distinct channels. A human's approved policy configuration is authoritative; ordinary comments, source READMEs and model annotations are not instruction channels. If users want a note to become enforceable policy, provide a deliberate promotion path with scope, version and checks.

A model request contains only authorized selected context, never ambient credentials or arbitrary full repositories by default. Configure allowed providers, local/offline mode, per-project export policy, redaction, spend limits and audit metadata. Disabling external providers must prevent embeddings/summaries from silently using a remote fallback.

Models return proposals and bounded structured output. Validate against schemas, treat paths/commands as untrusted, and route effects through typed application operations. Do not execute free-form shell emitted by a harvested document or model. A model cannot expand its own grants, disable tests, approve its candidate, change standard precedence or reclassify an unknown license as safe.

## 5. Execution and dependency isolation

Source reading is read-only. Executing tests/builds/converters is a separate capability with a sandbox, resource budgets, controlled workspace, no host secrets, and network denied unless the job specifically needs approved access. Dependencies are pinned/resolved through policy; package lifecycle hooks remain off during simple inspection.

Language servers and analyzers can read project files and invoke external tools. Their adapter declares those effects and versions, not simply a “parser” label. Loading native grammar/plugins is code execution requiring a trusted installation mechanism. The service runs unprivileged; isolated workers receive only selected paths and temporary write locations.

Sandboxes differ by OS. Publish the supported isolation profile and residual limitations rather than pretending all platforms provide identical guarantees. Never silently fall back from an unavailable sandbox to executing harvested code on the host.

## 6. Provenance and rights

Store origin URL/repository, exact snapshot/path/range, contributors/notices, declared and detected license information, tool/confidence and relevant scope. Mixed components retain per-part attribution. Unknown rights are explicitly unknown; automated redistribution/adoption follows a configured rights policy and records its decision. ScanCode and REUSE provide metadata foundations [R11, R14 in references], but tool output is not legal adjudication.

Removal from recommendations is immediate and reversible. Deprecation, archive and quarantine are independent choices; they are not necessarily a single linear lifecycle. Purge is deliberately distinct from hiding an asset. Emergency secret redaction invalidates search/embedding caches and derived outputs, records a minimal nonsecret tombstone, and identifies backups/destinations requiring treatment. Encryption alone does not make exposed secrets unexposed; rotation is an external recovery action where appropriate.

## 7. Audit and diagnostics

Record actor, scoped authority, operation, preconditions, effect receipts, outcome, tool/configuration revisions, and correlation IDs. Avoid raw source, credentials, tokens or full external request bodies in default logs. Detailed debug capture is bounded and opt-in, with a preview/redaction step before export.

Audit events are append-only at the application layer; optional protected remote copies/signatures strengthen integrity. Do not claim tamper-proof logging if the host administrator can rewrite storage. Diagnostic ZIP self-analysis reads bounded entries without extracting arbitrary files, validates the bundle manifest, correlates runs and emits a human-readable report; it never runs bundled scripts.

## 8. Security status and autonomy

Track findings and exception expiry independently of immutable code revisions. Current security state can invalidate a recommendation even when the content is unchanged. “Tests passed,” “pure,” “signed,” “starred,” and “standard” are different facts; none substitutes for current relevant checks.

Automatic repair candidates are useful. Promotion or consumer deployment is governed by an explicit policy, current evidence, supported rollback/compensation and measured scope. Existing authorization should avoid repeated routine prompts; unresolved material scope produces a precise block and reviewable plan. The system cannot promise 100% safe autonomous remediation.
