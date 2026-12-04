# Testing Codex Mesh

Keep unit tests, real native Codex tests, transport tests and actual native TUI
tests distinct. A passing JSON-RPC probe does not prove the command-center layout,
keyboard interaction or local-file safety of the TUI. Record exact measured scope
and remaining acceptance gaps in `TEST_REPORT.md`.

## Workspace checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release --locked
```

The App Server module's unit tests use synthetic frames to verify request-ID
correlation, out-of-order responses, server-request ID collisions, bounded frame
parsing and cancellation cleanup. These tests do not run a model or prove remote
communication. Destination path validation, authorization and persistence tests
must exercise their actual security boundaries rather than mirror implementation
details. Re-run relevant tests after a change; do not use an older green build to
approve a newer artifact.

## Read-only environment inventory

```sh
./scripts/probe-environment.sh
ssh -o BatchMode=yes -o ConnectTimeout=10 ali bash -s < scripts/probe-environment.sh
ssh -o BatchMode=yes -o ConnectTimeout=10 gpuplct bash -s -- 39.105.114.227 9010 < scripts/probe-environment.sh
```

The final optional socket probe exits nonzero unless TCP connection establishment
succeeds. A refused public connection is expected while the Hub remains loopback
only; it must not be relabeled as successful public connectivity. SSH-tunneled
connectivity is verified separately by actual authenticated RPCs.

## Native App Server lifecycle and model/tool checks

These commands start a **new, project-owned** native stdio App Server. They never
attach to an existing daemon or read other session histories. Authentication uses
the machine's ordinary Codex mechanism; credentials are never extracted or copied.
Threads use a read-only sandbox and on-request approval with human review. Test
sessions remain in native storage under their original IDs after the owned child
exits.

Lifecycle only (no model inference):

```sh
./scripts/native-probe.py --workspace "$PWD/.mesh/native-probe"
```

Full real-model probe, including one dynamic tool, a peer message delivered as a
native function output, and one genuine approval request that the test declines:

```sh
./scripts/native-probe.py --workspace "$PWD/.mesh/native-probe" \
  --turn --provenance-probe --approval-probe > .mesh/native-evidence-local.json
ssh -o BatchMode=yes -o ConnectTimeout=10 gpuplct \
  'PATH="/home/caohanghang/opt/node-v24.8.0-linux-x64/bin:$PATH" python3 - --workspace /home/caohanghang/gitproject/codex-mesh-test/native-probe --turn --provenance-probe --approval-probe' \
  < scripts/native-probe.py > .mesh/native-evidence-gpuplct.json
```

The script records identity, metadata, event counts and canonical history hashes,
not conversation text. To verify provenance, it inspects only the exact rollout
path returned for its own newly created thread, checking for the native
`function_call_output` item without printing its contents. Success requires
original-ID restore, actual native name/cwd preservation, history preservation,
trusted App Server tool-call `threadId`, completed requested model turns and a
declined approval when requested.

This proves native protocol capabilities on the selected installed binary. It
does not by itself prove Mesh enrollment, cross-Agent messages, or ownership
handoff from an independent already-running App Server.

## Existing saved Session and shared App Server enrollment

The opt-in Rust integration test creates a genuine original native thread in one
private project-owned Unix App Server, completes a harmless model turn, connects
another frontend to that **same** backend and checks ID/name/cwd/history and
sandbox/approval preservation. Closing frontends must leave the separately owned
runtime alive. It does not attach Mesh model tools to an existing thread.

```sh
umask 077
mkdir -p .mesh
CODEX_MESH_NATIVE_BIN="$(command -v codex)" cargo test --workspace \
  real_native_shared_endpoint_preserves_original_loaded_thread -- --ignored --nocapture \
  > .mesh/external-native-test-output.log
```

After that genuine test succeeds, exercise real Node-level enrollment separately:

```sh
cargo build --release --locked
.mesh/venv/bin/python scripts/probe-existing-join.py \
  --original-output .mesh/external-native-test-output.log
```

The script reads only the exact project-owned saved native ID emitted by that
successful test. It creates a new private Unix native App Server and attaches a
real Mesh Node to that runtime. It checks that the Node rejects the unloaded ID,
then restores the original saved ID through its original frontend and explicitly
joins it through the Node. A separate ephemeral local Hub binds port zero;
the probe obtains the actual listener only from its own child process's socket
descriptors before sending credentials. It never touches the deployed three-host
cluster or default daemon.

Checks cover exact saved/loaded history preservation, explicit membership,
rejection of the original saved thread **before** its operator restores it into
this backend, destination cwd validation, Hub discovery, original safety
policy, absence of a second native child runtime, and the original frontend
remaining usable after stopping only the Node. The script itself starts no new
model turns. Its private runtime/evidence files remain under `.mesh/`; all owned
processes are reaped after the already completed source thread is checked.

The current workspace also has `.mesh/external-native-evidence.json` from the
earlier genuine test; `probe-existing-join.py` defaults to that exact metadata.
For fresh reproduction, use `--original-output` as above. Result:
`.mesh/existing-join-evidence.json`. `meshToolsAttached:false` is an explicit
remaining limitation, not a skipped assertion that implies tool support.

## Real cluster deployment and discovery

Follow [DEPLOYMENT.md](DEPLOYMENT.md) to install only project-owned user services:

```sh
./scripts/deploy-test-cluster.py --apply
./scripts/deploy-test-cluster.py --status
```

`--apply` restarts managed test services. Run it only between test turns. Its
readiness gate requires both exact persistent Node IDs online in a genuine
authenticated Hub response. The deployment manifest records the installed binary
hash, target version/dependency checks and actual loopback listener addresses.
Both SSH forwarding listeners and the Hub must remain loopback-only. Never
disable host-key/certificate verification to get a test to pass.

## Native WebSocket router integration

Install the optional probe dependency in an ignored environment:

```sh
python3 -m venv .mesh/venv
.mesh/venv/bin/python -m pip install websockets==15.0.1
```

After deploying the current tested binary, reserve the native controller window:
close other project-native TUI/WebSocket frontends for these Nodes, while keeping
Node services running. Operator HTTP calls and Agent inference do not require a
second native controller. Run either against a specified, project-owned enrolled
thread or explicitly request a dedicated test thread:

```sh
.mesh/venv/bin/python scripts/native-router-probe.py --create-test-session
# Or:
.mesh/venv/bin/python scripts/native-router-probe.py --session-id <exact-test-thread-id>
```

The default target is gpuplct and the frontend's local Node is ascend. The script:

1. Rejects an unauthenticated WebSocket and a second simultaneous controller.
2. Initializes native RPC, reads the global list and checks remote metadata.
3. Issues concurrent numeric `7` and string `"7"` IDs and verifies their responses.
4. Reads/resumes the exact test thread, preserving ID and hydrated history.
5. Runs a genuine native model turn executing only `hostname; pwd` on gpuplct,
   checking actual command output and native streamed deltas.
6. Requests a harmless native escalation and declines it through the remapped
   server-request ID, checking the response correlation.
7. Starts `sleep 20`, waits for native execution to begin, then interrupts it.
8. Starts `sleep 6; hostname; pwd`, disconnects the WebSocket frontend during
   execution, reconnects and reconciles the same turn from native history.

The final metadata-only evidence is `.mesh/cluster/router-evidence.json`. The
script explicitly reports `actualTuiTest:false`: it validates the native transport
and execution path, not rendered TUI behavior. HTTP and WebSocket clients bypass
ambient proxies for the explicit SSH loopback endpoint so Mesh tokens cannot be
forwarded to an unrelated proxy.

Native approval responses must be followed by the corresponding
`serverRequest/resolved` event; they must **not** receive an additional JSON-RPC
response. If investigating approval correlation alone, use one bounded turn on
the exact healthy test thread rather than repeat the full model suite:

```sh
.mesh/venv/bin/python scripts/native-router-probe.py --session-id <exact-test-thread-id> \
  --approval-only --evidence .mesh/cluster/router-approval-evidence.json
```

`--review-full-evidence .mesh/cluster/router-evidence.json` additionally preserves
the original full-run artifact and writes a separate corrected-oracle review,
linking both the original measurements and the specific approval retest. It does
not rewrite the original `passed` field or simulate new model executions.

On a timeout, reconcile the recorded native turn ID before retrying. Do not start
another turn merely because an observation deadline expired. A request may still
be running on its Node.

## Acceptance and operational recovery

Use the original objective's Tests A–H as the complete acceptance checklist. In
particular, retain separate evidence for genuine model-to-model bidirectional
Mesh tools, remote create idempotency, native `/rename`, actual global command
center interaction, offline inbox replay, Hub restart, sandbox/approval boundaries
and Mesh-off native behavior. Mocks can cover faults and edge cases, but cannot
replace the real Codex turns or three-host tests.

After the current deployed backend passes genuine bidirectional Test C, use its
checkpointed healthy A/B test IDs for the recovery/security probe:

```sh
.mesh/venv/bin/python scripts/acceptance-recovery.py --run
```

This command deliberately stops only `codex-mesh-test-node.service` on gpuplct
and `codex-mesh-test-hub.service` on ali during a reserved test window. It refuses
failed/missing C evidence, verifies the exact managed-unit markers, and reads all
Node-known test thread statuses before any stop. Every managed thread must be
idle or terminal; close project native TUI/WebSocket controllers first.

Agent A's **actual model** calls `mesh_send_message` twice with one stable ID and
identical harmless `result`/`notify` arguments while B's Node is stopped. The
operator never supplies an Agent sender. Read-only SQLite observations over SSH
inspect only that exact project test message ID, recording stage/count/sender/
recipient/content hash metadata without printing message content or using a Node
credential. Hub receipt must be durable before its restart, target receipt must
later become `node_received`, and it must remain distinct from Agent processing.

The probe leaves the recipient Node stopped through the Hub restart, verifies
pending-inbox and Agent metadata persistence, then restores it. Duplicate send
and another ordinary Node reconnect must keep one durable target row. Since the
message is `notify`, native B history must remain byte-equivalent under canonical
hashing with no new target model turn/wake. Native IDs/names and both Nodes'
connection generations are checked. While the Hub is actually stopped, a new
dedicated ordinary native App Server runs a genuine model/tool turn locally to
verify independence from Mesh availability.

Real negative checks cover unauthenticated HTTP 401, an operator trying to forge
an Agent sender, a native file read outside the destination allowlist, and a
disabled native filesystem mutation method. Existing approval/WS/controller
checks remain separate recorded procedures. The script's `finally` path starts
only project services it stopped, retains all databases/histories, and writes
`.mesh/cluster/recovery-evidence.json`. A nonterminal model observation timeout
does not authorize replaying its turn.

Stop only the named project services when needed:

```sh
./scripts/deploy-test-cluster.py --stop
```

Runtime state and native histories are retained. Never clean unrelated Codex
sessions, authentication storage, services or user files as part of these tests.
