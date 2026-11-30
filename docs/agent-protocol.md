# Agent protocol: minimum context, useful actions

This is the target interface contract. The bootstrap CLI does not implement these services. MCP, REST, CLI, OMP and the dashboard must share the same application operations, validation and policy checks.

## 1. Minimise total work

Try reference/reuse, configuration, template instantiation, composition and adaptation before generation. Suitability is a constraint: reject an unsafe, incompatible or undocumented asset even if its reuse would consume fewer immediate tokens.

The primary unit is a successfully completed task. Count agent input/output, cached input separately, tool schemas and outputs actually placed in context, backend model calls, unsuccessful attempts, integration and verification. Report both tokens and time; report measured savings only against a comparable measured baseline. Counterfactual savings are estimates with a method and confidence, never precise invented totals.

The initial configurable retrieval defaults in [config/defaults.json](../config/defaults.json) are three candidates, a 6,144-byte response ceiling and a requested 1,200-token budget. These are design budgets, not achieved performance claims. Enforce exact token limits only with the negotiated tokenizer. Otherwise disclose estimation and enforce the independent byte limit; bytes are not tokens.

Count the complete serialised response, including status, evidence references, framing and metadata. If a client receives both MCP text and structured content, include the actual context duplication in measurements. Avoid wasting more context on verbose accounting than on the result.

## 2. Progressive disclosure

| Stage | Agent receives | Data retained by WEAVE |
| --- | --- | --- |
| Find | Up to three IDs, short capabilities, qualification, compatibility and limitation summaries | Source, full graph, scan history, tests |
| Resolve | Pinned asset/revision, contract, dependency and standard requirements, adoption options | Large manifests and raw evidence |
| Prepare | Immutable plan ID, inputs fingerprint, scope, small change summary, blockers and evidence handles | Generated patch and test execution inputs |
| Run | Job handle and compact outcome | Long-running logs, detailed diagnostics, output files |
| Verify | Pass/fail/unknown, evidence revision and a next action | Complete reports and benchmark samples |

Only retrieve source excerpts when they change a decision. Support exact ranges, dependency-closed slices, diffs and cached object handles. Resource links and hashes are useless without authorisation checks at retrieval time; enforce access at every resolution.

## 3. Tool surface and operation catalogue

The initial hot MCP surface is `weave_find`, `weave_resolve`, `weave_prepare`, `weave_run` and `weave_status`. Detailed retrieval, schemas, comments, templates, standards and administration can be activated on demand. Avoid registering dozens of large schemas in every agent session.

The machine-readable design catalogue is [api/operations.json](../api/operations.json). Previously discussed names such as `weave_get`, `weave_adopt`, `weave_standards`, `weave_template_instantiate` and `weave_feedback` remain discoverable operation aliases; they need not all be permanently exposed tools. A future breaking rename requires protocol version negotiation and migration guidance.

`weave_prepare` takes a typed operation and parameters; it can create a library plan, not apply an arbitrary shell command. `weave_run` accepts a server-generated plan/job ID and idempotency key. An input field saying `approved: true` is never sufficient authority. The server resolves authenticated actor, workspace capability, governing policy and a current approval record independently.

## 4. Results and failure semantics

Use [agent-result.schema.json](../contracts/agent-result.schema.json). The `result_kind` discriminator selects retrieval, plan, job or error results; prepare/run/status have typed plan/job receipts. Results carry a snapshot of library, index and policy revisions, bounded evidence handles, coverage and usage metadata. `usage.payload_bytes` measures the payload member; the transport separately caps and records the complete serialised response and any protocol duplication. Distinguish these conditions:

- A suitable qualified match exists.
- No match exists within a completed indexed scope.
- The index is incomplete, stale or unsupported for the request.
- Compatibility, licensing, qualification or security policy rejects available candidates.
- A budget/capability is unavailable.
- A plan is stale or user changes conflict with it.
- A job is still running, failed, cancelled or completed with explicit partial coverage.

No-result is not proof that no solution exists. Raw discoveries may be shown only with their status and excluded from default adoption recommendations. Star counts and AI comments cannot override qualification or licensing blocks.

Advertise a minimum response budget and reject smaller requests before execution with a bounded transport error. When a normal result will not fit an otherwise valid budget, return a compact `budget_too_small` receipt or a handle to details. Never truncate mandatory limitations, omit a safety blocker or emit partial JSON to meet a size target.

Use opaque cursor pagination tied to a snapshot and query fingerprint. Bound cursor TTL and size; invalidate on scope/access changes. Do not make global knowledge discoverable through a count, error message or cached result available to a less-privileged user.

## 5. Cache contract

Analysis keys include source bytes, language/parser/analyser version, build/dependency context, relevant options and contract version. Retrieval keys additionally include query, selected scope, permissions, library/index revisions, policy revision and ranking configuration. A security block or revoked access invalidates the relevant result immediately, regardless of TTL.

Use short-lived negative caches so an earlier miss does not hide a newly harvested asset. Cache failures only with their transient state and retry condition. Record actual cache hits separately from estimated avoided tokens. Effectful operations require idempotency and freshness checks, not memoisation by name alone.

## 6. Reconciliation and adoption

For `assess`, build a read-only coverage report and identify relevant alternatives. For `reconcile`, resolve applicable standards and candidate assets, then produce an ordered remediation plan with dependencies and verification requirements.

Pin the base project revision/worktree fingerprint, selected asset revisions, dependency resolution, standard versions, policy, intended files, expected hashes, migration/rollback operations and required authority. A selected library asset can change after planning; application uses the pinned version and rechecks current revocations.

Before apply, detect dirty/conflicting project files. Work in an isolated worktree or staging directory; never reset user edits. Apply dependency-ordered patches, run bounded relevant checks and record consumers. A one-button action can prepare and verify a candidate; broad deployment remains a distinct capability.

Bind each plan and idempotency key to the authenticated actor, project, operation, source scope and intended input fingerprint. Possession of a plan ID is not authority. Reuse of a key with different inputs is a conflict, not permission to repeat or replace an operation.

## 7. OMP integration

Register one `weave` slash command and dispatch subcommands. The target actions include `harvest`, `find`, `assess`, `reconcile`, `plan`, `apply`, `verify`, `rollback`, `status` and `reuse-first`. Capability discovery decides which are available; an unimplemented action returns an honest limitation.

The upstream extension factory and registration APIs were inspected at the [pinned official OMP guide](https://github.com/can1357/oh-my-pi/blob/e69e49b8ef78e8f1d00256c78196fdff76c123b1/docs/extensions.md). That is a research reference, not a guarantee about the user's installed version. M2 must pin and test a supported host range, import only public API surfaces, and exercise loading, dispatch, compact responses and cancellation. UI helper exports have changed before; do not hard-code private imports from another project's installed copy.

Reuse policy has advisory, reuse-first and strict modes. Reuse-first is the default. An unavailable service should be reported once with bounded retry and a fallback consistent with project policy. Strict mode records an explicit exception when no eligible match is found; it must not trap the agent in endless unsuccessful searches.

## 8. Protocol compatibility and transport

Use JSON Schema 2020-12 with bounded schemas and a versioned application envelope. The initial MCP compatibility target is an explicitly negotiated supported version; the [2025-11-25 tools specification](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) is the bootstrap reference for input/output schemas and structured results. Verify SDK behaviour at implementation time rather than claiming support for whatever is latest.

Local stdio and authenticated service transport should share capabilities. MCP transport choice does not change native LAN dashboard requirements. REST uses `/api/v1/` and schema/capability negotiation. Authenticated capability discovery must not expose private roots or credential details. Detailed service endpoints are specified as implementation work rather than invented as a running API.

## 9. Benchmark design

Use a fixed task corpus spanning small functions, templates, composed features, incompatible candidates, incomplete indexes and failed integrations. Compare the same task success criteria and model settings with and without WEAVE. Record cold start, warm catalogue and cache-hit runs separately. Include first-time harvesting/model-analysis cost amortised over actual reuse count; keep a separate storage/CPU view.

Release evidence should show completed task count, reuse success/failure, exact input/output totals where available, tool calls, wall time and regressions. Report distribution, not only the best example. At least one test must show an agent adopting code by reference without putting full source into its context.
