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
