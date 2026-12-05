# Requirements audit against the full original objective

Scope update, 2026-12-05: the user removed the standalone management TUI launcher
from the product. The command-center gate and native UI findings below are a
historical audit of the original objective. Hub/web, Node, ordinary Codex
MCP/Skill, native App Server routing, bridge and upstream patches remain.

Audit date: 2026-12-04 15:09 UTC. This review derives requirements from the
original goal file and uses the current repository, deployed services and
recorded acceptance evidence. It does not reduce the original scope to the MVP
that currently runs. Evidence under `.mesh/` is private local runtime state and
must not be published with credentials, message bodies or unrelated histories.

## Acceptance tests

| Gate | Direct evidence | Verified scope | Still unverified or incomplete |
|---|---|---|---|
| A — node discovery | `.mesh/cluster/manifest.json`, `node-discovery.json`, actual Hub RPC and listener inspection | ali hosts the Hub without Codex; ascend/gpuplct connected with distinct persistent IDs and credentials. All services bind loopback and use SSH tunnels. OS/arch/CPU/memory/models/software/capacity/allowed paths are visible. | Direct gpuplct→ali public TCP 9010 was tested and refused; no public listener/TLS deployment. Accelerator runtime is not usable/probed; cross-architecture builds are untested. |
| B — existing Agent join | `.mesh/existing-join-evidence.json`; `.mesh/existing-node-tools-final-evidence.json`; `probe-existing-join.py`, `probe-existing-node-tools.py` | Original ID/history/name/cwd and restrictive approval/sandbox settings survived saved restore and same-App-Server attachment. A real model invoked Mesh tools through the attached Node; original tools stayed routed to the original frontend. Node restart rebound without replay and did not restart the native backend. | Standalone running processes cannot be taken over. Saved foreign sessions require explicit restore by their owner. Other versions and cross-home migrations are unverified. |
| C — bidirectional communication | `.mesh/cluster/acceptance-evidence-ABC-delivery-passed.json` and deployed manifest | Actual models on A/B discovered peers, sent an attributed request/result using callbacks bound to native IDs, and A consumed the exact same result message ID and understood it. No simulated agent/result. | Correlated host inbox tool output is represented as a valid outstanding native tool call; alternatives from other providers/protocol versions need verification. |
| D — remote creation | Same acceptance evidence, sessions A/B/C | A created real C on gpuplct; same request key returned the same native ID; C sent an attributed follow-up that A received. Destination path, created_by and native identity were checked. | Every process-crash ambiguity window is not automatically reconciled; uncertain creation is fail-closed for manual reconciliation. |
| E — rename | Acceptance evidence, native TUI test frames, recovery evidence | Native `/rename`, a Mesh model rename of another Node's session, and Hub/native synchronization were exercised. Tested identity/name survived restart. | Full concurrent rename conflict injection and rollback under failed remote native write are not tested. |
| F — global native command center | `.mesh/native-tui-final-actions-verified.json`, `.mesh/native-tui-model.json`, `.mesh/cluster/router-evidence-reviewed.json` and approval retest | Patched Rust UI passed a real PTY run with local/global rosters, remote Project labels/details, exact ID selection/Enter, remote conversation and target-host command turn. `/mesh` reads, `/status`, `/send` delivery to a peer on the other Node, `/spawn` creation of an idle joined native session, and rendered remote `/diff` with a known fixture passed all 27 checks against the ACL-fixed deployed package. | The shortcut test used an ordinary no-wake message and a spawn with no initial task. Approval and interruption were verified through native protocol probes, not UI keyboard acceptance. Other UI feature combinations and long-lived event resync remain unverified. |
| G — recovery | `.mesh/cluster/recovery-evidence.json` (22 checks), `.mesh/cluster/offline-wake-final-verified-evidence.json` (16 checks) | Real offline `notify` persisted through Hub restart without inference. Separately, A sent a real `enqueue` request while B Node was stopped; Hub persisted one row and B had no copy. Reconnect delivered and woke B once; B completed a real model result turn; a second Node restart kept one processed row, the same turn ID, and unchanged canonical history. Existing IDs/names/history and ordinary local inference with Hub down were also verified. | Ambiguous dispatch after process crash remains fail-closed and needs reconciliation; interrupted native runtime restart, event-gap replay, backlog behavior and every crash timing need further testing. |
| H — security/compatibility | Recovery negatives, privacy probe, artifact tests and Hub/Node suites | HTTP/WS authentication, competing controller, forged sender, directory allowlist, filesystem writes, approvals, message dedup/bounds, shared-session callback ownership and unjoined event privacy were tested. Artifact exports are opt-in, descriptor-anchored, symlink-safe, private, bounded, hash-verified and non-overwriting. | Wake-budget exhaustion, model-origin denied ACL branches, hostile local filesystem races beyond artifact openat and comprehensive native-off compatibility matrix remain incomplete. |

Earlier failed C probes (orphan HTTP tool output; missing helper) remain preserved.
The successful model-to-model run used the final complete package and stronger
tool/result-envelope assertions; an arithmetic answer alone was rejected.

## Architecture and feature inventory

| Objective area | Current implementation/evidence | Remaining gap |
|---|---|---|
| Masterless Hub/Node | Hub only authenticates, stores, routes and audits; inference is local App Server. Creator metadata does not give a permanent role. | No durable production key rotation or per-thread multi-tenant visibility grants. |
| Session-native identity | Native Thread ID is the Agent key; duplicate ownership conflicts fail; fork has a distinct tested ID; rename preserves ID. | Session-ID conflict recovery across two genuinely cloned stores is not end-to-end automated. |
| Existing-session attachment | Private Unix/verified WebSocket attach, loaded-ID check, explicit join, original ID/history/policy preservation, native tools and callback lease tested. | An ordinary Codex daemon can be explicitly attached through the new local MCP path; arbitrary independent processes still require their owning backend. Cross-version history migration remains unsupported. |
| Models/tools/messages | Real model-callable tools bind the callback's threadId, no caller-supplied sender. Durable SQLite inbox, monotonic ACKs, sequence, TTL, idempotency, bounded create/wake, namespace ownership, restart callback rebinding. | Agent-level result/processing can still be ambiguous on native crash; no proven active-turn peer steer. Patched tool-output delivery still rejects steer. The separate opt-in stock MCP path supports labelled native-input queue/steer; see STOCK_CODEX.md and its isolated acceptance scope. |
| Remote create/name/task state | Native creation and name changes route to target Node with allowlists, idempotency and failure journals. Task, membership, and connectivity are separate. | Full active-task concurrency policy and all task-status transition races need tests. Archived/Left/Offline are distinct; native Deleted is deliberately not offered. |
| TUI/path/routing | Native v0.173 UI patch keeps host-prefixed display paths separate from remote cwd, global/local view and per-Node route leases. Native+mesh status, fork/archive, model and git diff RPC paths tested. | New-thread-in-global-view fails closed pending explicit destination UI selection. Broad editor/attachments/worktree paths are not all adapted. |
| Native user commands | Original commands remain; patched `/mesh` reads, native `/status`, `/rename` and rendered `/diff` are tested. `/send` delivered an attributed cross-Node message without waking its recipient; `/spawn` created one joined native session on the selected Node with correct cwd/creator and no turns. | Quoting/error variants and `/spawn` with a model-starting initial task need wider TUI coverage. |
| Capabilities/artifacts | Live OS/arch/CPU/memory/software/models/allowlists/max agents/max concurrent turns and custom tags. Optional operator-published artifact download is read-only and integrity-checked. | GPU/NPU usable runtime discovery, automatic software catalogs beyond probes, groups and generalized file transfer/distributed `mesh://` are not implemented. Artifact export test bytes are dedicated only. |
| Security/lifecycle | Loopback+SSH, per-Node/client credentials, fencing generation, private configs, approval forwarding, bounded payload/rates/queues and native capability negotiation. | Production TLS, backup/retention, HA Hub, dynamic credentials, descriptor-safe Node workspace opens against hostile local races, full multi-TUI arbitration and durable streaming-event replay are incomplete. |
| Build/provenance/docs | Official `rust-v0.173.0` pinned and patched with numbered reproducible patches; Apache license/notice retained; no remote push. Build and deployment scripts include exact package hashes. | Official matching runtime helper is packaged because upstream V8 helper source build fetch is unavailable in this environment; exact version/hash provenance is documented. No verified arm64 build. |

## Current validation and execution scope

Latest Rust Workspace check: `cargo fmt --all --check`, Clippy with warnings
denied, `cargo test --workspace --locked` (34 passed, one ignored native-auth
integration test), and `cargo build --release --locked`. The ignored test is
not counted as pass. Patched native protocol tests pass 331 with one ignored,
focused TUI tests pass five; App Server/protocol/TUI Clippy passed with warnings
denied. See the exact native source/package and UI evidence in `TEST_REPORT.md`.

The final deployed Rust Mesh hash is
`17f3da9988c169765f09b804ee095d2f5bca7f79c322ab9f88197ebecc772f1d`, and the
final separately packaged native Codex hash is
`07a060c8e6839215abde5fef387daedd8f0f95e2be820d00df4cb23c817da0e0`. Both Nodes
are online. The package uses the version-matched official code-mode helper; it
is not a source-built V8 helper. Earlier test runs remain tied to their recorded
hashes and are not generalized across later builds.

The original objective remains open. The final patch replay, merged native build,
Rust workspace checks, deployed hashes, rendered slash/diff PTY run, and offline
enqueued-request wake have now been rechecked. Remaining work includes an
approved provenance-preserving active-turn steering protocol, cycle/conversation
depth bounds beyond create ancestry, harder event/backlog resync, a node-targeting
new-thread UI, production transport/portability, artifact transfer and wider
recovery testing. The final no-model PTY run also verified successful `/send` and `/spawn` actions. No evidence proves every native command, requested
architecture, or failure/restart permutation is complete.

Source review found and fixed a `mesh/control` operation-ACL bypass. The Hub now
checks the inner grant before claiming a controller or forwarding. Helper and
actual-dispatch regressions passed; a real isolated Hub HTTP probe rejected six
inner operations using a `mesh.native`-only credential. Evidence:
`.mesh/native-acl-http-final-evidence.json`. This fix is included in the current
deployment, and the full-grant TUI actions passed against it.

## Ordinary Codex MCP continuation

The ordinary CLI can use a separate stdio MCP adapter, with caller identity from
native tool metadata and a private same-user Node socket. Explicit host opt-in
allows generated-header peer requests in native queue/steer input. The existing
test fleet is not automatically migrated by this source change. No timer was
implemented. Exact stock versions, model runs, failure evidence and remaining
remote-deployment gaps are recorded in TEST_REPORT.md.
