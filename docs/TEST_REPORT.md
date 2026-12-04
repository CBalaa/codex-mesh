# Measured test report

Status recorded on **2026-12-04**. This report separates measured native/runtime
capabilities from full project acceptance. The complete objective remains in
scope; unverified items below are not passed by inference.

## Acceptance status

| Test | Current evidence | Status |
| --- | --- | --- |
| A — Node discovery | Real ali Hub and ascend/gpuplct Nodes; authenticated discovery, actual host/home/CPU/allowlist metadata and loopback listener verification | **Passed for initial deployment** |
| B — Existing Agent join | Original-ID native loaded/restart resume and exact history/name/cwd preservation verified on 0.173 and 0.172; Mesh enrollment/other-host discovery still requires a dedicated acceptance test | Incomplete |
| C — Bidirectional Agent tools | Genuine native dynamic-tool identity verified independently on both machines; actual model-to-model Mesh request/result exchange not yet recorded here | Incomplete |
| D — Remote create | Native creation works on both installed versions; cross-machine model-initiated creation, follow-up communication and duplicate-request protection not yet recorded | Incomplete |
| E — Bidirectional rename | Native rename/read and persisted name after restart verified; native `/rename` and cross-Agent rename synchronization not yet recorded | Incomplete |
| F — Global native command center | Transport probe implemented; rendered command center, remote project labels/details, Enter/open and actual TUI interaction not yet verified | Incomplete |
| G — Disconnect/recovery | Native original-ID restore and deployed Node re-registration verified; durable offline messages, Hub restart, frontend detach and local Hub-off behavior need acceptance evidence | Incomplete |
| H — Security/native compatibility | Private credentials, separate Node IDs/tokens, loopback-only authenticated deployment and genuine declined native approvals measured; full negative/security/native-off suite remains | Incomplete |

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

The App Server module's three unit tests passed: cancellation cleanup, reordered
response/server-request ID demultiplexing, and truncated/oversized frame rejection.
These use synthetic JSON frames and are explicitly **unit tests**, not real
network/model evidence. The initial release build used for Test A followed an
11-test workspace pass reported by the primary agent; later source changes need
their own formatter/linter/test/build gates and deployment hash.

The three service templates passed `systemd-analyze --user verify` on systemd
249. Python probe/deployment scripts passed `py_compile`; the read-only shell
survey passed `bash -n` and ran on all three hosts. The WebSocket router probe has
been implemented and syntax checked, but its real-model execution awaits the
updated deployment/controller test window. Its result must be recorded separately
from actual terminal/TUI testing.
