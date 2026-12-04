# Upstream analysis

Survey: 2026-12-04. Findings below come from the official source at the pinned commit, and installed CLI help. A source finding is not a completed runtime acceptance test.

## Reproducible baseline

Official origin: <https://github.com/openai/codex>. Selected tag `rust-v0.173.0`, commit `fcff6f6317b59220fa4a928b10c8f75cc706960d`, dated 2026-12-01. This matches the installed ascend CLI (`codex-cli 0.173.0`) and avoids relying on moving `main`. Machine-readable metadata is in [UPSTREAM_BASELINE.json](UPSTREAM_BASELINE.json).

The source checkout is `upstream/codex`, detached at that release. Its `.git` retains the official origin and history; build/source caches are not project commits. Upstream uses Apache-2.0 and includes `LICENSE`, `NOTICE` and third-party notices, which must accompany redistributed derived binaries/source. Its Rust workspace uses edition 2024 and `rust-toolchain.toml` pins 1.99.1. Ascend initially has Rust 1.95 installed; a full patched TUI build requires the pinned toolchain and upstream dependencies. The external Mesh workspace can use its own smaller compatible toolchain.

An existing shared daemon reports **0.174.0**, while the CLI reports **0.173.0**. This is evidence of real version skew, not permission to restart it. Tests must run project-owned App Servers and negotiate protocol capabilities. Never use unrestricted `thread/list` against the existing personal daemon.

## Native transport and early router feasibility

The installed CLI supports `codex --remote ADDR`, accepting `ws://`, `wss://` and Unix sockets, plus `--remote-auth-token-env`. `codex agents` opens the original Agent command center. App Server supports stdio, Unix sockets and WebSocket with capability-token or signed-bearer authentication. A Mesh compatibility router can therefore terminate an authenticated native connection and preserve the original Rust TUI rather than imitate it.

Relevant sources relative to `upstream/codex/codex-rs`:

| Concern | Actual source |
| --- | --- |
| CLI remote flags and native entry | `cli/src/main.rs`, `tui/src/cli.rs` |
| Endpoint parsing and remote transport | `app-server-client/src/remote_addr.rs`, `app-server-client/src/lib.rs` |
| Remote startup | `tui/src/lib.rs`, `connect_remote_app_server`, `AppServerTarget` |
| Shared daemon and safe fallback | `app-server-daemon/README.md`, `app-server-daemon/src/launch.rs` |
| Native multi-backend infrastructure | `tui/src/app/backend_sessions.rs`, `tui/src/backend_id.rs` |
| Typed wire request names | `app-server-protocol/src/protocol/common.rs` |

`InitialBackendSessions` already supports extra connections (currently used for a feature-gated Cloud backend); `BackendSessions` retains independent settings, request handles and fairly polled streams. Mesh may either expose one aggregating router or add per-node connections through a small native extension. Choose after runtime routing validation. A single router must explicitly route methods that have no `threadId`: `fs/*`, `model/list`, `config/read`, new-thread creation and other host-wide calls. They cannot silently fall back to the local machine after selecting a remote thread. Tracking an active node per TUI connection or using per-node native backends is required.

The router must remap both client request IDs and server-initiated approval/tool request IDs across connections. Responses belong to the originating native request, not merely the same numeric ID. Closing a TUI connection must release its subscriptions/controller lease without killing the Node's App Server or ongoing task.

## Session identity, history and existing-session joining

`app-server-protocol/src/protocol/v2/thread_data.rs::Thread` exposes both `id` and `sessionId`. **Use `Thread.id` as Mesh `session_id`**: it is the native independent Thread ID; the newer `sessionId` field can be shared by a session tree and is not an independent identity for a fork. No substitute Mesh Agent UUID is needed. Node IDs and transport connection IDs remain separate resources.

`thread/start` creates the genuine persisted Codex thread. `thread/resume` with only `threadId` resumes its original identity and persisted context; do not pass synthetic `history` or copy a rollout. Its override fields are optional: omitting cwd/model/sandbox/approval overrides preserves saved settings. A loaded thread is reused by `request_processors/thread_processor.rs::resume_running_thread`; it checks paths/configuration and subscribes to the existing Core thread rather than creating a second copy. A Node attached to that same App Server can therefore explicitly join it via `thread/read` / resume/subscription and register only the requested metadata.

Historical joining must verify the ID is not actively controlled in a different App Server before cold resume. Native resume coordination serializes canonical IDs *inside* a server (`thread_processor/resume_permit.rs`); it is not evidence of cross-process ownership safety. Mesh must maintain its own lease/fencing and reject uncertain independent running sessions. For a reachable standalone App Server, explicitly attach to its authenticated endpoint. For an inaccessible in-process/stdio server, require a graceful user-managed close and original-ID resume; do not force takeover. The current development session is always excluded.

`thread/list` supports `includedThreadIds` (maximum 100 per upstream request), cursors, limit, sorting, cwd/title/provider/source/account filters. This is useful for fetching only explicitly joined threads without exposing all local history. `thread/loaded/list` returns IDs and pagination; `thread/read` exposes metadata/history; paginated-history threads should use `thread/turns/list` / `thread/items/list`. Global aggregation must enforce membership before returning any rows and own a bounded opaque global cursor.

## Native names and execution status

`thread/name/set` takes `{threadId,name}` and emits `thread/name/updated`. Mesh rename must call this method on the owning App Server, then commit acknowledged metadata. A rename notification from native `/rename` updates the Hub; Hub database edits alone are insufficient. Serialize changes per thread and compare Mesh versions to reject stale remote edits; reconcile actual native name after uncertain transport outcomes.

Native `Thread` includes model, reasoningEffort, cwd, name, timestamps and `status`. Status variants are `notLoaded`, `idle`, `systemError`, and `active` with flags `waitingOnApproval` / `waitingOnUserInput`. `thread/status/changed`, `turn/started`, `turn/completed` and item/stream events supply updates. Keep membership, node connection and native task status independently; offline does not prove interruption or termination.

## Model-callable tools and trustworthy caller identity

`thread/start.dynamicTools` is experimental and accepts canonical function/namespace specs. `protocol/src/dynamic_tools.rs` defines the exact schema. The host receives **server-initiated** `item/tool/call` with `threadId`, `turnId`, `callId`, namespace, tool and arguments; it responds with `{contentItems:[{type:"inputText",text:"..."}],success:true}`. Bind Mesh calls to the trusted Node/backend and that native `threadId`; reject sender identity supplied in arguments. The Hub checks that the authenticated Node owns this membership.

`thread/resume` and `thread/settings/update` do **not** expose a dynamic-tools update field in this release. Core has `CodexThread::replace_dynamic_tools`, an ordered persisted update with `allow_persistent_dynamic_tool_updates` host opt-in, but App Server has no public route to it. Newly Mesh-created sessions can persist their original dynamic tools and retain them on resume. Adding Mesh tools to arbitrary existing sessions requires a small verified upstream extension or a correctly authenticated MCP integration; joining metadata alone is insufficient to claim existing agents can use tools.

MCP must not assume one process equals one thread. `app-server/tests/suite/v2/mcp_connection_sharing.rs` proves that supported stdio servers may be shared across loaded chats and tools calls carry protected connection leases. `codex-mcp/src/connection_manager.rs::call_tool` does not universally attach a trustworthy native Thread ID. `codex-mcp/src/tool_request_meta.rs` provides a host-installed `McpToolRequestMetaHook` whose provider receives thread/turn/call IDs; using it requires explicit trusted host setup. Do not derive caller from model-provided arguments, shared process environment, directory, or arbitrary caller `_meta`.

## Safe message provenance without human impersonation

This release has an immediately useful native injection path: `turn/start` with `input:[]`, `toolOutput:{name:"mesh_message",namespace:"mesh",output:"<serialized authenticated envelope>",retain:false}` and `turnTrigger:"mesh_request"`. `request_processors/turn_processor.rs` validates that toolOutput and nonempty input cannot be mixed, then constructs a `ResponseItem::FunctionCallOutput` with tool name/namespace. This lets a Node deliver labeled tool data, instead of presenting another Agent's text as a human/system/developer instruction. Actual model and history behavior still needs a real runtime test. Do not put agent content into developer/base instructions.

Core also has `TurnInput::InterAgentCommunication` and `InterAgentCommunication {author,recipient,content,trigger_turn,...}`. The external App Server API does not expose that input form in this tag. A future scoped extension can reuse it. Existing `turn/steer` accepts normal input only; until a provenance-preserving steer route is implemented, queue during active turns rather than disguise an Agent message as human input. Never use message delivery to resolve or bypass a pending approval.

## Command center and remote filesystem risks

Native files include `tui/src/app/agents_overview*.rs`, `app/command_center.rs`, `app/agent_center_tests.rs` and `slash_command.rs`. They already implement filters, grouping, keyboard actions, Task Details, models/reasoning, live activity and opening/resuming a selected native conversation.

`agents_overview_view.rs::AgentsOverviewProjectGroup::for_thread` calls local `repository_identity(thread.cwd.as_path())` with worktrees enabled. Task Details renders raw `thread.cwd`. A Mesh extension must attach separate display metadata (node ID/name, remote home, connectivity) and bypass local repository/canonicalization logic for remote rows. Both project headings and details must format `node:~/relative` against the **remote** home, or `node:/absolute` outside it. `cwd` must stay the native real server path; never turn `node:path` into a `PathBuf` for execution.

Remote TUI already has host filesystem RPC support in `app_server_session/fs.rs`: it reads environment metadata and sends `fs/readFile` etc. through the App Server request handle. It validates workspace changes and does not assume preview paths belong to the client. A Mesh router still needs to keep those threadless host RPCs tied to the selected owning node and enforce node-side directory policy. Audit Git diff, shell/open/editor, attachments, resume/fork, model/config and permission pathways before claiming complete remote compatibility.

## Verification boundary and next gates

Verified now: official clone/tag/commit, installed CLI and App Server help, existing daemon version via its read-only `version` command, source-level protocol fields and routing paths. Not yet proven by this document: runtime create/resume/rename/toolOutput, model tool calls, remote approvals, native global TUI or cross-machine execution. Those require project-owned test sessions and recorded actual output in `TEST_REPORT.md`.

Priority gates: (1) exact-version native protocol probe and original-ID resume; (2) native TUI through a project-owned authenticated proxy before completing the backend; (3) two-node thread routing plus server request correlation; (4) dynamic tool execution with true caller binding; (5) display-only remote path patch and native snapshots; (6) all acceptance tests A–H on real machines.
