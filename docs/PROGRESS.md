# Progress

2026-12-04: project started from an empty Git repository. Original objective read
in full. Environment survey complete (docs/ENVIRONMENT.md). Upstream source fetched
under ignored upstream/codex; baseline research in progress. Native binaries have
remote App Server/TUI support. Rust workspace and security/architecture rules
established. No acceptance test A–H is yet complete.

Current work: implement Hub/Node infrastructure in parallel with native protocol
and TUI feasibility checks. Credentials and test session contents stay in ignored
runtime directories. Use project-owned App Servers only. SSH to both remote hosts
works; public TCP9010 refused before deployment, requires recheck.

Next: build, run actual thread lifecycle on installed versions; deploy loopback
Hub through SSH; connect both Nodes; validate native TUI and genuine model tools.
Known risks: installed protocol versions differ; remote path assumptions; dynamic
tool attachment to existing threads; active-session ownership; replay ambiguity.

## Verified state, 2026-12-04 11:45 UTC

* Git baseline commit 60167bc retains Apache LICENSE/NOTICE and exact official
  rust-v0.173.0 commit fcff6f6317b59220fa4a928b10c8f75cc706960d.
* Actual Codex0.173 and0.172 probes passed create/read/name/loaded and cold resume,
  history hash equality, genuine dynamic tool identity, streamed inference,
  attributed function-call-output injection and real approval rejection.
* Initial Rust release built, 11 unit tests passed (more security tests added).
* **Test A passed**: ali loopback Hub and ascend/gpuplct outbound Nodes online;
  SSH tunnels and all listeners checked. Runtime manifest and metadata evidence
  are ignored under .mesh/cluster. No Codex authentication files copied.
* Initial deployment helper honored an ambient HTTP proxy. Only the new Mesh
  operator token was potentially exposed; it was rotated and the old digest
  revoked before successful checks. Direct Mesh clients now bypass HTTP proxies.
* Source now includes model tools, safe native bridge, explicit join of known
  project-owned sessions, durable create/message journals and native name writes.
  These source features still need cluster acceptance against the updated binary.
* Native command-center patch adds separate remote display metadata and controls;
  isolated native Rust build is live under the upstream agent. Not yet validated
  as a running patched TUI. Global router source work is ongoing.

Current parallel work: Node queue/status/approval recovery, native patched build,
raw native WebSocket integration probe, global routing and genuine tests B–H.
Do not restart Nodes while a recorded test turn is live. Check real handles/state
before retrying. Saved arbitrary foreign sessions and independent live-server
attachment are not implemented; do not claim the full join requirement complete.

## Integration evidence and next blocker, 2026-12-04 12:00 UTC

Updated Rust release passed formatter, Clippy and 17 tests, then was deployed to
all three hosts. B preserved original native ID/history/name/cwd before/after join
and globally discovered the test session. D operator create replay returned the
same actual gpuplct native ID. These are recorded in ignored acceptance evidence.

Real C failed for a **fresh** recipient: upstream name-only `turn/start.toolOutput`
serializes function_call_output without call_id, and the configured HTTP Responses
provider rejected it. The prior successful probe used an existing history, so it
did not cover this case. Recipient turn 01a240e9-6126-7903-a2ad-b85d2bb4b642 is
terminal failed; the waiting sender's own test turn was explicitly interrupted.
Do not replay this uncertain/failed inbox entry or reuse its poisoned history for
claims of success. Failure evidence retained under
.mesh/cluster/acceptance-evidence-fresh-output-failed.json.

Next: implement and verify an HTTP-compatible attributed peer-message protocol
path (no human/system impersonation), rerun real fresh-session bidirectional tools.
Native raw WS probe may proceed independently on a new test session. Native TUI
source build succeeded; reproducible locked build and rendered regression tests
are still pending. Existing external Session attachment remains required work.

## Native integration, 2026-12-04 12:50 UTC

* Patched official native CLI built reproducibly with Rust1.99.1; protocol suite
  330 passed, focused TUI4 passed, TUI/protocol Clippy passed. Patches retain a
  release lockfile correction and generated schema. Exact47-file patch replay
  against the pinned source passed. Native artifact SHA256
  5f77600b6427fece9b3fd2ebdd5c842a9f37314f115bf9f486b6215d33f116b0.
* Actual native TUI showed both hosts, remote details, opened real conversation,
  executed hostname/pwd on gpuplct and `/rename` changed native+Hub name. Scoped
  NO_PROXY avoids ambient proxy on the local native transport. Left Project-group
  audit caught missing native section filter; now fixed with shared unit test
  and separately rechecked in actual rendered left and right columns.
* Existing saved original test Session restored through its original external
  App Server, then Node attached to same private Unix endpoint.13 checks proved
  original ID/history/name/cwd/policies and survival after Node shutdown. No
  existing-session tools attached yet; experimental additive routing work planned.
* Fresh HTTP peer delivery is proven in isolated real probes using an explicitly
  negotiated tool_output_call_id extension plus a fixed, task-free host policy.
  No peer text becomes a human/system/developer instruction. Static policy is
  embedded only at creation of new Mesh test sessions; originals unchanged.
* Updated backend+patched CLI deployed separately on both Nodes (no installation
  overwritten). Second Test C attempt caught missing native helper executable
  codex-code-mode-host. Sender honestly reported tool failure; no message sent.
  Calculated437+nonce was NOT proof; strengthened tool/envelope assertions rejected
  the run. Evidence retained in acceptance-evidence-helper-missing.json. Both test
  Agents idle; fix native runtime packaging before repeating C.

Current parallel work: native helper packaging, safe optional existing-session tool
attachment, real recovery/security script awaiting C. Mesh workspace formatter and
Clippy green,23 tests passed1opt-in ignored (real ignored test separately passed).
No full completion claim.

## Runnable core MVP, 2026-12-04 13:25 UTC

The complete native package fixed the missing helper. The real three-machine run
passed 17 checks, including native session preservation, matched model-generated
request/result envelopes, remote creation and idempotency, child follow-up, and
cross-Agent/native rename. Recovery passed 22 checks (offline persistence across
Hub restart, Node reconnect, one durable copy, no inference for notify, and
ordinary local model/tool execution with Hub down). The shared-backend privacy
regression passed 20 checks, preserving original tools and approvals and emitting
no unjoined project-session events to the Hub. The actual native command center
rendered the remote Project correctly in both columns and opened a remote model
conversation; separate real native transport tests cover approval and interrupt.

The deployed backend at Mesh SHA `8207621c7618e389d622d8df080e2b210dfc23e01c76186dcd44504d3d2f894f`
passed 21 additional native lifecycle checks: distinct remote fork, permissions,
model and reasoning settings, archive/unarchive, remote read and Git diff, and
live capability discovery. Both Nodes advertised measured memory and 11 native
model entries. The isolated existing-session tools test passed 16 checks with
real model callbacks through a Node and Hub, exact original ID/history/settings,
the original frontend's preexisting tool, and rebinding after Node restart.

The merged native build and rendered slash-command/diff check are separate from
earlier acceptance. Continue the [requirements audit](REQUIREMENTS_AUDIT.md)
before marking the full objective complete. Active-turn attributed peer steering,
artifact transfer, and remaining production security/recovery combinations are
still open.

## Existing Session tool attachment, 2026-12-04 13:24 UTC

Added pinned native App Server patch 0004: `--mesh-tools` defaults off;
`thread/mesh/join` attaches only the fixed `mesh` dynamic namespace and additive
static policy to a verified loaded original thread. Per-thread connection claims
route reserved callbacks away from the original frontend, preserve unrelated tools,
and rebind a pending callback after Node disconnect without replaying its turn.
Node integration is explicitly selected with `enable_existing_session_tools`.

Actual packaged 0004 native CLI passed 19 real original-session/identity/history,
permissions, tool ownership, same-home writer exclusion and native restart checks.
The host flag negative probe passed without starting inference. Actual isolated
Hub+Node integration then passed all 16 checks: the original session created
before the Node joined with unchanged ID/history/settings, called its original tool
and the actual Mesh Node/Hub, sent an attributed notify, and re-bound after only
Node restart while its original native process and history stayed intact. Evidence
and exact artifact hashes are recorded in TEST_REPORT.md; these isolated runs do
not replace the independently deployed three-machine acceptance.

Reproducible scripts: `scripts/probe-existing-mesh-tools.py` and
`scripts/probe-existing-node-tools.py`, using a packaged native executable (the
adjacent code-mode host is required). The failed bare executable probe remains
recorded. Fixed three pre-existing upstream Core lints in separate patch 0007;
final full native lint/build is gated on the concurrently added native slash
command/schema patch stack. General cross-home/version session migration remains
outside this verified loaded/saved-owner workflow.

## Native commands and offline wake verified, 2026-12-04 14:51 UTC

Patch 0006 now includes the builtin lookup fix for `/mesh`, `/send` and `/spawn`.
All eight patches replay exactly across 70 touched upstream files. The five
focused TUI tests and native CLI build passed. The deployed native CLI hash is
`07a060c8e6839215abde5fef387daedd8f0f95e2be820d00df4cb23c817da0e0`.
It uses the version-matched official helper, not a source-built V8 helper.

The real PTY run `.mesh/native-tui-fixed.json` passed 20 checks, including Mesh
reads, `/status`, `/send` and `/spawn` missing-argument validation, remote
selection/conversation and a rendered `/diff` containing the remote Git fixture.
No model turn started. Successful shortcut actions remain unverified.

The real offline enqueue acceptance passed 16 checks at 14:40–14:41 UTC and,
after strengthening the harness, another 16 checks at 14:50:25–14:50:56 UTC.
The second run checked all pages of gpuplct native session statuses before the
restart, compared new turns against all prior IDs, and matched the exact Node
recorded delivery turn ID. A resumed without changing its original history;
its real model sent once while B's Node was offline. The Hub persisted one row
and B had no copy. Reconnect woke B once, B returned a real attributed result,
and a second Node restart preserved the processed row, turn ID and history.
Evidence: `.mesh/cluster/offline-wake-final-verified-evidence.json`; the first
success remains in `offline-wake-final-evidence.json`. The earlier unloaded-A
attempt sent no message; its overwritten aggregate is not retained as a separate
evidence file. Its error and cleanup are described in TEST_REPORT.md.

Review then found a native `mesh/control` operation-ACL bypass. The source now
maps each inner Mesh operation to its own top-level grant before forwarding or
claiming a controller. Helper and actual dispatch regression tests are included.
Local validation is in progress; this authorization fix is not yet deployed.
Do not attribute these source changes to the earlier deployed acceptance hashes.

Remaining gaps are tracked in REQUIREMENTS_AUDIT.md: active-turn peer steering,
production TLS/HA and credential rotation, non-x86 builds, GPU/NPU runtime
probing, generalized mesh:// transfer, wider UI and failure/recovery matrices.
The running core MVP is not a claim that every original requirement is complete.

## Final deployed MVP checkpoint, 2026-12-04 15:09 UTC

The operation-ACL fix passed helper and actual-dispatch regressions. Workspace
checks finished with 34 passed tests, one explicitly ignored native-auth test,
Clippy with warnings denied, formatter and a release build. A real isolated Hub
HTTP probe also passed six denied-inner-operation checks using a native-only
client, with no Node or Codex process. The fix is deployed on all three hosts at
Mesh hash `17f3da9988c169765f09b804ee095d2f5bca7f79c322ab9f88197ebecc772f1d`.

The real final TUI run `.mesh/native-tui-final-actions-verified.json` passed all
27 checks on that exact deployed release, including successful cross-Node
`/send`, actual `/spawn`, no recipient wake/no child turns, remote diff and
return from its pager to the composer. Spawned project-owned native Session is
`01a24198-5f82-7ed1-b442-45c7dd8c8865`. An earlier action attempt
was a harness failure (Escape instead of `q` to close the diff pager); its
failed JSON/frames remain in `.mesh/native-tui-final-actions.json`.

The three-machine core MVP is runnable and has genuine model/tool communication,
existing-session attachment, remote creation/name synchronization, native global
TUI, and offline wake/recovery evidence. The requirements audit still lists the
remaining scope; do not present this as all production/advanced requirements done.
Only private project artifacts are exported. The native helper remains the
version-matched official binary. No system Codex install was overwritten and
no repository push or public publication was performed.

Final read-only fleet verification at 15:08:04 UTC passed all seven checks;
all three Mesh binaries and both native binaries match the deployment manifest.
Both Nodes are online (ascend generation 20, gpuplct generation 26), with all
managed native Sessions idle or unloaded. Evidence:
`.mesh/final-deployment-verification.json`. The local final commit will include
source, reproducible patches, scripts and documentation, not private evidence.

## Ordinary Codex MCP and native-input wake, 2026-12-05 03:45 UTC

The user explicitly accepted generated-header peer messages through native user
input, with separate Tab-like enqueue and Enter-like steer semantics. Timers are
out of scope. Implemented `codex-mesh mcp --socket`, protected same-user Node
socket ingress, explicit original-thread join, list/query/inbox/send tools and
opt-in `stock_message_input` delivery. MCP sender identity comes from native
`params._meta.threadId`; model sender overrides are rejected. The Node verifies
loaded ownership/canonical cwd; join now also enforces Node capacity. No installed
Codex binary, global Codex configuration or running default daemon was changed.

Stock enqueue journals native queue IDs and uses atomic idle-only queue start.
Native client IDs bind messages to turns and recorded history can reconcile missed
completion events. Ambiguous mutations never automatically re-enqueue. Steer uses
an expected active Turn ID, is accepted only for opted-in recipients, and outranks
queued backlog. Notifications and reply/result messages do not auto-wake. Lifetime
wake budgets and local sandbox/approvals remain in force. Header provenance does
not create a separate native permission role; this is an explicit compatibility
tradeoff, documented in STOCK_CODEX.md.

Real model acceptance on ordinary official 0.173.0 and 0.174.0 backends passed
21 checks each on intermediate Mesh hash
`faad36d14cb7e3eafc32e346108e35781db35330a01eb9ff7a8c2c55f34aeb33`.
Final 0.174.0 acceptance passed 22 checks, including steer past queued backlog,
on Mesh hash `714f0ca4ee99f4f4b17369daabf1a56a7c489ba2b2e10d78b7794cce2f45e078`.
Evidence `.mesh/stock-mcp-final-verified-evidence.json` records exact stock hash,
new native thread IDs and cleanup. All test-owned processes were reaped. These
were two local logical Nodes/private shared App Servers, NOT a new cross-machine
stock-daemon acceptance or keyboard TUI test. The existing development daemon was
only queried with `daemon version`, revealing CLI0.173/daemon0.174; no attachment
or lifecycle change was performed on it.

Earlier retained runs exposed test-frontend MCP approval handling, inbox list
shape, and a real Hub concurrency defect: streaming notifications could consume
all32 routed-request slots. Native node-event notifications now receive inline
validation/broadcast with backpressure, retaining authentication, generation,
frame and rate limits. An actual loopback WS burst regression passed. Initial
failed run evidence remains; do not call those successful.

Final workspace tests:39 passed,1 ignored; formatter and Clippy with warnings
denied passed, release built, Python harness compiled. Existing three-machine
services remain on their prior deployed hash, not this new build. One-time
per-host Node/daemon setup and MCP registration, new cross-machine acceptance,
stock-path restart/ambiguity stress and actual interactive approvals remain work.
No source-native patches changed; no push/publication performed.

Artifact scope: the real-model run used the retained private fixture binary
`714f0ca4ee99f4f4b17369daabf1a56a7c489ba2b2e10d78b7794cce2f45e078`. The later release rebuild,
after test-only source additions, has SHA256
`0e6568f5507434687bb48c9c6945cd8bbc9dda7f3c461996975309ad7ccd13a2`. It is not byte-identical and
is not substituted into the earlier evidence. Production source did not change
after that successful run; the new burst/auth regressions passed in the workspace.
Neither artifact has been installed into the existing three-machine fleet.

## 2026-12-05 — Ordinary Codex discovery and local installation

Closed the missing daily-use entry point: the earlier stock implementation had
neither a discoverable Skill nor global MCP registration. Added versioned
`skills/codex-mesh` with UI metadata and focused join/discover/send/inbox/leave
instructions. Added `scripts/install-stock-skill.py`: it validates a private live
same-user Node socket and MCP initialization/eight-tool discovery, installs the
managed user Skill, and registers `mesh` without replacing other MCP entries.

Actual ascend installation now exists:

- Skill: `/home/chh/.agents/skills/codex-mesh/SKILL.md`.
- Global `mesh` MCP enabled; existing Notion registration preserved.
- Separate `ascend-stock` Node identity
  `badc68e5-ce27-4a10-bec2-fc82b89037cd`, user service
  `codex-mesh-stock-node.service`, state/config under
  `/home/chh/.local/share/codex-mesh/stock`.
- Explicit owning daemon endpoint from daemon status:
  `unix:///home/chh/.codex/app-server-control/app-server-control.sock`.
  Ordinary CLI 0.173.0 / managed daemon 0.174.0; neither replaced nor restarted.
- Private MCP socket: `/home/chh/.local/share/codex-mesh/stock/mcp.sock`.
- Destination allowlist is only `/home/chh/gitprojects/codex-mesh`, including its
  descendants. Merely installing the Skill never enrolls a session.
- Node and ali Hub use Mesh SHA256
  `0e6568f5507434687bb48c9c6945cd8bbc9dda7f3c461996975309ad7ccd13a2`, installed
  in immutable per-hash paths. Added a separate hashed Hub Node credential and
  restarted only the managed project Hub, after confirming enrolled peers idle.
  Loopback/SSH transport remains. Existing ascend/gpuplct test Nodes and native
  packages were not replaced. Runtime manifest records the mixed deployment.

Real verification attached to the ordinary user daemon, creating only two known
new test threads: `scripts/probe-stock-install.py`, evidence
`.mesh/stock-install-verified.json`, **9 checks passed**. Native skills/list found
the Skill; real model turns used global MCP with no per-thread override, joined,
queried peers, sent a request, auto-woke the recipient, returned 19*23=437 via MCP,
read the inbox and called leave. The local stock joined count became zero, but
follow-up Hub verification found a stale advertised test member; see the race
fix and final acceptance below. No development/private thread was enrolled or read. First run evidence is retained
as failed/incomplete: the harness inspected content above the message envelope;
it was interrupted, corrected and rerun, not counted as success.

Checks: Skill quick_validate passed; Python compile passed; cargo fmt --check,
Clippy all targets with warnings denied and workspace tests passed (39 passed,
1 ignored). At this first installation checkpoint there were no production Rust changes;
the subsequent three-entry/race-fix section records the final Rust changes. No
new upstream patch.

Gaps: ordinary-daemon MCP setup is installed only on ascend, not gpuplct. No
keyboard TUI acceptance in this unit. Existing loaded clients may need native
reload/new session. Other working directories need explicit host allowlisting.
The legacy `deploy-test-cluster.py --apply` provisions its own test credentials
and binaries; do not use it to reconcile this mixed stock installation: it can
replace the Hub credential set. Host provisioning is still an operator workflow;
the installer handles the Skill/MCP registration after Node provisioning. No push.

## 2026-12-05 — Three product entry points and final acceptance

Aligned repository entry points with the requested product boundaries:

1. `codex-mesh hub`: authenticated Mesh service on the public host, loopback with
   SSH transport. No inference on Hub; direct public TLS is still unverified.
2. Ordinary Codex: installed `codex-mesh` Skill plus `mesh` MCP; per-host Node is
   background connection infrastructure attached to the owning native daemon.
3. `codex-mesh agents`: new standalone read-only cross-node overview, independent
   of Codex/TUI patches, with complete JSON output via `--json`. It traverses
   pagination, deduplicates native IDs, preserves native paths and removes terminal
   control characters from table cells. Pagination is a live view, not a snapshot.

Added docs/PRODUCTS.md as the primary three-entry guide and rewrote README's lead.
The old native management TUI remains optional. Timed tasks remain out of scope.

Follow-up acceptance exposed an actual race: a delayed full task-state upsert
could arrive after mesh.leave and re-advertise the left test thread, despite
joined=0 locally. Task-state notifications now carry `state_only=true`; Hub checks
existing joined membership in the same transaction and ignores state snapshots
for unknown/left/archived threads. This flag must be emitted by the updated Node;
legacy Nodes were not upgraded in this unit. Added a regression covering delayed
updates after leave/archive, foreign ownership and explicit rejoin.

Final release SHA256 (actual local Node, ali Hub and management command):
`05ff87f480429f0aaa2a18904392aae402b6d57abdf763c1dfbc44a96b05f3b5`.
Installed immutable binaries on ascend/ali; restarted only the new stock Node
and project-managed idle Hub. Global MCP now points at this build. The managed
`~/.local/bin/codex-mesh` symlink provides the management command. Existing test
Nodes/native packages and ordinary Codex executables remain their prior builds.

Real final evidence `.mesh/stock-install-final.json`: **10/10 checks passed** on
ordinary owning daemon 0.174.0, including Hub-side absence of both left test
threads after late events. Only new test threads
`01a24470-7788-7b01-930c-150025f853e0` and
`01a24470-8b4d-7d50-b4f8-83bba8cc4219` were used. The prior ghost was explicitly
cleaned up using its known test identity before final acceptance.

`.mesh/stock-product-final.json`: management JSON matches actual Hub list exactly,
**11 enrolled Agents**, ascend/ascend-stock/gpuplct online, stock joined count zero,
installed Skill equals source, local release/installed/remote Hub digests match.
No development/private thread enrolled or inspected. Credentials/runtime evidence
are ignored, not committed.

Final checks: cargo fmt --all --check; Clippy workspace/all targets/locked with
warnings denied; cargo test workspace/locked **42 passed,1 ignored**; release
build; Skill quick_validate; Python compile. Added an authenticated loopback
pagination regression (501 rows) and terminal-output control-character test.
Host setup is still an operator procedure, not a generic fleet installer; only
ascend has ordinary-daemon MCP setup. No keyboard TUI acceptance or new remote
ordinary-Codex enrollment acceptance. No push/publication.
