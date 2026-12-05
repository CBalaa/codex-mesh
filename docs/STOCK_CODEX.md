# Ordinary Codex with Mesh MCP

For npm 0.2.0 users, use `codex-mesh setup` and `codex-mesh doctor`; see
[INSTALL.md](INSTALL.md). The manual/source-tree workflow below is retained for
operators and existing deployments. Do not run it over an npm-managed Skill.

This is an opt-in compatibility path for the unmodified Codex CLI and its shared
App Server/daemon. The Mesh management TUI is optional. No timer/scheduler is
included. Validation scope and exact builds are recorded in TEST_REPORT.md.

## One-time host configuration

The host operator must configure a Node to attach to the **owning** App Server,
not spawn a second server for a session already in use. Read only the daemon's
status with:

```sh
codex app-server daemon version
```

Use the returned `socketPath` as an explicit `unix://` endpoint. CLI and daemon
versions may differ; check both. The socket and parent must be private and owned
by the same user. No daemon restart or remote-control enablement is required
just to connect locally. Do not change another running Node's backend while it
has active work. Use distinct credentials/Node identity and a fresh state directory
for an additional Node; on version 0.2.0, `credentials issue` on the Hub host adds per-node grants
that new authentication reads without restarting Hub. Earlier deployed Hub
versions need a deliberate operator upgrade before npm setup.

In addition to the existing Node ID, Hub URL, token and destination directory
allowlist, configure:

```json
{
  "app_server_endpoint": "unix:///absolute/private/path/from-daemon-status.sock",
  "stock_message_input": true,
  "local_mcp_socket": "/absolute/private/mesh-runtime/mcp.sock",
  "auto_wake": true,
  "max_auto_wakes": 20
}
```

These are a configuration **fragment**, not a complete Node configuration.
Create the `local_mcp_socket` parent with mode 0700. Node creates the socket with
mode 0600 and checks same-user kernel credentials. Local MCP does not receive the
operator token. Each machine needs its own local adapter; do not expose its socket
over a public network. The existing default test deployment is not automatically
converted by building this change.

With that Node running, register the separate Mesh executable once:

```sh
codex mcp add mesh -- /absolute/path/to/codex-mesh mcp \
  --socket /absolute/private/mesh-runtime/mcp.sock
```

For an isolated trial without changing global configuration, use a per-thread
`mcp_servers.mesh` override instead. Existing already-loaded threads may require
native MCP reload/reconnection or a later session to see newly registered tools;
registration does not itself enroll any session. Keep native sandbox and approval
settings. Approve the Mesh tool calls through ordinary Codex prompts as needed.

## Discoverable Skill and MCP installation

The Skill is the model-facing guide; MCP is the executable tool connection.
Both are needed for convenient ordinary Codex use. The versioned Skill lives at
`skills/codex-mesh/`; it explains joins, discovery, recipient resolution, delivery
modes and replies without requiring the model to inspect this repository.

After provisioning a running local Node as above, install both entries:

```sh
python3 scripts/install-stock-skill.py \
  --binary /absolute/path/codex-mesh \
  --socket /absolute/private/mesh-runtime/mcp.sock
```

The installer verifies the private same-user live socket, MCP initialize and all
eight tools, copies the Skill to `~/.agents/skills/codex-mesh`, and registers the
`mesh` MCP server with `codex mcp add`. It refuses to overwrite an unmanaged Skill.
It neither enrolls sessions nor provisions credentials/services. Existing other
MCP registrations are preserved. Re-run it to update the managed Skill.

Open a new ordinary `codex` session in an allowlisted directory. Select the Skill
with `$codex-mesh` (or through the client's Skill picker), then say:

```text
$codex-mesh 加入 Mesh，列出在线机器和 Agent。
给 <Agent 名称或原生 session_id> 发消息：帮我检查……
这条消息立即插入；不要等当前任务结束。
查看 Mesh 收件箱。
退出 Mesh。
```

Loading the Skill alone does not join. Asking to use/connect Mesh triggers an
explicit `mesh_join`; even discovery and inbox tools require joining first.
Skill/MCP discovery is client/session dependent, so an already loaded session
may need its native reload or a new session. Registration does not modify its
history or publish it. The host directory allowlist still applies.

## Daily use

Run `codex` normally. Ask it to call `mesh_join` to explicitly join the current
session. The model cannot choose a sender ID: the adapter takes `_meta.threadId`
provided by native Codex, and Node verifies the selected thread's ownership and
canonical working directory. Only explicitly joined threads are advertised.

Then ask it to:

* list machines with `mesh_list_nodes`, or enrolled peers with `mesh_list_agents`;
* send to a specific native `recipient_session_id` (or unique name) using
  `mesh_send_message`;
* read its own persistent inbox using `mesh_get_messages`;
* leave using `mesh_leave`, preserving the underlying native session/history.

A send defaults to `message_type=request`, `delivery_mode=enqueue`. Stable caller
supplied `message_id` values make intentional retries idempotent at the Hub. If
an MCP operation times out after submission, inspect status before retrying; the
mutation outcome may be uncertain. MCP arguments cannot override caller identity.

## Wake and delivery modes

`stock_message_input=true` explicitly accepts a compatibility tradeoff: peer
content arrives through native user-input machinery, preceded by a generated
Mesh header. It is **not** a separate protocol permission level. The body remains
external content; it grants no authority to change policies or bypass approvals.
Sender identity/message ID come from the authenticated Hub envelope, not the
body. Mesh stores the original envelope separately from the display text.

* `enqueue`: native `thread/queue/add` stores the input, and native idle-only
  `thread/queue/start` starts it. A busy recipient finishes its current turn first,
  like Tab queueing; it is not steered by a competing `turn/start`.
* `steer`: an active recipient gets `turn/steer` with its exact expected Turn ID,
  like Enter during a turn. If the recipient is idle, the idle-only queue starts a
  new turn. A turn-mismatch/error is recorded as uncertain, without silently
  downgrading to another turn or retrying execution.
* `notify`: inbox only. It does not start inference.

Only `request` messages with enqueue/steer wake an opted-in recipient.
Use `reply`/`result` with `notify` for acknowledgements and results, and read them
through the inbox, to avoid automatic reply loops. This is not a promise that every
ordinary notification wakes the model. `max_auto_wakes` is currently a lifetime
per-enrolled-thread dispatch budget in that Node database, not a rolling quota.
The Node's concurrent-turn limit and native approval handling still apply.

Queue insertion and Mesh journaling span separate databases. Native client IDs
bind delivered items back to Mesh messages, including already-recorded history
on recovery. Ambiguous insertion/steer outcomes are not automatically replayed.
This is not a general exactly-once guarantee. Queue TTL is checked before native
insertion; once handed to the native queue, execution follows native queue policy.
Closing the TUI does not make a native daemon's pending approval magically resolve.

## Reproduce the isolated real-model check

```sh
cargo build --release --locked
.mesh/venv/bin/python scripts/probe-stock-mcp.py \
  --codex "$(command -v codex)" \
  --evidence .mesh/stock-mcp-new-run.json
```

Requires the existing isolated Python environment with `websockets`. The script
starts only owned Hub/Nodes and private stock App Servers. It never attaches to,
restarts or enumerates the development daemon's private threads. It creates known
new threads and uses real model calls/MCP/queue delivery. The busy-turn tests use
one harmless controlled dynamic tool as a synchronization latch, not as a mock
of Mesh delivery. Evidence paths must be new; all owned processes are reaped.
