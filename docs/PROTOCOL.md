# Mesh protocol (v1, implementation in progress)

The Rust Hub implements a JSON-RPC-shaped control protocol over authenticated
WebSockets, plus an operator HTTP endpoint. This is independent of the native
Codex App Server JSON-RPC protocol carried inside `node.native` requests.

## Endpoints and authentication

The listener refuses any non-loopback bind address. Use verified SSH tunnels or
a TLS terminator with certificate verification. Control endpoints require
`Authorization: Bearer <token>`; tokens must be 32–256 bytes. The browser-only
`/v1/rpc` and enrollment-decision paths may instead use the opaque management
session cookie established by `/v1/web/session`. `/health` exposes only the service
name and protocol version, without cluster information.

| Endpoint | Role | Purpose |
| --- | --- | --- |
| `GET /v1/node` (WebSocket) | Node | Outbound Node connection, calls, events, replies |
| `GET /v1/client` (WebSocket) | Operator client | Control calls and cluster/native event subscription |
| `POST /v1/rpc` | Operator client | One control request and response; browser session cookie accepted |
| `POST /v1/auth/login` | Account username/password | Establish a seven-day opaque HttpOnly account session |
| `POST /v1/web/session` | Operator client | Exchange a compatible bearer Token for the same account-bound cookie |
| `GET /v1/web/session` | Browser session | Check whether the current cookie is valid |
| `DELETE /v1/web/session` | Browser session | Remove the server session and expire its cookie |
| `POST /v1/account/password` | Browser session | Change own password and revoke existing account sessions |
| `GET/POST /v1/admin/accounts` | Administrator session | List/create accounts without exposing other Mesh data |
| `POST /v1/admin/accounts/{id}/password` | Administrator session | Reset an account password and revoke its sessions |
| `POST /v1/admin/accounts/{id}/disabled` | Administrator session | Disable/enable an account and fence its existing connections |
| `GET /v1/app?node_id=<UUID-or-unique-name>&global=true` (WebSocket) | Operator client | Native App Server router; omit `global=true` for a selected-Node view |

Credentials are provisioned in a private file (mode 0600), not enrolled through
an unauthenticated network API. The Hub stores SHA-256 token digests, never Codex
authentication. Example structure uses placeholders, not usable credentials:

```json
{"credentials":[
  {"account_id":"<account UUID>","token_sha256":"<64 lowercase hex characters>","role":"node","node_id":"<persistent UUID>","name":"ascend"},
  {"account_id":"<same account UUID>","token_sha256":"<different digest>","role":"client","name":"operator","operations":["mesh.list_nodes","mesh.list_agents"]}
]}
```

`operations` is optional. When present it is an exact method allowlist. When
absent, the credential has the MVP operations permitted to its role. Node role
cannot invoke operator-only raw native control or pretend to be a different Node.
Operator role cannot send messages under an arbitrary Agent's identity.
For native `mesh/control`, the client needs `mesh.native` plus the matching
Mesh operation grant (`mesh_send_message` maps to `mesh.send_message`,
`mesh_create_agent` to `mesh.create_agent`, and reads to their dotted methods).
`mesh_join` maps to `mesh.join_agent`; `mesh_leave` to `mesh.leave`. Remote diff
is a read-only native operation covered by `mesh.native`. Unknown operations
are rejected before forwarding or claiming a controller.

Requests have `{ "id": ..., "method": "mesh.*", "params": {...} }`.
Responses have the same `id` and either `result` or
`error: { "code": -32000, "message": ... }`. Notifications omit `id` and do not
receive replies. Routed Node calls use globally unique `hub:<UUID>` correlation
IDs, independent of each frontend's request IDs.

## Node lifecycle and identity

After opening `/v1/node`, a Node calls `mesh.hello` with `protocol_version: 1`,
`node_name`, `hostname`, `home_dir`, and `capabilities`. The Hub derives the Node
ID from the credential and uses the validated setup `node_name` as the display
name, keeping internal credential labels out of the UI. It returns negotiated protocol version, connection
generation, capability names, and heartbeat interval (10 seconds).
`mesh.heartbeat` updates last-seen using the Hub clock. Message expiry checks on
Nodes still use their local clock, so tight TTLs require attention to clock skew;
this is separate from heartbeat/offline detection.

Each authenticated connection increments the Node's durable generation. New
connections fence the previous generation; stale responses cannot complete routed
requests and stale disconnect cleanup cannot mark the newer connection offline.
Heartbeat expiry is 35 seconds, scanned every two seconds. Hub restart marks all
Nodes offline until reconnect. This never rewrites the native task state.

`mesh.upsert_agent` accepts `{agent: {...}}` from the owning Node only. Required
fields are `session_id` (native UUID), `name` (possibly empty when native Codex
has no task name), and absolute native `cwd`.
Additional metadata includes model, reasoning effort, native status, creation
provenance and capability tags. Registration is explicit, not a historical scan.
A native ID already owned by another Node is rejected. Returned metadata includes
a monotonic `version`, Hub timestamps, membership, Node connectivity, home and
display name. `mesh.leave` changes membership without stopping or deleting Codex.
Task-state notifications set `state_only=true`: they update existing joined
members only and cannot enroll a new thread or resurrect left/archived membership.

## Discovery and model tools

| Method | Principal parameters / result |
| --- | --- |
| `mesh.list_nodes` | Array of persistent IDs, names, capabilities, connectivity, last seen |
| `mesh.list_agents` | Optional `search`, `offset`, `limit` (1–500), `include_left`; result `agents,total,offset` |
| `mesh.delete_agent` | Operator-only exact `session_id`; owning Node must acknowledge local leave, then Hub membership becomes `left` |
| `mesh.delete_node` | Operator-only exact `node_id`; revoke grant and live connection, remove its Hub enrollment/message/Agent/Node records |
| `mesh.get_agent` | `target_session_id`: exact ID, unique name, or unique ID prefix (at least 8 characters); legacy operator `session_id` also accepted |
| `mesh.whoami` | Node supplies trusted callback `session_id`; returns owning native Agent metadata |
| `mesh.get_status` | Protocol version, Nodes, Agent count |
| `mesh.create_agent` | `session_id` for Node caller, `node_id`, `cwd`, `name`, `request_id`, optional initial task/model/configuration |
| `mesh.rename_agent` | `session_id` for Node caller, `target_session_id`, `name`, optional `expected_version` |
| `mesh.join_agent` | Operator-only `node_id`, `session_id`; routes safe explicit join to destination |

Model callbacks must obtain `session_id` from the native `item/tool/call` event,
never a model-supplied argument. Hub verifies that the asserted session is a
joined Agent owned by the authenticated Node. A compromised trusted Node remains
capable of asserting its own registered sessions; the Hub cannot independently
attest a model invocation. It cannot assert another Node's sessions.

Create requests are durably keyed by authenticated actor and `request_id` and
reject changed parameters. Completed results are replayed without new creation.
An ambiguous timeout retains a pending record and retries the *same destination
idempotency key* for Node reconciliation. Destination journaling is required;
Hub idempotency alone does not prove exactly-once native creation. Creates are
limited to 20 per authenticated actor per hour. The Hub bounds creation ancestry
using canonical stored `created_by`; the creator remains a peer, not a master.
Renames check the optional Hub metadata version and compare the expected native
name at the destination under its mutation gate before calling native
`thread/name/set`. A native `/rename` notification updates metadata in the reverse
direction. Hub never reports native rename success from a database-only edit.

`mesh.join_agent` joins an explicitly selected thread in the Node's shared native
App Server/catalog. A thread created through native RPC can remain unjoined, then
join with the same ID, name, cwd and native history. Known saved threads resume by
their original ID after the project App Server restarts.

Alternatively, Node configuration may explicitly supply `app_server_endpoint`
and, for network endpoints, `app_server_token_file`. The Node attaches to that
existing App Server rather than starting another controller process. Private
Unix sockets verify filesystem ownership/permissions and peer UID; network
endpoints require a private bearer credential, loopback for ws, or verified wss.
An unknown ID may join only if `thread/loaded/list` from that same server proves
it is already loaded and its real cwd passes the destination allowlist. An
untracked saved thread must first be explicitly restored through its known owning
server, then joined; a readable history file or UUID is insufficient ownership
evidence. Attachment/drop does not stop the external server.

Loaded-session metadata joining does not copy histories or invent IDs. The pinned
native extension additionally supports explicit existing-session tools: run the
owning patched App Server with `--mesh-tools`, and set
`enable_existing_session_tools: true` on the attaching Node. The backend advertises
`existing_session_mesh_tools` only under that host opt-in. The Node then calls
the experimental `thread/mesh/join {threadId}` on the same loaded actor. This RPC
takes no arbitrary tools, instructions or permission overrides. First attachment
requires an idle thread; an already attached catalog can rebind its owner while
the original turn is pending without replaying the turn.

The backend merges its fixed `mesh` namespace into the existing dynamic tool
catalog and appends only the fixed Mesh collaboration policy as retained host
context. Original tools, prior history, original developer instructions, native
ID/name/cwd and approval/sandbox settings stay intact. One native connection owns
reserved Mesh callbacks for that thread; another connection cannot answer or claim
them concurrently. On owner disconnect, a later explicit same-thread rebind
receives pending Mesh callbacks while non-Mesh callbacks keep their native routing.
Model tool identification still comes from native callback `threadId`.

Existing tools are an explicit opt-in; metadata-only joins remain available on
stock servers. Saved sessions must still be restored by their known owning native
server before first join. Pinned local storage also uses native writer locks within
the same Codex home; tests verify that a second process refuses to resume an active
writer and that later same-ID restore succeeds after the real owner closes. This
does not prove compatibility with arbitrary versions, different Codex homes or
foreign storage. No default daemon or development session is attached implicitly.

## Durable messages

`mesh.send_message` parameters include trusted `session_id`,
`recipient_session_id`, optional `message_id`, `correlation_id`, `reply_to`,
`content`, `message_type`, `delivery_mode`, `ttl_seconds`, and `delegation_depth`.
The Hub derives `sender_session_id`; an inconsistent explicit override is rejected.
Supported message types are `message`, `request`, `reply`, `result`, `progress`,
and `error`. The wire and model tools accept `notify` and `enqueue`. `steer` is
reserved and rejected until the native protocol can accept attributed peer input
for one exact active turn without changing its approval state.

The persisted envelope contains ID, correlation, sender, recipient, type,
reply target, content, delivery mode, depth and Hub-created `created_at` and
`expires_at`. TTL defaults to one hour and is bounded to 1–86400 seconds.
Content is at most 64 KiB. Delegation depth is at most four. There are at most
60 new messages per sender per minute and 1000 unexpired pending messages per
recipient. A duplicate message ID with the same payload returns the original;
changed sender, recipient, content, type, or mode is rejected.

SQLite assigns a global sequence. The inbox returns each recipient's messages
in sequence order and supports `after_sequence`, `limit` (1–100), and
`include_processed`. Expired messages are excluded. Hub retries
`node.deliver {message}` every two seconds until the destination acknowledges
durable receipt. Delivery adds the authoritative SQLite `sequence` to the
envelope. The Node journals each notification synchronously in WebSocket order,
deduplicates IDs and persists the sequence before its concurrent control/wake
tasks can observe it. Sequence is transport metadata rather than part of the
immutable message body.

| Stage | Meaning |
| --- | --- |
| `hub_received` | Hub committed the message to SQLite |
| `node_received` | Destination explicitly acknowledged durable local receipt |
| `processed` | Destination Agent processing explicitly acknowledged |

`mesh.ack_message {session_id,message_id,stage}` requires recipient ownership.
Acknowledgments are monotonic; late network receipt cannot undo `processed`.
Neither receipt stage proves task completion. `mesh.get_messages` returns inbox
data. The model-callable `mesh_wait` polls its inbox for at most 30 seconds;
the transport-level `mesh.wait` is currently an immediate inbox read.

The Node has one wake worker and a per-thread gate shared with native TUI turn
control. Only an explicitly opted-in Node's `enqueue` + `request` messages may
start automatic inference. It selects requests by persisted recipient sequence,
checks TTL and a persisted lifetime wake budget (default four), and consults
native `thread/read` / original-ID resume to prove the thread is idle. Active,
approval-blocked or user-input-blocked threads keep their queued messages.
Notifications, replies, results, progress and errors do not auto-wake.

Before native `turn/start`, the Node commits `dispatching` and counts the wake.
After a confirmed response it records `started` with the actual native turn ID.
Only a matching successful `turn/completed` changes the delivery to `processed`.
Interrupted/failed turns are recorded separately and are not retried automatically.
An RPC timeout/crash with an uncertain dispatch intentionally blocks subsequent
automatic requests for that recipient until reconciliation; the implementation
does not claim exactly-once native execution or silently replay ambiguous work.
Reading an inbox is not processing: tool reads are associated with the trusted
native callback turn ID, and acknowledge processing only when that turn completes.
Pending processing ACKs survive Hub disconnect and flush after reconnect.

Task status (`working`, `waiting_for_approval`, `waiting_for_input`, `idle`,
`interrupted`, `inactive`, `error`) and last native turn outcome are recorded
separately from membership and Node connectivity. Native metadata snapshots
reflect live status/model/effort updates without hydrated conversation history.

Compatibility gate discovered during real testing: a name-only native
`toolOutput` can fail over an HTTP Responses backend because `call_id` is required.
A pre-injected complete call/output pair followed by an empty wake completed on
both stock versions, but the fresh model did not act on its nonce. Neither is a
verified fresh peer-delivery solution. The pinned `0002` native extension adds
optional `toolOutput.callId`, which must match exactly one preceding pending
function call with the same name/namespace and no existing output. The Node
injects a host inbox `function_call` (`mesh_get_messages`, empty arguments), then
supplies the authenticated envelope as the matching tool output atomically with
the wake. No peer data becomes a human, developer or system message.

Patched initialization advertises `meshCapabilities:["tool_output_call_id"]`;
absence fails closed for fresh peer tasks rather than silently downgrading. A
static Mesh collaboration policy must opt the session into handling peer inbox
requests within its existing local policies. That policy contains no message
task, nonce or peer content. Real fresh host-injection probes on both machines,
with HTTP forced at the provider and this static policy established before any
peer message, completed and understood the nonce while adding zero human
messages and persisting exactly one matching call/output. These are host
transport/behavior probes, **not** a substitute for model-to-model Test C.
The failed alternatives remain recorded; see TEST_REPORT.md for deployment and
acceptance evidence tied to each actual binary.

## Native transport, global listing and approvals

`mesh.native` is operator-only and wraps `{node_id|target_session_id, request}`.
Hub forwards it as `node.native {request}`. The request is the native
`{method,params}` or a native server request response `{id,result|error}`.
The Node returns the native method result. Native errors currently use the Hub
error envelope; preservation of the entire original error payload is not yet a
verified compatibility guarantee.

`mesh.node_event {event}` forwards native notifications or server requests from
the owning Node. Authenticated `/v1/client` subscribers receive the Node ID with
the event; their credential must permit `mesh.native` to receive native contents.
Selected `/v1/app` frontends receive events from the selected Node; global
frontends receive cluster native events.

With `global=true`, `thread/list` reads only joined native metadata snapshots
stored in the Hub, including offline Nodes. Snapshots have no hydrated turns.
The router adds `Thread.extra.mesh` containing `nodeId`, `nodeName`, `homeDir`,
`connectionStatus` and `isLocal`; `thread.cwd` and native IDs remain unchanged.
The native TUI patch formats remote display paths against the remote home and
keeps them out of local filesystem/Git operations. The list supports title/ID
search, a string cwd filter, created/updated sorting and bounded `mesh-v1:` live
offset cursors. It does not yet reproduce every native provider/source/archive/
project filter or provide a stable snapshot across concurrently changing pages.

Actual thread-scoped RPCs route using the registered native thread ID to its
owner. A frontend's active Node changes on resume/fork/turn start. Unscoped
filesystem, model, configuration and new-thread RPCs use that active Node rather
than falling back to the client's machine. The destination still validates
ownership, permissions and paths. Node `thread/list` also uses only its known
catalog plus explicit metadata reads; it never lists private local history and
then filters the result after exposure.

Native frontend request IDs remain local to that frontend; routed backend calls
have independent Hub and App Server correlation IDs. Server requests receive
fresh `mesh-approval:<UUID>` frontend IDs mapped to `(Node ID, native ID)`.
This prevents equal numeric request IDs on different Nodes from colliding.
Responses route back to that exact destination, reject a second answer and
translate `serverRequest/resolved` consistently. The Node retains raw pending
requests and re-emits them after Hub reconnect, frontend initialization, or a
relevant native read/resume. Mapping preserves duplicate pending request IDs
within a frontend; a reconnect gets new frontend IDs while retaining native IDs.

Controller leases are conservative and exclusive per Node. A selected frontend
leases one Node; a global frontend leases all currently known Nodes, including
offline entries, and can acquire a new destination on first routed use. A
competing native TUI attachment receives HTTP 409. Operator HTTP raw-native calls
are also rejected while a frontend owns that destination. Peer messaging/create/
rename APIs remain separately authorized operations and follow destination
mutation/queue rules. Per-thread multi-TUI access is not implemented. Frontend
disconnect releases its leases and subscriptions without stopping Node execution.

The retained authenticated loopback WebSocket bridge forwards native frames
unchanged to `/v1/app` and requires the client bearer token locally as well as
upstream. It supports native parsers that accept a host/port endpoint but reject
the Hub route's path/query. No CLI command currently starts this bridge.
`codex-mesh local` delegates directly to native Codex without contacting Hub.

Known limits requiring further evidence or work: complete native error payload
fidelity, durable streaming-event replay, generalized external-session adoption,
all native command/filter compatibility, artifact transfer, and large offline
inbox replay admission/stress behavior. Native status/history re-read and pending
approval replay are recovery mechanisms; they are not full historical event replay.
See TEST_REPORT.md for actual runtime/TUI acceptance rather than treating protocol
implementation as proof of every user-visible behavior.

## Bounds and persistence

Frames and HTTP bodies are limited to 512 KiB, WebSockets to 128 active
connections, requests to 32 concurrent per WebSocket, and routed requests to
256 cluster-wide. HTTP RPC allows 64 concurrent calls. Browser management sessions
are random 256-bit opaque IDs, expire after seven days, are limited to 1024 and
are not persisted across Hub restart. WebSockets allow 200 frames/second per
connection. Routed calls time out after 60 seconds with an
explicit ambiguous-outcome error. Agent registration is bounded to 1000 per Node.
Audit rows contain time, actor, operation and outcome, never bearer credentials
or message contents. SQLite WAL persists Nodes, explicit membership, messages,
create idempotency and audit. Native history stays on the executing Node.

## Ordinary Codex MCP ingress

`codex-mesh mcp --socket /absolute/private/node.sock` serves newline-delimited
stdio MCP initialize/ping/tools-list/tools-call. Tool calls require the native
`params._meta.threadId`. Arguments cannot override caller identity. The adapter
uses one same-user private Unix connection per operation; the local Node validates
native ownership and explicit joining before forwarding with its own credential.
Supported tools are join/leave/whoami/list-nodes/list-agents/get-status/get-messages
and send-message. Send defaults to request/enqueue and generates a message ID when
none is supplied. Stable caller IDs support idempotent retries.

Local requests are bounded to 1 MiB, 16 concurrent Node handlers and 40-second
handler deadlines; the adapter uses a 45-second operation timeout. Timeouts do
not imply a mutation failed. This socket is inside the trusted local OS user
boundary, not a public multi-tenant identity attestation service.

`stock_message_input` is a separate explicit host compatibility opt-in. Request
messages may use enqueue or steer with a service-generated header, retaining
native user-input role. The Hub permits steer only for a recipient advertising
this opt-in. Native queue IDs/client message IDs are journaled; exact matching
native history can reconcile completion after missed events. Uncertain native
mutations are not automatically re-enqueued. See STOCK_CODEX.md for limits.

## npm 0.2.0 host admission and diagnostics

`GET /v1/node/check` takes the private per-node bearer credential and returns
`{node_id,role:"node",version,protocol_version:1}`. It authenticates infrastructure
only, creates no native thread and enrolls no Agent. Client/operator tokens do
not pass this endpoint. `credentials issue` is a local Hub-host file operation;
it adds an atomic per-node or client grant and writes raw token only to a private
file. New HTTP/WS authentication reads updated grants without Hub restart.
Manual grant removal leaves existing authenticated connections in place until
disconnected. `mesh.delete_node` is the explicit hot-revocation path: it closes
the current Node connection and removes its grant and Hub records.

The private same-user Node socket additionally accepts `{op:"health"}` and
returns version, node ID, Hub connectivity and enrolled/active **counts**. It
never includes native histories, tokens or private unjoined thread identities.
This is an operator/readiness path, not an MCP model tool or enrollment bypass.

## Browser node admission (release 0.4.0, protocol remains 1)

The Hub enables this flow only with an explicit `--public-url` origin. All JSON
responses use `Cache-Control: no-store`; request bodies are limited to 4 KiB.

- `POST /v1/enrollment/start`: machine `node_name`, `hostname`, `token_sha256`,
  `claim_sha256`; returns fixed `request_id`, `node_id`, `user_code`,
  `verification_uri`, `expires_at`, `interval` (3 seconds). Same hash pair replays
  the original request to recover a lost response.
- `GET /v1/enrollment/{id}`: public machine metadata, code, status and expiry only.
- `POST /v1/enrollment/{id}/decision`: management bearer or the opaque web-session
  cookie with explicit `can_enroll_nodes`; body `decision` (`approve`/`deny`) and
  matching `user_code`.
- `POST /v1/enrollment/{id}/poll`, `/complete`, `/cancel`: independent claim bearer;
  never return plaintext credentials. Poll returns state, fixed node ID and expiry.

States: `pending`, internal `approving`, `approved`, `completed`, `denied`,
`cancelled`, `expired`. Only pending requests expire. Approval, completion and
same-state denial/cancellation are idempotent. Pending request lifetime is 600s;
old terminal records may be cleaned after 24h. No session identity or model input
is created by these interfaces. Client-generated node Token plaintext stays local;
Hub stores its hash in the existing credential document only after approval.


## Account scoping (0.6.0)

Every authenticated credential belongs to one account. Existing credential entries
without `account_id` are interpreted only as the compatible `legacy`/`owner`
account. New entries should carry the account UUID explicitly. The Hub checks the
account is enabled on authentication and before dispatched operations.

All Mesh lookups, writes, idempotency keys, routes and events are scoped by that
account. Node and native Thread UUIDs may be repeated by different accounts without
collision; message and create idempotency keys likewise include the account. A
foreign account's identifiers return the same rejection whether or not an object
exists. Account administrators manage users through the dedicated account API, not
through peer Mesh methods, and receive no global cross-account Mesh view.

Password login accepts only a bounded JSON `{username,password}` body. Login errors
are generic and rate-limited. Web sessions are opaque and account-bound. Activation
metadata/decision requires a session or compatible client credential; first
approval binds the enrollment to that account. CLI poll/complete/cancel still use
the independent claim secret and do not accept a browser password. The Mesh
protocol version remains 1. Clients starting at 0.7.0 admit Hub releases with the same major
version and protocol, including all 0.x minor/patch releases; release equality is
not required. This compatibility rule applies to setup, browser grant validation
and doctor, including management-only installations. Local binary/Skill/Node
release checks remain exact. The older 0.6.0 client predates this policy change.


## Invitation registration

`POST /v1/invitations` requires any enabled account session and returns a random
64-hex invitation code plus its 24-hour expiry. The Hub stores only its SHA-256
digest and shows the plaintext once. `GET /v1/invitations` lists only the caller's
IDs/status/expiry/invitee name, never code digests. `POST
/v1/invitations/{id}/revoke` works only for the caller's unused, unrevoked invite.

`POST /v1/auth/register` accepts `{invitation_code,username,password}` and creates
only a non-admin account. An immediate SQLite transaction rechecks that the code
is unknown, unused, unexpired and unrevoked, creates the account and marks it used.
Concurrent registrations therefore have one winner; duplicate usernames or other
account-creation failures roll back redemption. The initial `owner` is created
manually and invitations cannot grant administrator privileges or alter an existing
account. The same login rate limits and same-origin requirements apply.
