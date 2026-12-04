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
| `GET /v1/app?node_id=<UUID-or-unique-name>` (WebSocket) | Operator client | Early selected-Node native App Server bridge |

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
`mesh.heartbeat` updates Hub time, avoiding dependence on Node clock skew.

Each authenticated connection increments the Node's durable generation. New
connections fence the previous generation; stale responses cannot complete routed
requests and stale disconnect cleanup cannot mark the newer connection offline.
Heartbeat expiry is 35 seconds, scanned every two seconds. Hub restart marks all
Nodes offline until reconnect. This never rewrites the native task state.

`mesh.upsert_agent` accepts `{agent: {...}}` from the owning Node only. Required
fields are `session_id` (native UUID), `name`, and absolute native `cwd`.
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
| `mesh.get_agent` | `session_id`: exact ID, unique name, or unique ID prefix (at least 8 characters) |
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
limited to 20 per authenticated actor per hour. Renames are routed to native
Codex; Hub never reports a successful native rename from a database-only edit.

## Durable messages

`mesh.send_message` parameters include trusted `session_id`,
`recipient_session_id`, optional `message_id`, `correlation_id`, `reply_to`,
`content`, `message_type`, `delivery_mode`, `ttl_seconds`, and `delegation_depth`.
The Hub derives `sender_session_id`; an inconsistent explicit override is rejected.
Supported message types are `message`, `request`, `reply`, `result`, `progress`,
and `error`; delivery modes are `notify`, `enqueue`, `steer`.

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
durable receipt. Node must deduplicate before starting any turn.

| Stage | Meaning |
| --- | --- |
| `hub_received` | Hub committed the message to SQLite |
| `node_received` | Destination explicitly acknowledged durable local receipt |
| `processed` | Destination Agent processing explicitly acknowledged |

`mesh.ack_message {session_id,message_id,stage}` requires recipient ownership.
Acknowledgments are monotonic; late network receipt cannot undo `processed`.
Neither receipt stage proves task completion. `mesh.get_messages` and the current
`mesh.wait` transport operation return inbox data; model wake/wait scheduling is
Node policy. Results, progress and ACKs must never create automatic reply loops.

## Native transport prototype and known gaps

`mesh.native` is operator-only and wraps `{node_id|target_session_id, request}`.
Hub forwards it as `node.native {request}`. The request is the native
`{method,params}` or a native server request response `{id,result|error}`.
The Node returns the native method result. Native errors currently use the Hub
error envelope; preservation of the entire original error payload is not yet a
verified compatibility guarantee.

`mesh.node_event {event}` forwards native notifications or server requests from
the owning Node. Authenticated `/v1/client` subscribers receive the Node ID with
the event. Selected `/v1/app` frontends receive raw native events only from their
selected Node. To avoid concurrent approval conflicts during this prototype, at
most one native controller per Node is admitted; a competing attach receives
HTTP 409. Disconnecting a frontend leaves Node/App Server execution running.

The selected-Node bridge does **not yet** prove global thread aggregation,
cross-Node switching, offline thread hydration, per-thread multi-client leases,
native error fidelity or event replay. Those remain explicit acceptance gates.
Display metadata is being defined separately as `Thread.extra.mesh`; real
`thread.cwd` must never be rewritten into `host:path`.

## Bounds and persistence

Frames and HTTP bodies are limited to 512 KiB, WebSockets to 128 active
connections, requests to 32 concurrent per WebSocket, and routed requests to
256 cluster-wide. HTTP RPC allows 64 concurrent calls. WebSockets allow 200
frames/second per connection. Routed calls time out after 60 seconds with an
explicit ambiguous-outcome error. Agent registration is bounded to 1000 per Node.
Audit rows contain time, actor, operation and outcome, never bearer credentials
or message contents. SQLite WAL persists Nodes, explicit membership, messages,
create idempotency and audit. Native history stays on the executing Node.
