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
