# Security model

Status: MVP under development. This document describes current source behavior
and explicit remaining boundaries. See docs/TEST_REPORT.md for measured runtime,
model and native TUI evidence; source implementation is not acceptance evidence.

## Trust boundaries

Hub is infrastructure, not a privileged shell runner or an inference service.
It does not need Codex, model credentials or access to Node files. Native Codex
owns authentication, models, sandbox policy, approvals and private histories on
each Node. Only explicitly joined sessions are advertised. A session UUID is a
resource address, never a bearer secret or proof of identity.

The Node manages one project-owned shared App Server or attaches to one explicitly
configured existing endpoint. Unix attachment validates private directory/socket
ownership and kernel peer UID; network attachment requires a private bearer token
and loopback ws or verified wss. Connection setup/drop never spawns or kills that
external server. It can explicitly join a thread proven loaded by that same server
and resume its known saved catalog IDs. Unknown saved threads first require an
explicit native restore through their owning server. It never scans private
histories or attaches the default user daemon/development session implicitly.
Pinned native local storage has an exclusive per-thread writer lock within one
Codex home; a separate project process was rejected when it tried to restore the
actual native ID still held by its owner. This does not imply support for cross-home
or cross-version ownership migration. Never intentionally start a second controller
for a thread already held elsewhere. Node state also has an exclusive process lock.

Metadata joining is distinct from model integration. The patched native host
must opt in with `--mesh-tools` and the Node with `enable_existing_session_tools`.
First `thread/mesh/join` changes only the fixed `mesh` tool namespace and an
additive, retained static host policy. Request parameters cannot supply arbitrary
tool schemas or instruction strings. Native identity, prior history, original tool
catalog, developer instructions and permissions are preserved. Attachment requires
the selected original actor to be loaded and idle; reconnect of a currently owned
catalog may rebind without touching running work. The default remains metadata-only.

Reserved `mesh` callbacks are sent only to the explicitly claiming native
connection; other subscribers cannot answer them or displace a connected owner.
An owner disconnect releases the claim; the next authorized explicit rebind can
answer an existing pending callback without replaying the model turn. Non-Mesh
tool callbacks keep their original native routing. Native endpoint credentials
are already trusted operator authority over that App Server, so operators must
not share a `--mesh-tools` endpoint with untrusted local/native clients.

Nodes have separately provisioned credentials bound to persistent Node UUIDs.
An authenticated Node may register and assert native sessions only under that
Node. Duplicate session IDs cannot migrate ownership through metadata updates.
Model tool identity is obtained from native App Server callback threadId, not
model arguments. A compromised Node can act for sessions it owns; independent
cryptographic model-invocation attestation is outside this MVP trust model.

Operators have separate client credentials. An optional per-credential exact
operation allowlist can restrict discovery/control. Node credentials cannot
invoke raw native operator control; clients cannot spoof an Agent message sender.
Discovery-only client subscriptions do not receive native event contents.
Native `mesh/control` also requires the grant for the inner operation, such as
`mesh.send_message` or `mesh.create_agent`; `mesh.native` alone does not authorize
these shortcuts. Unknown operations are rejected before forwarding.
Deletion and permission escalation are not exposed as peer operations. Web
Agent/Node deletion requires a client credential whose exact operation ACL allows
the deletion method. Agent deletion first updates the owning Node's durable local
membership and never invokes native thread deletion. Node deletion affects only
its grant and Hub metadata/Mesh messages, preserves other credentials and native
histories, and serializes with browser enrollment finalization so a deleted Node
cannot be recreated by an in-flight approval.

## Transport and credentials

The plaintext Hub rejects non-loopback binds. Cross-machine testing uses SSH
tunnels authenticated through existing host configuration. Public deployment
requires TLS with certificate verification; never disable verification or expose
unencrypted control on TCP9010. The project does not change firewall or SSH policy.
The unauthenticated health route contains no cluster metadata.

Hub credentials contain SHA-256 token digests in a private mode-0600 file. Node
bearer tokens are independent random secrets, loaded from private runtime files.
Never put tokens in CLI arguments, Git, screenshots or logs. Never open, copy or
upload Codex authentication files. New authentication reloads the private grant
file. Manual grant removal does not disconnect an existing connection; the
operator-only `mesh.delete_node` action removes the grant, explicitly closes the
Node connection and fences subsequent operations.

The local native transport bridge listens only on a random loopback port and
requires bearer authentication before connecting upstream. It exists because
native `--remote` rejects the Hub URL's path/query; it relays native JSON frames
without implementing a new chat UI. The `local` CLI path never contacts Hub.

## Authorization and execution

Destination Nodes derive project roots from explicitly joined native sessions,
not setup-supplied directory lists. A join verifies the owning native thread and
pins its canonical cwd locally; leaving/archiving removes that session's scope.
Existing saved membership without a scope is restored only from those known
native IDs, without reading turns or enumerating private sessions. Missing or
invalid cwd fails closed. Setup never defaults access to home, cwd or `/`.
Requested cwd, runtime roots and native filesystem paths must stay under a
currently joined canonical project root; traversal/symlink escapes and replacement
of a pinned root by a different symlink target are rejected. A new Node has no
remote file/create access until an ordinary native session explicitly joins.
Raw native filesystem access is currently limited to read-file, read-directory
and metadata; writes, removal, copy and watching are disabled. This does not yet
claim descriptor-based protection against concurrent hostile path replacement.

The same policy validator covers native starts, resumes, forks, turns and settings:
unrestricted/external sandboxes, named permission overrides, extra network access,
custom configuration keys and remote approval-reviewer changes are rejected.
Writable/runtime roots remain allowlisted. New threads default to read-only and
on-request approval; operators can explicitly request the permitted workspace-write
policy. Allowed configuration overrides currently contain only reasoning effort
and verbosity. Native model availability still comes from the destination's own
configuration/catalog; a separate administrator model allowlist is not implemented.
Agent creation is bounded by Node session capacity and Hub creation budgets.

One attached native controller is admitted per Node. Selected frontends lease one
destination; global frontends lease all known destinations, including offline Nodes.
Competing native TUI attachments receive 409. Raw native HTTP/control requests
cannot bypass an attached frontend's lease. Discovery and separately authorized
peer message/create/rename operations remain available under their own rules.
This conservative policy does not offer concurrent per-thread native TUI access.

Native server requests are forwarded for user decisions, never automatically
accepted by Hub. Each frontend maps `(Node ID, native request ID)` to a unique
approval ID; responses cannot be answered twice or accidentally routed to another
Node with the same numeric ID. Pending native requests are retained in Node memory
and replayed after Hub/frontend reconnect or relevant resume/read. Answered/resolved
IDs are removed. This is pending-decision recovery, not durable replay of every
streaming event or survival of a native App Server process crash. Authentication
refresh requests requiring credentials are rejected as local destination work,
not passed through the Hub for centralized authentication. Peer tools never receive
a generic raw-native or remote-shell endpoint.

Peer messages retain a real sender ID and message type. They are injected as
native tool output under an explicit Mesh namespace with the authenticated
envelope; they are not promoted to developer/system instructions or silently
relabeled as a human. `notify` does not start inference. Enqueued requests may
wake only under explicit bounded Node policy. Results, ACKs and status events
do not start automatic reciprocal turns.

HTTP backends require a valid function-call correlation ID. The pinned native
extension admits a referenced tool output only for one matching pending function
call and rejects duplicate completion, mismatched names/namespaces and unknown
IDs. Support is explicitly advertised as `tool_output_call_id` during native
initialization; stock servers that omit it must not silently receive the extended
payload. Opted-in new sessions also receive a static collaboration policy before
any peer message: handle authenticated peer inbox requests within existing local
policies and never override higher-priority instructions or approvals. The policy
is fixed host behavior and contains no peer task content. An eventual existing-
session attachment must preserve its original developer instructions rather than
replace them with this policy. Actual host-injection probes are reported
separately from genuine model-to-model acceptance.

Automatic peer wakes hold the same per-thread gate as native turn control and
consult actual native state before starting. A queued message cannot steer a
working thread or bypass a pending approval. The `steer` wire mode is reserved;
current tools expose enqueue/notify and the Node does not automatically inject
peer input into an active turn.

## Availability and replay controls

Hub implements frame/body limits, connection/concurrency limits, WebSocket
frame-rate bounds, bounded inboxes, message TTL, per-sender message rates and
per-actor create budgets. Creation ancestry is bounded using stored creator
metadata, which does not confer a master role. Connection generations fence
stale Node responses and prevent old disconnect cleanup from marking a newer
connection offline. Message IDs and native create request IDs are durable
idempotency keys. Receipt and processing are separate states.

The Node commits automatic dispatch before sending native input, counts it against
a persisted lifetime per-Agent wake budget, and links a confirmed response to the
real turn ID. Receipt ACKs mean durable local storage. Processing ACKs require
a matching completed native turn, including inbox data read by tools in that turn.
Interrupted/failed turns remain distinct. Uncertain dispatches deliberately block
further automatic requests for that recipient until explicit reconciliation; this
trades unattended availability for avoiding duplicated native execution. There is
no exactly-once execution claim. Expired, notify, result, reply, progress and error
messages never consume an automatic inference turn by themselves. A network
timeout is not proof that no session or turn exists.

Global lists use only explicitly joined cached native metadata, with hydrated
turns removed. Host/home/connectivity are separate display metadata under
`Thread.extra.mesh`; real IDs and cwd paths are unchanged. Remote paths are
formatted against the remote home and do not become local executable paths.
Actual thread RPCs route to the owning Node; threadless FS/model/config operations
use the frontend's active Node. Full native compatibility and concurrent switching
still require real terminal acceptance tests, not only JSON-RPC unit tests.

SQLite audit records operation and outcome, not message bodies or tokens. Runtime
databases are private state, excluded from Git. Operational retention/backup,
credential rotation automation, fine-grained per-thread multi-client leases,
complete event replay, large offline replay/load admission and robust TLS
termination remain work or verification gaps. Local Node expiry checks are still
clock-sensitive even though Hub heartbeat timestamps are authoritative. Do not
infer production hardening or completed acceptance from a successful local test.

## Explicit stock-input compatibility

The ordinary-Codex MCP path uses a private owned Unix socket, same-UID checks,
bounded requests and per-thread native ownership verification. Model arguments
cannot supply sender identity. As with native operator endpoints, an arbitrary
process already running as the same OS user is inside the local trust boundary.
The opt-in `stock_message_input` deliberately permits labelled peer content in
native user-input queue/steer calls. A generated header is display provenance,
not a sandbox boundary or an unforgeable instruction role. Existing sandbox and
approval settings are not modified; peer text is not permission to change them.
Stock steering is accepted only for recipients explicitly advertising this opt-in.
Default patched tool-output delivery continues to reject peer steer requests.

## Browser node authorization

A legacy `client` Token requires explicit `can_enroll_nodes: true` to approve a
machine. Use `credentials allow-node-enrollment --credentials PATH --name
web-manager` to enable this right without rotating/creating that Token. A
password-authenticated account can approve into its own Mesh. Both paths bind the
resulting Node credential to the authenticated account; neither permits a
cross-account approval.
An enrollment URL is not a credential: it cannot approve, cancel or claim the
request. The separate random claim secret stays in a private local resumable file.

CLI-generated Node Token plaintext never enters the enrollment request or Hub
storage. The usual authenticated `/v1/node/check` sends it in the Authorization
header after approval. Password login uses a bounded same-origin JSON request;
compatible Token login sends that Token once in an Authorization header. Hub
returns an opaque random seven-day account session cookie with HttpOnly and
SameSite=Strict (Secure for an HTTPS public URL); neither cookie nor browser
storage contains the password or original Token. Sessions are bounded, held only
in Hub memory, revalidate account status/authentication version and any current
management grant on every use, and are removed by logout, account changes or Hub
restart. Authorization URLs contain neither password, Token nor claim secret.
Verify the confirmation code and machine information against your own terminal;
self-reported hostnames are not machine attestation. Request IDs are random,
short-lived requests are bounded/rate-limited, and metadata is intentionally
limited. Do not configure access logs to capture Authorization or request bodies.

This does not change sandbox/approval, enrolled native identities or Hub's role.
Setup still does not join any Codex session. Node credentials remain independent
per machine, and HTTP plaintext remains restricted to loopback. Global rate
windows reset on Hub restart and are not a distributed anti-abuse service.


## Multi-account authentication and isolation

Release 0.6.0 treats the account as a mandatory Hub authorization boundary.
Passwords are checked with Argon2id, never stored in plaintext, and password work
is bounded to two blocking tasks. Unknown and disabled accounts use the same login
failure response and a dummy hash path. Login endpoints apply source/account rate
limits; proxy addresses are trusted only from loopback. Account/password mutations
and cookie-authenticated RPC/enrollment writes enforce same-origin requests.

Users have independent UUIDs and enabled/disabled/authentication-version state.
Opaque memory-only web sessions are bound to both. Password changes and resets
invalidate sessions; disabling also closes existing Node, client and native
connections. The last enabled administrator cannot be disabled. Administrators
can manage accounts but have no cross-account Mesh read or routing privilege.

Credentials, Nodes, Agents, messages, create requests and enrollment grants carry
`account_id`. Database foreign keys and idempotency constraints are composite, so
one account cannot claim or invalidate another account's identifiers. All event
subscribers filter by account before sending. Pending native calls, controller
leases and response correlation use composite account/Node keys. Migration keeps
all existing data and Tokens under the enabled `owner` account; invalid legacy
relationships roll back the schema/data migration.

The login page uses a vendored, fixed-version Pico CSS template with no external
assets or analytics. Passwords and Tokens are cleared from form fields and are
never persisted to browser storage. Cookies remain HttpOnly and SameSite=Strict;
HTTPS uses Secure. There is no JWT, unrestricted public registration, email/social
flow or cross-account administration API. Invitation-only registration is
available as described below.


## Invitation registration boundary

Invitation codes are bearer secrets until first use, so only SHA-256 digests are
stored. Plaintext is returned once to an authenticated inviter; subsequent lists
show only status, expiry and invitee name. Each account sees and revokes only its
own invitations. Codes are single-use, expire after 24 hours and have per-account
and global active limits.

Registration is rate-limited and same-origin checked. The immediate transaction
serializes redemption, account creation and code consumption, preventing concurrent
reuse. A failed username/account insert rolls back redemption. Invited users are
always non-admin and enter their own new tenant; there is no invitation path to
`owner`, another existing account or administrator privileges.
