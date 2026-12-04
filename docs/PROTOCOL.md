# Mesh protocol (v1, implementation in progress)

The Rust Hub implements a JSON-RPC-shaped control protocol over authenticated
WebSockets, plus an operator HTTP endpoint. This is independent of the native
Codex App Server JSON-RPC protocol carried inside `node.native` requests.

## Endpoints and authentication

The listener refuses any non-loopback bind address. Use verified SSH tunnels or
a TLS terminator with certificate verification. Every control endpoint requires
`Authorization: Bearer <token>`; tokens must be 32–256 bytes. `/health` exposes
only the service name and protocol version, without cluster information.

| Endpoint | Role | Purpose |
| --- | --- | --- |
| `GET /v1/node` (WebSocket) | Node | Outbound Node connection, calls, events, replies |
| `GET /v1/client` (WebSocket) | Operator client | Control calls and cluster/native event subscription |
| `POST /v1/rpc` | Operator client | One control request and response |
| `GET /v1/app?node_id=<UUID-or-unique-name>&global=true` (WebSocket) | Operator client | Native App Server router; omit `global=true` for a selected-Node view |

Credentials are provisioned in a private file (mode 0600), not enrolled through
an unauthenticated network API. The Hub stores SHA-256 token digests, never Codex
authentication. Example structure uses placeholders, not usable credentials:

```json
{"credentials":[
  {"token_sha256":"<64 lowercase hex characters>","role":"node","node_id":"<persistent UUID>","name":"ascend"},
  {"token_sha256":"<different digest>","role":"client","name":"operator","operations":["mesh.list_nodes","mesh.list_agents"]}
]}
```

`operations` is optional. When present it is an exact method allowlist. When
absent, the credential has the MVP operations permitted to its role. Node role
cannot invoke operator-only raw native control or pretend to be a different Node.
Operator role cannot send messages under an arbitrary Agent's identity.

Requests have `{ "id": ..., "method": "mesh.*", "params": {...} }`.
Responses have the same `id` and either `result` or
`error: { "code": -32000, "message": ... }`. Notifications omit `id` and do not
receive replies. Routed Node calls use globally unique `hub:<UUID>` correlation
IDs, independent of each frontend's request IDs.

## Node lifecycle and identity

After opening `/v1/node`, a Node calls `mesh.hello` with `protocol_version: 1`,
`hostname`, `home_dir`, and `capabilities`. The Hub derives its Node ID and display
name from the credential. It returns negotiated protocol version, connection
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

## Discovery and model tools

| Method | Principal parameters / result |
| --- | --- |
| `mesh.list_nodes` | Array of persistent IDs, names, capabilities, connectivity, last seen |
| `mesh.list_agents` | Optional `search`, `offset`, `limit` (1–500), `include_left`; result `agents,total,offset` |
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

This supports explicit loaded-session metadata joining without copying histories
or inventing IDs. It does **not** yet add Mesh tools or a Mesh wake policy to an
arbitrary original session, subscribe every existing runtime automatically, or
offer a general cross-process ownership migration protocol. Original developer
instructions and permissions are not replaced during import. Models in sessions
without the required tools/policy cannot be treated as fully integrated Mesh
Agents merely because their metadata is discoverable. The default user daemon
and development session are never attached implicitly.

## Durable messages

`mesh.send_message` parameters include trusted `session_id`,
`recipient_session_id`, optional `message_id`, `correlation_id`, `reply_to`,
`content`, `message_type`, `delivery_mode`, `ttl_seconds`, and `delegation_depth`.
The Hub derives `sender_session_id`; an inconsistent explicit override is rejected.
Supported message types are `message`, `request`, `reply`, `result`, `progress`,
and `error`. The wire accepts `notify`, `enqueue`, `steer`; current model tools
expose `notify` and `enqueue`. The Node deliberately does not automatically steer
an active turn because a provenance-preserving peer steer path is not implemented.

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

`codex-mesh tui` launches the real native Codex executable through a private
authenticated loopback WebSocket bridge. This is necessary because the installed
native `--remote` parser accepts a host/port endpoint but rejects the Hub route's
path/query. The bridge forwards native frames unchanged to `/v1/app` with the
selected/global query and requires the client bearer token locally as well as
upstream. It is transport, not a replacement chat UI. `codex-mesh local` delegates
directly to native Codex without contacting Hub.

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
256 cluster-wide. HTTP RPC allows 64 concurrent calls. WebSockets allow 200
frames/second per connection. Routed calls time out after 60 seconds with an
explicit ambiguous-outcome error. Agent registration is bounded to 1000 per Node.
Audit rows contain time, actor, operation and outcome, never bearer credentials
or message contents. SQLite WAL persists Nodes, explicit membership, messages,
create idempotency and audit. Native history stays on the executing Node.
