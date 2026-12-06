# Testing Codex Mesh

Keep unit tests, real native Codex tests and transport tests distinct. Record
exact measured scope and remaining acceptance gaps in `TEST_REPORT.md`. Historical
native TUI evidence predates removal of the management launcher; its dedicated
terminal smoke harness and dependency list have been removed. Ordinary Codex
MCP/Skill tests and native App Server transport checks remain supported.

## Local Node membership recovery (unreleased)

Keep the original published npm 0.7.1 archive unchanged and stage the current
source separately. The targeted probe compares both clients against the original
Hub 0.7.0 executable and an isolated ordinary Codex daemon:

```sh
.mesh/venv/bin/python scripts/probe-node-recovery.py \
  --candidate /private/current-source-candidate.tgz \
  --legacy /private/published-codex-mesh-0.7.1.tgz \
  --hub /private/published-hub-0.7.0 \
  --evidence .mesh/node-recovery/result.json
```

This requires the existing test venv/websockets dependency and ordinary Codex's
normal model configuration/authentication. Only new fixture threads are used.
One model turn persists the native fixture; another holds a harmless fixture
dynamic tool to verify active work blocks reset. No native histories are read.
The probe reproduces legacy left-record counts, a new thread's failed leave,
revoked-credential/offline leave, exact membership admission and recovery using
`setup --reset-node`. It checks preserved native identity/daemon, separate old/new
state, no automatic reenrollment and unchanged Hub version. This is one host's
isolated recovery check, not a physical multi-machine or production rollout.
The replacement token is saved before deferred setup, and the probe waits until
the old Node republishes its original membership under that credential. The
recovery must clear that exact Hub membership as well as isolate local state.

## Workspace checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
npm test
python3 scripts/check-native-patches.py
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
`.mesh/existing-join-evidence.json`. That procedure deliberately uses the
stock metadata-only path (`meshToolsAttached:false`); the opt-in tool path is
tested separately below.

For a shared-backend privacy boundary check, explicitly add one genuine model
turn on a **new project-owned unjoined** Session:

```sh
.mesh/venv/bin/python scripts/probe-existing-join.py --privacy-turn \
  --evidence .mesh/existing-join-privacy-evidence.json
```

The original frontend supplies and answers a non-Mesh dynamic tool, receives a
real native command approval and declines it. A simultaneously authenticated Hub
WebSocket subscriber must receive no private Session ID, task name, message
content, history or approval event, and global discovery must omit the unjoined
Session. The same live subscriber must subsequently receive a native event for
the explicitly joined original Session, proving that silence was filtering rather
than a dead connection. The test only reads its own two native Sessions and never
uses the default daemon or another user's private Session. Its one model turn is
confirmed terminal before cleanup. This procedure separately verifies the
privacy fix on the artifact hash captured in its evidence.

## Existing Session model tools from its original native actor

Build the patched native runtime package and Rust Mesh release. Use the packaged
CLI alongside its required native helpers; a bare development binary cannot
service all dynamic tool calls. These probes use private new native App Servers,
never the installed default daemon. Their real model turns and private runtime
files do not affect the deployed test cluster.

```sh
./scripts/build-native.sh
cargo build --release --locked
native_bin="$PWD/artifacts/native/package/bin/codex-mesh-native"
.mesh/venv/bin/python scripts/probe-existing-mesh-tools.py \
  --codex "$native_bin" --workspace "$PWD/.mesh/native-join-probe" \
  --evidence .mesh/existing-mesh-tools-native-safety.json
.mesh/venv/bin/python scripts/probe-existing-mesh-tools.py \
  --codex "$native_bin" --workspace "$PWD/.mesh/native-join-negative" \
  --negative-opt-in --evidence .mesh/existing-mesh-tools-host-optin-negative.json
.mesh/venv/bin/python scripts/probe-existing-node-tools.py \
  --codex "$native_bin" --binary "$PWD/target/release/codex-mesh" \
  --evidence .mesh/existing-node-tools-evidence.json
```

The first procedure proves native ownership, additive tooling, exact prior history
and permission preservation, second-writer refusal, and same-turn callback rebind
plus saved resume after a real native restart. The negative gate never starts
inference. The last procedure creates the original model/tool history before the
actual Hub and Node exist, joins it without a second native process, and verifies
real model discovery and attributed notify through the Hub. It restarts just the
Node and verifies the original App Server and prior history survive. These
isolated checks complement, rather than replace, the three-host acceptance run.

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

For native remote lifecycle/configuration checks after the current artifact is
deployed and the healthy A/B/C acceptance run has passed:

```sh
.mesh/venv/bin/python scripts/acceptance-native-lifecycle.py
```

It forks only a known healthy gpuplct test Session, verifies a distinct native ID
and inherited history, explicitly enrolls the fork, selects another model from
the destination's actual native catalog, applies reasoning/read-only/human
approval settings, and verifies that the source Session is unaffected. It checks
native archive/unarchive against the real global archived/normal list through
one reserved WebSocket controller. It starts no model turns and stops no service.

A newly created remote Git fixture lives below the authorized test workspace.
Its commit uses per-command test identity and no hooks; its `origin` is a local
path and only local tracking refs are set, with no network push/fetch. Native
`gitDiffToRemote` must return the actual remote change/base SHA, and `fs/readFile`
must match the remote file hash. An outside-allowlist diff cwd is denied. The
fork's cwd moves to that fixture; the source cwd remains unchanged.
Live Node CPU/memory/software/model/tag/concurrency
descriptors are also checked. Evidence:
`.mesh/cluster/native-lifecycle-evidence.json`.

This procedure records `actualTuiDiffTest:false`: native `gitDiffToRemote`
transport evidence alone does not establish `/diff` rendering. The separate
offline wake procedure below exercises a real enqueued request and model-tool
reply over a Node restart.

For that procedure, first ensure successful Test C evidence and idle/terminal
project A/B Sessions, then run with a fresh evidence filename:

```sh
python3 scripts/acceptance-offline-wake.py \
  --manifest .mesh/cluster/manifest.json \
  --cluster-evidence .mesh/cluster/acceptance-evidence-ABC-delivery-passed.json \
  --evidence .mesh/cluster/offline-wake-UNIQUE_RUN.json
```

Use a fresh evidence filename for each run.
It checks every page of gpuplct session statuses, resumes only A's existing test
Session without changing history, and verifies the exact managed gpuplct Node
service/config, then stops only that Node. A's
real native model enqueues one stable-ID request while B is offline. Read-only
Hub/Node SQLite queries inspect only that ID. The script restarts the Node,
verifies B's one completed result turn and attributed reply, then performs a
second Node restart and proves the same processed row/turn/history remain. Its
`finally` cleanup starts the project Node if an earlier assertion exits. It
does not stop the Hub. Evidence is written to
`.mesh/cluster/offline-wake-evidence.json`; use a fresh output path when preserving
prior attempts. The harness refuses existing evidence output paths.

The original objective's command-center Test F is historical following removal
of the management launcher. Retain separate evidence for genuine model-to-model
bidirectional Mesh tools, remote create idempotency, native rename, offline inbox
replay, Hub restart, sandbox/approval boundaries and Mesh-off native behavior.
Mocks can cover faults and edge cases, but cannot replace the real Codex turns
or three-host tests.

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

## Isolated npm release acceptance

Build and pack the release, then run the full packaged workflow with the ignored
Python 3.11+ environment and explicit Playwright module path:

```sh
cargo build --release --locked
npm run pack:release
CODEX_MESH_PLAYWRIGHT_MODULE=/absolute/path/to/playwright \
  .mesh/venv/bin/python scripts/probe-npm-install.py \
  --tarball artifacts/npm/balababa-codex-mesh-0.6.0.tgz \
  --evidence .mesh/npm-install-NEW-RUN.json \
  --browser-enrollment --systemd
```

This uses isolated global/npx installations, new private HOME/CODEX_HOME daemons,
real Chromium approval, managed Node services and real model turns on new test
threads only. It checks repeated interactive setup, including the saved node
display-name prompt, revoked saved-Token reauthorization (decline, accept, real
Chromium approval, Token/Node UUID rotation and explicit UUID mismatch), MCP tools,
messaging/wake, inbox/leave and recovery. It does
not inspect private sessions, replace the daily Codex or upgrade the public Hub.
Use a new evidence path for every run and retain failed evidence separately.

To verify client-only upgrades against an unchanged older Hub, provide a trusted
local binary of that release:

```sh
.mesh/venv/bin/python scripts/probe-npm-install.py \
  --tarball artifacts/npm/balababa-codex-mesh-0.6.0.tgz \
  --hub-binary /absolute/path/to/codex-mesh-0.5.1 \
  --evidence .mesh/npm-old-hub-NEW-RUN.json --systemd
```

The harness records the Hub binary hash/version, verifies the live `/health`
version, runs setup/doctor, probes all ten actual daemon interfaces and completes
the genuine MCP query/send/wake/reply/inbox/leave flow. It verifies the Hub
remains on its original release. This command omits the browser option because
old Hub login pages can differ from the current browser fixture. It still uses
real native daemons and models, not mocked transports. Unit tests separately
reject different major/protocol versions, malformed release strings, unsupported
methods and unverified errors; saved legacy version-skip policies cannot bypass
the daemon check.

## Isolated web management and setup-name acceptance

Build the current Hub, then run the following with the existing ignored
`websockets==15.0.1` environment and a Playwright installation:

```sh
cargo build --release --locked
CODEX_MESH_PLAYWRIGHT_MODULE=/absolute/path/to/playwright \
  .mesh/venv/bin/python scripts/probe-web-management.py \
  --binary target/release/codex-mesh \
  --evidence .mesh/web-management-NEW-RUN.json
```

The harness creates only a temporary Hub, credential document, SQLite database,
PTY setup homes and transport-level fake Node. It never connects the destructive
browser checks to an existing Hub. It tests blank/custom interactive setup names,
Node hello display naming, the Pico official-template login, Token and password
sessions, reload/logout, activation-page session reuse, account creation/reset/
disable/enable, self-service password change, separate user Mesh state, grouped
expand/collapse, Agent removal and Node removal. Backend assertions inspect the
actual credential JSON and SQLite file, verify the removed Node Token receives
HTTP 401 and its WebSocket closes, and preserve the manager credential.

This is not a native Codex/model test: Agents are synthetic metadata owned by the
fake transport Node, and no native history is read or created. The setup PTY runs
stop at pending browser approval, before daemon/service installation. Use a new
evidence path for each run. Read-only checks against an existing Hub remain
available through `scripts/probe-hub-web.mjs`.

## Container release checks

Validate both deployment modes from `deploy/docker` without starting or
replacing any host service:

```sh
MESH_DOMAIN=mesh.example.com ACME_EMAIL=admin@example.com \
  docker compose config --quiet
MESH_PUBLIC_URL=https://mesh.example.com \
  docker compose -f docker-compose.host-caddy.yml config --quiet
```

Build the image from the repository root with `docker build -f
deploy/docker/Dockerfile .`. The host-Caddy file must contain no `ports` or
container Caddy service and retains the same private `hub-state` volume on
re-creation. A Compose `healthy` status currently checks only `codex-mesh
--version`; external TLS, unauthenticated 401, real WebSocket admission and
browser/model acceptance remain separate checks.


## Multi-account and migration acceptance (0.6.0)

Run the real two-account transport/browser-independent checks with the existing
ignored Python environment:

```sh
.mesh/venv/bin/python scripts/probe-multi-account.py \
  --binary target/release/codex-mesh \
  --evidence .mesh/multi-account-NEW-RUN.json
```

This creates only a temporary Hub and synthetic transport Nodes. It covers real
password/Token login, account administration, identical Node/Thread/message IDs,
cross-account RPC/native/delete rejection, Agent/native event filtering,
independent native controller leases, enrollment ownership, login rate limits,
and account disable/enable connection fencing. Invitation checks include
concurrent redemption with one winner, hash-only storage, used-code rejection,
inviter-scoped lists/revocation, expired/revoked-code rejection and invited-user
password login. It uses no Codex daemon, model or native history.

For migration, download and checksum the published 0.5.1 GitHub asset, then use it
to create a real old database before opening it with the new binary:

```sh
.mesh/venv/bin/python scripts/probe-account-migration.py \
  --old-binary /absolute/path/to/codex-mesh-0.5.1-linux-x86_64-gnu \
  --new-binary target/release/codex-mesh \
  --evidence .mesh/account-migration-NEW-RUN.json
```

The script checks the exact old/new versions and preserves actual old Node/Agent/
message/create/enrollment records, credentials and owner mapping. Rust schema
tests separately prove foreign-key failure rollback. Use a new evidence path for
every run and never point either probe at production state.
