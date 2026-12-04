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
