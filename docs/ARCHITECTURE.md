# Architecture

Status: runnable tested core MVP; remaining requirements are tracked in REQUIREMENTS_AUDIT.md.

Codex Mesh adds a Rust transport and persistence layer around the official Codex
App Server. Native Codex owns thread IDs, histories, task names, models, approvals
and execution. The separate `codex-mesh` executable never replaces `codex`.

Hub runs on ali, without Codex. Nodes initiate authenticated WebSocket connections
over verified TLS or SSH. Hub stores cluster metadata, durable inboxes, routing,
deduplication and audit records in SQLite. Each Node has a persistent UUID distinct
from its display name. Each native thread is registered explicitly and bound to
its Node credential. Nodes use one project-owned shared App Server, not one per
thread. Independent live servers require explicit endpoint attachment or an idle,
operator-confirmed ownership handoff; never concurrent control.

The native TUI connects to an App Server compatible router. Native request IDs
must be mapped per client and per destination, and server approval requests routed
back to the owning client. Events retain native thread IDs. Execution and file
operations stay on the destination. Host-prefixed display paths must never become
execution paths. Global command-center integration is an explicit acceptance gate.

New Mesh threads receive native dynamic tools at creation. Existing loaded
threads can opt into the pinned additive Mesh namespace through
`thread/mesh/join`; the original native actor, ID, history and permissions remain
in place. Tool callbacks provide threadId from the trusted App Server channel.
Neither model arguments nor client-supplied sender IDs establish identity.
Independent running servers require explicit endpoint ownership; they cannot be
arbitrarily taken over. See UPSTREAM_ANALYSIS.md for the verified attachment scope.

Membership, transport connectivity and native task state are independent. Hub
receipt, Node receipt and Agent processing are distinct delivery stages. SQLite
inboxes use unique message IDs and per-recipient ordered handling. Only explicit
request messages with opt-in auto wake may start inference; acknowledgments,
results and notifications do not start loops. Busy/approval-blocked Agents queue
messages. Restart recovery must consult durable native state before replaying a
turn; uncertain outcomes require reconciliation rather than duplicate execution.

MVP security boundary: trusted operators and separately authenticated peer Nodes.
Remote creates are bounded and restricted to canonical destination directories;
no permission mutation or deletion by Agent tools. Credentials reside in mode-0600
runtime files and are never logged or copied from Codex authentication storage.

## Stock Codex MCP compatibility

A separately configured Node can attach to an ordinary native daemon and expose a
private same-user Unix socket to the stdio MCP adapter. Codex adds threadId to MCP
call metadata; the adapter passes this identity over the protected local socket,
and Node verifies native ownership and explicit enrollment. No Hub operator token
is exposed to model calls. This is a trusted-local-user boundary, not cryptographic
attestation against arbitrary processes running as that same user.

Host opt-in `stock_message_input` enables labelled peer requests through native
user-input queue/steer machinery. Header fields are generated from the authenticated
Hub envelope. This intentionally differs from patched correlated tool-output
injection: native user-input role remains visible, and the text header supplies
provenance rather than a new native authority level. Enqueue uses atomic idle-only
queue start; steer uses an expected active Turn ID. Default callbacks and result
notifications cannot trigger a wake loop. See STOCK_CODEX.md for scope and limits.

## Product entry points

The repository exposes three user surfaces: the authenticated Hub service, an
ordinary Codex MCP adapter plus discoverable `codex-mesh` Skill, and the standalone
`codex-mesh agents` read-only cluster overview (optional native TUI management).
The per-host Node is client infrastructure joining the owning native daemon to
the Hub; it is not a separate Agent identity or scheduler. Overview needs only a
client credential, follows list pagination, and does not launch Codex or inspect
private histories. See PRODUCTS.md for provisioning and daily commands.
