# Measured test report

Status recorded on **2026-12-04**. This report separates measured native/runtime
capabilities from full project acceptance. The complete objective remains in
scope; unverified items below are not passed by inference.

## Acceptance status

| Test | Current evidence | Status |
| --- | --- | --- |
| A — Node discovery | Real ali Hub and ascend/gpuplct Nodes; authenticated discovery, actual host/home/CPU/allowlist metadata and loopback listener verification | **Passed for initial deployment** |
| B — Existing Agent join | Loaded/restart restore verified on both versions; real Node-owned enrollment and an isolated saved-original restore/shared-backend Node join preserve ID/history/name/cwd/policies. Unloaded saved IDs are denied until the original frontend restores them; existing-thread Mesh tools remain unattached | Identity/history enrollment verified; tool attachment incomplete |
| C — Bidirectional Agent tools | Fresh remote recipient auto-wake failed with a real provider HTTP 400 requiring `call_id`; no bidirectional result was simulated | **Failed; protocol correction required** |
| D — Remote create | Actual operator request creates a gpuplct native thread and repeating the same key returns the same ID. Model-initiated creation and new Agent follow-up communication still need evidence | Partial scope verified |
| E — Bidirectional rename | Native rename/read and persisted name after restart verified; native `/rename` and cross-Agent rename synchronization not yet recorded | Incomplete |
| F — Global native command center | Real native WebSocket global list, remote metadata/read/resume, streaming, execution, approvals and interruption passed; actual rendered TUI/Enter interaction still pending | Transport verified; TUI incomplete |
| G — Disconnect/recovery | Native original-ID restore, Node re-registration and genuine running task surviving WebSocket frontend disconnect/reconnect verified; offline inbox, Hub restart and native Hub-off behavior remain | Partial scope verified |
| H — Security/native compatibility | Real unauthenticated WS 401, second-controller 409, mapped human approval denial, separate private credentials and loopback listeners verified; full negative/native-off suite remains | Partial scope verified |

## Real native App Server probes

All probes used new project-owned stdio App Servers, normal machine-local Codex
authentication, read-only sandbox, `on-request` approval and human review. They did
not attach to or restart an existing daemon, copy histories, or read unrelated
sessions. They used the actual model **gpt-6.1-sol**, not simulated Agents.

| Property | ascend | gpuplct |
| --- | --- | --- |
| Installed CLI | `0.173.0` | `0.172.0` |
| Probe start (UTC) | 11:18:51 | 11:19:26 by remote clock, approximately 33 seconds ahead |
| Native thread ID | `01a240c7-48e7-7eb2-bd11-c9343f14caec` | `01a240c7-e47a-7700-a141-30fbc7810d6f` |
| Reasoning configuration | `max` | `xhigh` |
| Genuine completed turns | 3 | 3 |
| `item/agentMessage/delta` events | 66 | 56 |
| Dynamic tool calls | 1 | 1 |
| Tool-call caller matches original `threadId`, with `turnId`/`callId` | true | true |
| Native rename/read, original cwd | true | true |
| Loaded resume preserves ID and exact history hash | true | true |
| Child restart resume preserves ID/name/cwd/history | true | true |
| Native human command-approval requests received/declined | 1 / 1 | 1 / 1 |
| Peer `toolOutput` turn completed | true | true |
| Peer input adds no human `userMessage` | true | true |
| Exact own rollout records native `function_call_output`, `name=mesh_message`, `namespace=mesh` | true | true |

The safe provenance path was tested with `turn/start` using `input:[]`,
`turnTrigger:"mesh_request"` and `toolOutput`. Only the exact newly created
rollout returned by the native server was inspected, and its contents were not
printed. Source inspection and actual persisted native item type agree.

Metadata evidence lives in ignored `.mesh/native-evidence-local.json` and
`.mesh/native-evidence-gpuplct.json`. Those full runs completed before the script's
later aggregate `passed` field was added; all individual checks listed above were
true and both actual commands exited 0. A later no-inference lifecycle run used
the final validation code and reported `passed:true` in
`.mesh/native-evidence-lifecycle.json`, preserving empty history hash
`4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945` across restart.
The hashes before the first resume and after the full three-turn sequence differ
because the provenance/approval turns legitimately added history; the explicit
restart comparison was performed against the immediately preceding history.

**Limit discovered later:** these direct provenance runs had earlier dynamic-tool
history. A subsequent fresh recipient on the deployed cluster failed when the
same `toolOutput` approach reached an HTTP provider requiring `call_id`. The
direct successes must not be generalized to reliable fresh-session auto-wake;
see the failed Test C below.

## Real three-machine deployment (Test A)

At approximately **11:37 UTC**, `scripts/deploy-test-cluster.py --apply` exited 0.
The installed release binary was `codex-mesh 0.1.0`, SHA-256
`c5d8d79b5cf735dd21ae939ed6593e5de215dcbe0ac4982529e0261c8fa31723`.
Both remote artifacts passed actual execution and `ldd` checks with no missing
libraries. Hub runs on ali without any Codex installation.

Authenticated discovery returned:

- ascend `1175ab80-886a-45ec-ab8b-b063d5645901`, online, generation 3, hostname
  `s306-gpu-p1-102`, home `/home/chh`, 192 CPUs.
- gpuplct `aac5af9e-ec5a-4ddd-8e68-d4c38c846bba`, online, generation 3, hostname
  `plct-gpu`, home `/home/caohanghang`, 80 CPUs.

The five project-owned user services were active. Actual `ss -ltnH` checks proved
the Hub listener is `127.0.0.1:9010` on ali and the forwarding listeners are
`127.0.0.1:19010` on ascend/gpuplct. Both Nodes use outbound WebSockets carried
over authenticated SSH. No test session was created by deployment. Evidence:
ignored `.mesh/cluster/manifest.json` and `node-discovery.json`.

The first Python readiness poll honored an ambient HTTP proxy and received 502.
The loopback helper now bypasses proxies. The newly generated operator Mesh token
was rotated and its old Hub digest revoked before successful acceptance; Node
tokens and Codex authentication were unaffected.

Direct gpuplct→public ali TCP 9010 returned connection refused before deployment.
This deployment intentionally keeps that public listener closed. Successful
SSH-tunneled discovery does not establish direct public-port connectivity.

## Automated checks and current limits

The genuine cluster acceptance run started at **11:54:26 UTC** and, while still
running, recorded the following individual checks in
`.mesh/cluster/acceptance-evidence.json`:

- A new native local thread `01a240e7-da55-7d40-be6a-ceebc43735f6` completed a
  real model turn before explicit Mesh join. The join retained its ID, name, cwd
  and canonical history SHA-256
  `6c20419c840bc7e976cc98ab1a921623e884a9fb570554bc6b16ded5d9cdb93c`.
- An operator remote-create request returned native gpuplct thread
  `01a240e8-b0b8-7811-be2d-0d662f235a42`; repeating the exact request returned the
  same ID. Both enrolled test IDs appeared in actual global discovery.

These are checkpointed checks, not a claim that the complete acceptance run or all
of Tests B/D has passed. The first thread was owned by the Node's shared native
App Server; no independent active process was taken over. The duplicate-create
check used an operator request, not a model tool call.

That run ended at **11:59:08 UTC**, with Test C unsuccessful. The recipient's
native turn `01a240e9-6126-7903-a2ad-b85d2bb4b642` reached terminal `failed`:

```text
HTTP400: function_call_output requires call_id on HTTP requests;
continuation via previous_response_id is only supported on Responses WebSocket v2
```

The waiting sender test turn was explicitly interrupted only after the recipient
was confirmed terminal. No model result or successful reply was manufactured.
The original failure remains in `acceptance-evidence.json`. This recipient
history contains the invalid orphan output and must not be reused for a clean
protocol retest. A safe paired-call injection correction is under investigation;
design/source inspection alone does not resolve this failed acceptance item.

## Real native WebSocket router probe

The probe started at **11:59:44 UTC** against deployed release SHA-256
`7e081305aecd9c2af17b827035396159e4ee42ff5031fe1aa406f6a3b26ffbe4`.
It used a **fresh** gpuplct native test thread
`01a240ed-3734-7593-8b49-c017a0893a7b`, with ordinary human test prompts and no
peer `toolOutput` injection. Its four actual model turns exercised:

- Global lists containing enrolled ascend and gpuplct sessions, with correct
  remote Node/home/locality metadata; native read/resume preserved original ID
  and history.
- Concurrent numeric `7` and string `"7"` request IDs with correctly associated
  responses.
- Actual native shell execution of `hostname; pwd`, whose recorded native command
  output matched `plct-gpu` and the authorized gpuplct workspace. The first turn
  produced **44** streamed native Agent deltas.
- A genuine command approval with a remapped `mesh-approval:` ID, declined by the
  client, followed by a native `serverRequest/resolved` event.
- A native `sleep 20` command interrupted after execution started; its turn
  reached `interrupted`.
- A native `sleep 6; hostname; pwd` command surviving frontend WebSocket close.
  Reconnection restored the original thread; the same turn completed and four
  turns were present in native history. Another **30** Agent deltas were observed
  after reconnect.
- Actual HTTP handshake rejection: **401** without authentication and **409** for
  a second simultaneous controller.

The first full-run aggregate exited 1 because the probe incorrectly required a
JSON-RPC acknowledgment to an approval **response**. The router correctly sends
no response to a response. The original observations are preserved unchanged in
`.mesh/cluster/router-evidence.json`, including `passed:false`.

The oracle was corrected to require a resolved native approval and zero response
echoes. Only a single bounded approval turn was repeated, at **12:05:22 UTC**, on
the same healthy thread and same deployed binary. It passed: one real approval
was declined, the native resolved event's `requestId` matched the exact remapped
frontend request ID, the turn completed, and no response echo occurred.
`.mesh/cluster/router-approval-evidence.json` retains those new measurements.
`router-evidence-reviewed.json` transparently links the original evidence by
SHA-256, its original failed aggregate, the specific retest, and all 12 corrected
full-run checks. This reviewed aggregate passes without rewriting or pretending
to rerun the original four model turns.

This is **native transport and execution evidence**, explicitly
`actualTuiTest:false`. It does not prove rendered command-center labels, keyboard
selection/Enter behavior, native slash commands, Git diff, fork/archive, or every
TUI filesystem-sensitive path. The actual terminal/TUI test remains a separate
gate. The controller was released after the bounded retest for that test window.

## Real saved-original restore and Node-level shared join

At **12:36:12–12:36:14 UTC**, `scripts/probe-existing-join.py` passed all **13**
checks using an isolated ephemeral local Hub, a new Node and one separate
project-owned native Unix App Server. It used Mesh binary SHA-256
`5482c6e30bab6fa5e0f77f7074f06d9cd8e036ed486c20fee3c30e2dadd690ab`
and installed native Codex **0.173.0**. It did not touch the actual three-host
cluster, default daemon or unrelated session contents.

The original native thread `01a24100-d4d2-7f10-8b61-fc143af3b7b9` came from the
earlier opt-in real native test, which had completed one genuine model turn and
closed its owned backend. The Node-level probe started **zero new model turns**:

- It confirmed that exact saved ID was initially unloaded and that reading its
  saved history produced the earlier canonical SHA-256
  `e49156cdb9fce5287fb9f4dc276ca8acf8a43f32804db211c1a6418ba0582dfe`.
- Before the original frontend restored it, a real `mesh.join_agent` request was
  rejected because the ID was not loaded in the attached backend. It remained
  unloaded; no blind second controller or history copy was created.
- The original native frontend explicitly restored the **same** ID. The Node,
  already connected to that same Unix backend, then joined it explicitly. The
  ID, native name, cwd and complete history hash stayed identical, and actual Hub
  discovery returned the original Session ID on the expected Node.
- The native sandbox remained read-only with network access false, approval
  policy `on-request`, and human reviewer. Node-routed native resume preserved
  those settings. The joined model metadata was actual `gpt-6.1-sol` / `low`.
- The Node had no native child process: it attached to the existing backend.
  Stopping only the Node left that native runtime and original frontend usable;
  the original frontend still read the exact same history.

All three isolated processes were reaped afterward, with no outstanding test
turn. Private evidence is `.mesh/existing-join-evidence.json`; the preceding real
native test's captured metadata is `.mesh/external-native-evidence.json`.
The script can also consume the exact metadata emitted by a freshly run
successful ignored test; reproduction commands are in `TESTING.md`.

This verifies safe saved-session restoration followed by shared-backend
enrollment for an explicitly selected project-owned Session. It **does not**
attach model-callable Mesh tools to that existing thread: evidence explicitly
records `meshToolsAttached:false`. Arbitrary saved IDs are not automatically
resumed or published, and the active development Session/default daemon was not
used as a test subject.

## Local checks and native TUI limit

The App Server module's three unit tests passed: cancellation cleanup, reordered
response/server-request ID demultiplexing, and truncated/oversized frame rejection.
These use synthetic JSON frames and are explicitly **unit tests**, not real
network/model evidence. The initial release build used for Test A followed an
11-test workspace pass reported by the primary agent; later source changes need
their own formatter/linter/test/build gates and deployment hash.

The three service templates passed `systemd-analyze --user verify` on systemd
249. Python probe/deployment scripts passed `py_compile`; the read-only shell
survey passed `bash -n` and ran on all three hosts. The real-model WebSocket probe
results above remain separate from actual terminal/TUI testing.

An early smoke test of the unmodified installed Codex 0.173 CLI failed **before
network connection**: its `--remote` address parser rejected
`ws://127.0.0.1:19010/v1/app?node_id=...&global=true`, requiring a host/port-only
WebSocket address. The captured project-owned terminal output is
`.mesh/tui-installed-smoke.ansi`. Raw WebSocket probes can use the routed path,
but native TUI use needs an appropriate root endpoint bridge or a verified native
parser change. This initial failure does not prove remote TUI interaction; a
later patched/bound TUI run must explicitly supersede it.
