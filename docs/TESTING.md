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

Stop only the named project services when needed:

```sh
./scripts/deploy-test-cluster.py --stop
```

Runtime state and native histories are retained. Never clean unrelated Codex
sessions, authentication storage, services or user files as part of these tests.
