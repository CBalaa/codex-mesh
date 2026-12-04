# Security model

Status: MVP under development. Implemented controls and acceptance evidence must
be distinguished; see docs/TEST_REPORT.md for actual test results.

## Trust boundaries

Hub is infrastructure, not a privileged shell runner or an inference service.
It does not need Codex, model credentials or access to Node files. Native Codex
owns authentication, models, sandbox policy, approvals and private histories on
each Node. Only explicitly joined sessions are advertised. A session UUID is a
resource address, never a bearer secret or proof of identity.

Nodes have separately provisioned credentials bound to persistent Node UUIDs.
An authenticated Node may register and assert native sessions only under that
Node. Duplicate session IDs cannot migrate ownership through metadata updates.
Model tool identity is obtained from native App Server callback threadId, not
model arguments. A compromised Node can act for sessions it owns; independent
cryptographic model-invocation attestation is outside this MVP trust model.

Operators have separate client credentials. An optional per-credential exact
operation allowlist can restrict discovery/control. Node credentials cannot
invoke raw native operator control; clients cannot spoof an Agent message sender.
Deletion and permission escalation are not exposed as peer operations.

## Transport and credentials

The plaintext Hub rejects non-loopback binds. Cross-machine testing uses SSH
tunnels authenticated through existing host configuration. Public deployment
requires TLS with certificate verification; never disable verification or expose
unencrypted control on TCP9010. The project does not change firewall or SSH policy.
The unauthenticated health route contains no cluster metadata.

Hub credentials contain SHA-256 token digests in a private mode-0600 file. Node
bearer tokens are independent random secrets, loaded from private runtime files.
Never put tokens in CLI arguments, Git, screenshots or logs. Never open, copy or
upload Codex authentication files. Revocation currently requires updating the
Hub credential file and restarting the project-owned Hub; hot reload is unimplemented.

## Authorization and execution

Destination Nodes must canonicalize configured workspace roots and requested
paths, reject traversal and symbolic-link escape, enforce model/resource limits,
and preserve native permission and approval policies. Approval requests are not
equivalent to inbox work: a peer message must not approve or bypass a pending
human decision. Hub routing success is not evidence that these destination checks
have run; explicit destination tests are required.

For the early native bridge, one attached controller is admitted per Node.
Competing native TUI attachments receive 409. This conservative limit avoids
conflicting approval responses while per-thread/client ownership and replay are
being implemented. Native server callbacks are transported as requests, not
silently accepted by Hub. Peer tools never receive a generic remote shell tool.

Peer messages retain a real sender ID and message type. They must be rendered or
injected as peer-origin content, never promoted to developer/system instructions
or silently relabeled as a human. `notify` must not start inference. Enqueued
requests may auto-wake only under explicit bounded Node policy. Busy or
approval-blocked sessions queue by default. Results, ACKs and status events do
not trigger unbounded reciprocal turns.

## Availability and replay controls

Hub implements frame/body limits, connection/concurrency limits, WebSocket
frame-rate bounds, bounded inboxes, message TTL, per-sender message rates and
per-actor create budgets. Connection generations fence stale Node responses and
prevent old disconnect cleanup from marking a new connection offline. Message
IDs and native create request IDs are durable idempotency keys. Receipt and
processing are separate states. After uncertain native execution, reconciliation
must precede replay; a network timeout is not proof that no session/turn exists.

SQLite audit records operation and outcome, not message bodies or tokens. Runtime
databases are private state, excluded from Git. Operational retention/backup,
credential rotation automation, complete per-thread controller leases and robust
TLS termination are still deployment work; do not infer production hardening
from a successful local integration test.
