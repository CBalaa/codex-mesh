# Architecture

Status: implementation in progress; this document describes the intended contract.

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

Dynamic tools are injected at native thread creation. Tool callbacks provide
threadId from the trusted App Server channel. Neither model arguments nor client
supplied sender IDs establish identity. Existing threads need a verified upstream
tool attachment mechanism; absence of one is a documented limitation, not a reason
to replace their IDs or permissions.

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
