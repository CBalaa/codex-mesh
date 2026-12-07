# Progress

Release **0.7.3 published and independently verified, 2026-12-07**: npm `latest`
is 0.7.3 and GitHub Release `v0.7.3` is public/latest with the Linux GNU binary
and SHA-256 sidecar. Source/tag point to `3c84acb`; the preceding fix commit is
included. Public npm metadata/download and fresh isolated global/npx checks pass
**19/19**; public GitHub release, anonymous asset download/checksum and tag checks
pass **10/10**. Both downloads match the tested artifacts. Exact-candidate
acceptance: new-Hub stock migration/systemd/browser/native-child **99/99**,
unchanged Hub 0.7.0 **72/72**, package **17/17**, web **14/14** plus Chromium
**30/30**, Rust **71 passed, 1 opt-in ignored**, npm **39 passed**; formatter,
warning-denied Clippy, release build and publish dry-run pass. The user completed
npm's per-publication browser authorization. No daily Node migration or ld Hub
deployment was performed; the website fix still needs a deliberate Hub update.

Fixes verified before the release bump, **2026-12-07**: guarded migration from the legacy stock
Node/MCP/Skill, non-enrolling per-thread status and independent native subagent
Mesh use, and exclusion of never-connected authorization placeholders from Hub
discovery. The affected machine still runs its original 0.1.0 stock backend;
its npm CLI is 0.7.2. The reported browser Node/request UUIDs match this machine's
privately staged, approved but unfinished setup, not a newly discovered Agent.
No daily service, installed Codex, credential or production Hub was changed.
These source changes are not in the published 0.7.2 package. The client remains
compatible with Hub 0.7.0; obtaining the new website/discovery behavior requires
updating the Hub once. Same-major compatibility has not changed.

Release status, 2026-12-07: user-authorized npm **0.7.2** is published and
independently verified; `latest` points to 0.7.2. Public metadata, archive/binary
integrity, Skill and fresh isolated global/npx installation checks pass **17/17**.
The public archive matches the exact release candidate tested against Hub 0.7.0.
The existing production Hub requires no update. No Git push, GitHub Release,
production deployment or daily-service restart is part of this publication.

Recovery delivered in 0.7.2: setup reads exact local enrollment instead of trusting
older Nodes' health totals, which also counted left/archived records. Local leave
succeeds without Hub connectivity and is idempotent for unjoined threads.
Explicit `setup --reset-node` verifies enrolled native threads are idle,
preserves old Mesh state and uses a separate empty directory. Changing Node UUID
also isolates state after admission. Browser approval stays staged until a safe
Node switch. Setup retains session-derived project scope and the native sandbox,
approval and active-work guards. Native sessions must explicitly rejoin after a
reset. LEGION's live local database has not been read or repaired by this release.
See the latest entry below for publication and verification evidence.

Production deployment verified, 2026-12-06: the operator upgraded the existing
ld Hub from 0.6.0 to **0.7.0**. Independent SSH checks confirm loopback and
verified public TLS health, unchanged loopback-only binding/Caddy and expected
HTTP authorization behavior. Deployment details and remaining scope are in the
latest dated entry below; earlier pending-deployment entries are historical.

Published baseline, 2026-12-06: the user-authorized 0.7.0 npm/GitHub release is
published and independently verified. It adds actual daemon interface probes and
same-major Hub compatibility (Mesh protocol 1), including 0.x. The 0.6.0
multi-account login, invitation-only registration, account management and Pico
official-template login page remain. The older 0.6.0 client retains its previous
compatibility gates; upgrading npm to 0.7.0 delivers the new client policy.
The standalone `codex-mesh tui` launcher remains
removed while Hub/web, Node, ordinary Codex MCP/Skill, onboarding and native
routing infrastructure are retained. Earlier dated entries are historical
evidence, not new acceptance results for this release candidate.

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

## 2026-12-05 — npm 0.2.0 distribution and ordinary-user onboarding

Implemented one release family rather than a second Mesh implementation:
Rust workspace/binary, npm metadata/release manifest and Skill metadata are 0.2.0.
The npm launcher selects/checks the bundled Linux x64 GNU binary, verifies its
SHA-256 and reported version, and forwards existing hub/node/mcp/agents commands.
JavaScript provides local setup/doctor only. No install hook, runtime dependency,
consumer compiler or binary download is needed. Maintainer pack script creates an
allowlisted stage, invokes npm pack, and emits a local tarball under artifacts/.

Registry check on December 5 returned existing unscoped codex-mesh@0.1.0, with no
proof of ownership. Local release name is @codex-mesh-local/cli@0.2.0, explicitly
an unpublished placeholder scope pending operator authorization. Nothing was
published, pushed or uploaded as a remote Release.

Setup now has interactive and non-interactive paths, independent management-only
configuration, private saved per-node credentials, destination-canonical allowlists,
ordinary Codex/owning daemon detection, stable version/hash program copies,
uniquely managed systemd user services, an explicit detached-process backend,
managed Skill installation and native MCP registration. It preserves unrelated
MCP entries and rejects unmanaged Mesh conflicts. Install/setup never enrolls a
thread. Same configuration reuses the running Node; changed configuration/version
is deferred while any sessions are enrolled. No user Codex daemon restart/update.
A lock and pending/ready record expose incomplete setup; rerun repairs managed
partial installation. Unclean stale locks require the documented ownership check
and explicit stale-lock removal, rather than stealing a live setup lock.

Doctor validates saved configuration and private file modes, binary/Skill/version
consistency, authenticated Hub admission, native daemon rendezvous/target socket
ownership, managed Node connectivity, MCP registration/initialize/eight-tool list,
and Skill installation. It reports fixes/nonzero status, without session joins,
inference or unjoined-history reads. Separate management settings power agents
without required explicit flags, retaining individual/both explicit overrides.
HTTP(S) checks use a direct Agent so environment proxy settings cannot receive
bearer credentials; a regression exercises NODE_USE_ENV_PROXY=1 and an HTTP proxy.

Closed the missing server provisioning link: local Hub-host `credentials issue`
creates independent node/client token files and atomic hashed grants, with
idempotent recovery and name/conflict checks. New Hub authentication rereads the
private grant file; admission does not need a Hub restart. Existing authenticated
connections retain their grant (not immediate hot revocation). Node admission
GET /v1/node/check and private Node health perform no Agent enrollment. No native
upstream patches changed. Stable Rust unit committed as ddc203b.

Supported artifact is Linux x86_64 with glibc >=2.35 and Node >=24.19.0. Measured:
Ubuntu 22.04/glibc2.35, Node24.19.0, npm11.17.0, ordinary CLI0.173.0 and owning
native daemon0.174.0. Only this platform was built/executed. Other OS/architectures,
musl and old glibc are rejected. Daemon0.173/0.174 is the guarded known protocol
range; npm real acceptance targets0.174.0. No generic multi-platform claims.

Release binary SHA256:
531429c37563df5f487b5813db4981c29151d94e030347e2b6051bb84cc442c9.
Final candidate tarball SHA256:
9fdcc0c86919ba1ec98c5c9b25887dc916667dbbcd01aea944a3e8476b3cc5a8.
Pack includes 12 explicitly allowed files (~5.67MB compressed); no credentials,
sessions, databases, Rust toolchain, target tree or npm install hooks.

Intermediate real acceptance .mesh/npm-install-fourth.json passed36 checks,
including default systemd and process services, isolated new native daemons,
installed global MCP/Skill, actual model join/query/send, auto-wake, 29*31=899
reply, inbox, Hub-side leave cleanup, repeated/deferred setup, manager-only setup,
permission failure/repair and pending recovery. This predates the final direct
HTTP Agent hardening; final artifact acceptance is recorded below when complete.

All acceptance infrastructure is isolated: npm global prefix/cache, HOME,
CODEX_HOME, credentials, Hub, Node state, services and native daemons. Native model
authentication is referenced read-only through a private auth symlink; histories
are never copied. New test sessions only. Existing installed Codex and the actual
project fleet/daily Mesh Skill/MCP configuration are not upgraded by these tests.

Final exact-artifact acceptance completed: `.mesh/npm-install-final-verified.json`
**39/39 passed** against the tarball digest above. It adds interactive PTY setup,
actual wrong-role credential setup failure (pending, doctor fails) and successful
rerun recovery to the previous36 checks. Known native test IDs:
01a2448d-fe5b-71e3-aef3-62d63d2c56f0 and
01a2448e-8267-7fb0-8851-0469df759026. Native models queried peers, sent one request,
auto-woke, returned899 through real MCP, read the inbox and left. Hub had no
remaining joined test members. Both private native daemons, managed Nodes and
Hub were stopped; the unique fixture systemd unit was disabled/removed.

`.mesh/npm-pagination-final.json` verifies the installed **final** package against
an explicitly synthetic authenticated501-row metadata endpoint: JSON/table both
walk offsets0,500, return501 distinct IDs and preserve native execution paths.
This is not a claim of501 real native Agents. Four npm tests pass, including
proxy bypass with NODE_USE_ENV_PROXY=1; workspace44 passed,1 ignored, formatting,
Clippy warnings denied, Skill validation and Python compilation pass. Package
source prepack now refuses an incomplete source-tree tarball and directs the
maintainer to the staged pack builder; consumer tarball has no lifecycle scripts.

Remaining limits: only Linuxx64 GNU was built/run; no npm publication or scope
ownership; Hub remains loopback/SSH (public TLS still unverified); no remote-host
npm deployment or keyboard Codex TUI acceptance. The real native tests are two
logical nodes on one physical host. No automatic migration of unmanaged old
Skill/MCP registrations, no hot connection revocation, no daemon restart during
upgrades, no rollback across concurrent file stores/exactly-once claim. Process
backend needs setup after reboot; systemd default requires a working user manager.
Existing actual fleet remains its prior0.1 deployment;0.2 setup deliberately
requires a matching0.2 Hub. It was not silently upgraded during isolation tests.

## 2026-12-05 — requested npm package name

Renamed the current package to `@codex-mesh/cbalaa@0.2.0` at the operator's request.
The requested spelling `@codex-mesh/CBalaa` was explicitly rejected by npm because
new package names cannot contain capital letters; the registry identifier uses
lowercase. The lowercase lookup returned E404, which does not prove scope publish
permission. No publication was attempted. Updated active README/install/Skill
references, retaining prior acceptance names and digests as historical evidence.
Rebuilt with npm pack and verified the renamed artifact through isolated global
installation and npx; all four npm tests pass. Rust binary/version and runtime
behavior are unchanged. See TEST_REPORT.md for the new artifact digest.

## 2026-12-05 — personal npm scope selected

The operator selected `@balababa/codex-mesh@0.2.0` after authenticated publication
under `@codex-mesh/cbalaa` failed with `Scope not found`. Updated active package,
README, install and Skill references; retained historical acceptance records.
Repacked and passed isolated global installation, local-tarball npx version
execution, metadata checks and all four npm tests. Rust/runtime code is unchanged.
Publication is authorized and will use this exact verified tarball; registry
success is not implied by these local checks.

## 2026-12-05 — npm publication accepted, visibility pending

With operator authorization and npm account `balababa`, published the exact
personal-scope acceptance archive using `npm publish <tarball> --access public`.
The CLI exited 0 and returned `+ @balababa/codex-mesh@0.2.0`, with npm's notice
that processing may take a few minutes. SHA1 reported by publish matches the
archive: `fa12a68b7d67c33862c8b4b4a9a5862ff2f5adfa`. Public metadata checks still
returned HTTP 404 during the immediate follow-up window, including cache-busting
and version-specific requests. Publication was accepted; public visibility and
installation from registry are not yet verified. Local global/npx tarball checks
above passed. No Git push occurred.

## 2026-12-05 — public npm availability confirmed

Public registry metadata now returns `@balababa/codex-mesh@0.2.0`, latest 0.2.0,
SHA1 `fa12a68b7d67c33862c8b4b4a9a5862ff2f5adfa`, matching the published archive.
Actual registry installation into an isolated global prefix executes
`codex-mesh 0.2.0`. Registry npm exec with a fresh cache and independent working
directory also executes 0.2.0. An initial npx check inside this source repository
resolved the existing PATH 0.1.0 command (same package already present as the
working project); it was not accepted as registry verification. Independent-dir
retry passed. Existing daily binaries/configuration were not replaced. README
and installation instructions now show the published registry command.

## 2026-12-05 — Hub web dashboard and ali upgrade (0.3.0)

Implemented a same-origin read-only Chinese dashboard in the existing Rust Hub.
Static assets are embedded; it uses client-authenticated metadata RPC only, all
Agent pages, textContent rendering, CSP/no-store, memory-only credential handling,
search, refresh and responsive layout. Native identity/enrollment/inference rules
are unchanged. Source Rust/npm/Skill version is 0.3.0; published npm remains
0.2.0. The matching 0.3.0 local tarball was packed/global-installed/npx checked.

Upgraded only the project-owned ali Hub service on 127.0.0.1:9010 from 0.1.0 to
0.3.0, retaining database, credentials and all 11 joined records. All enrolled
states were idle/inactive before maintenance. Saved unit and consistent SQLite
backup under private hub/upgrade-030-1796456004; old binary is retained. Existing
three Nodes reconnected online; no user Codex daemon or unrelated service restart.
Stable deployed executable SHA256:
83ff1768379f66447f45e933613a94d89c649ee0bca9adf13caea69714179eda.

Real Chromium acceptance over the authenticated SSH tunnel passed all 11 checks
and rendered 11 Agents/3 Nodes. Added repeatable scripts/probe-hub-web.mjs and
Caddy domain template/PUBLIC_HUB.md. Full fmt/Clippy/tests passed; see TEST_REPORT.

Public-domain deployment remains incomplete: actual domain is not supplied in
available context/configuration; ali chh has no passwordless sudo and no existing
Nginx/Caddy/certificate configuration was found. No public listener or certificate
was invented. Need actual hostname/DNS plus an authorized way to configure 80/443.
Caddy config validates locally; real external trusted TLS/WS remains unverified.
No 0.3.0 npm publication or Git push occurred.

## 2026-12-05 — explicit daemon version opt-out

Added setup flags `--skip-daemon-version-check` and `--check-daemon-version`,
mutually exclusive. The private installation record persists
`skipDaemonVersionCheck`; repeat setup and doctor reuse it, and doctor explicitly
labels the skipped gate. Default remains checked. Version rejection now suggests
the opt-out flag. No socket ownership/mode, daemon discovery, actual Node/MCP,
sandbox or approval checks were removed. No native daemon restart/update occurs.

Isolated fake Codex reports and real private Unix sockets exercise 0.172 rejection
by default, explicit opt-out, supported versions, stopped daemon/socket rejection
and saved-policy restore. All 8 npm tests pass; full fmt/Clippy/Rust pass (45+1
conditional ignore). Repacked unreleased 0.3.0 and verified global/npx help and
conflicting-flag rejection. Not a full 0.172 model/wake compatibility acceptance;
that daemon version remains unverified. No npm publish or remote changes.

## 2026-12-05 — 0.3.0 publication accepted

Operator explicitly authorized publication including the saved daemon-version
opt-out. Browser publication authorization completed; npm publish exited 0 with
`+ @balababa/codex-mesh@0.3.0`, noting registry processing may take a few minutes.
Published archive SHA1 `c89779db779460739d3f7f6807a629190b365ebf` matches the
previously tested archive SHA256
`760cd2afbb7d37d07f5722d2b6006511d5bf8b3a94ec0e007a1fb8b86286a02f`.
Immediate metadata lookup returned no matching version; public visibility and
registry installation are being checked separately. No Git push occurred.

## 2026-12-05 — default allowlist uses user home

At the operator's request, first-time interactive setup now displays the current
user home directory instead of the launch working directory. Blank input uses
that home directory. Non-interactive setup without --allow-dir also defaults to
home. Explicit --allow-dir and saved repeat-setup directories retain precedence;
canonical path validation is unchanged. No live configuration was changed and no
npm artifact was repacked/published for this source-only change.

Validation: Node syntax check and 8 existing npm tests passed; cargo fmt,
all-target locked Clippy with warnings denied, and workspace tests passed
(45 passed, 1 conditionally ignored). No new live setup was performed.

## 2026-12-05 — browser-authorized node onboarding (0.4.0 source)

Added a browser approval path to ordinary interactive `codex-mesh setup`. The
existing management credential is reused and gains `can_enroll_nodes` only via
an explicit Hub-host `credentials allow-node-enrollment --credentials PATH
--name NAME` command. No second management Token is created. First setup emits a
short-lived activation link and confirmation code; the operator verifies the
machine metadata/code and approves in a browser. CLI creates an independent Node
Token and claim secret locally, sends only their SHA-256 hashes to the Hub, polls,
validates node admission, writes mode-0600 credentials and resumes existing
setup. Session joining remains an explicit later MCP call.

Hub requires a trusted `--public-url` origin (HTTPS except loopback HTTP), never
uses forwarded host headers, and stores durable enrollment records in SQLite.
Approval registration shares the credential issuer's lock/atomic write path.
`approving` records recover interrupted writes across Hub restart; unrecoverable
credential repair leaves the request pending for later retry without blocking
Hub startup. Bodies are bounded, public status exposes only self-reported machine
name/hostname/code/expiry/status, claim operations require a separate random
secret, and endpoints use no-store plus bounded in-memory rate windows. Browser
management Token exists only in memory and an Authorization header.

Validation on the actual Linux x64/glibc 2.36, Node 24.19, Codex daemon 0.174.0
environment: Rust workspace **49 passed, 1 conditional ignored**; Node suite
**19/19 passed**; fmt, warning-denied Clippy, Skill validation and syntax/diff
checks passed. A real local Hub HTTP probe passed **20/20** checks: manager default
deny, explicit permission, token preservation, wrong code, independent node
identity, unapproved admission rejection, URL/body/hash secrecy, response-loss
retry, rate limit, approval/restart/completion recovery and no automatic joins.
A real Chromium test on the isolated packaged Hub performed the actual browser
approval as part of global-install acceptance; npx MCP initialize and all 8 tools
passed. Full real model/daemon run used new isolated native daemons and sessions,
not development or private sessions: Skill discovery, browser setup, explicit
join, sends, auto wake, replies, inbox read, leave/Hub cleanup and setup/doctor
recovery all passed (**44/44 recorded checks on the final packaged digest**, no mock model). Exact package SHA-256 is `211a840c79bd90f9f1396045c7a85c904dd94b6bc49f15b761edd52da29617c4`;
tarball and evidence are in ignored `.mesh/` and `artifacts/npm/`; no
secret/runtime/test data enters Git. This evidence includes the two isolated
native test thread IDs and should be kept private with the `.mesh/` directory.

Package/Rust/Skill source version is **0.4.0**; a local 5.76 MB tarball was built
and global/npx tested. npm registry remains at 0.3.0 as of this turn: 0.4.0 was
not published. No remote Hub was changed and no Git push occurred. PUBLIC_HUB.md
and INSTALL.md document the required intentional Hub upgrade and permission
command. Existing exact Hub/package version check remains; upgrade Hub and client
together. Remaining limitations: metadata is self-reported, rate limits reset on
Hub restart and are not distributed, Hub needs a verified TLS reverse proxy for
public use, older 0.3 clients cannot use this enrollment path, and actual
production-domain TLS/browser admission was not performed.


## 2026-12-05 — 0.4.0 npm and server binary release published

Pushed commit `2726e9703c05262ce0712ff32ecccb545f6dac29` to `origin/master` and
annotated tag `v0.4.0`. GitHub Release v0.4.0 is public and includes the validated
`codex-mesh-0.4.0-linux-x86_64-gnu` binary plus SHA-256 sidecar. Binary reports
0.4.0 and dynamically requires glibc (target server `ld` glibc 2.36 meets the
published Linux x86_64 GNU >=2.35 floor).

Published `@balababa/codex-mesh@0.4.0` with npm dist-tag `latest`. Registry
metadata confirms the package SHA1 `90e00d9f48bfd9569245ed2f26378f3c592f232f`.
A fresh isolated global install and `npm exec --package=...@0.4.0` both report
`codex-mesh 0.4.0`. GitHub Release asset verification and npm install were done
without changing the running public Hub. No remote deployment occurred.

## 2026-12-05 — web session, node naming and management deletion (source)

Implemented the requested web workflow on the 0.4.0 source line without changing
protocol version or publishing/deploying a new artifact. Interactive setup now
asks for a node display name, defaulting to hostname; Node hello updates the Hub
display name instead of exposing internal `browser-<request-id>` credential
labels. Non-interactive `--node-name` and resumable enrollment behavior remain.

The dashboard and activation page share an opaque seven-day HttpOnly,
SameSite=Strict management cookie (Secure with HTTPS public URL). Original
management Tokens are not stored in cookies/localStorage. Server sessions are
bounded and memory-only, so Hub restart requires a new login; grant revalidation
and logout revoke access. Agents are grouped under owning Nodes with
expand/collapse, search and confirmed deletion.

`mesh.delete_agent` requires an online owning Node and durable local leave before
marking Hub membership left. `mesh.delete_node` atomically removes only that
Node's entry from the shared credential JSON, disconnects/fences the live Node,
and deletes its enrollment/Mesh-message/Agent/Node Hub records. Approval and
deletion are serialized against re-provisioning races. Neither operation deletes
native Codex sessions/history or other credentials. Exact operation ACLs apply.

Validation: formatter, locked all-target Clippy with warnings denied, **53 Rust
passed / 1 conditional ignored**, **21 npm tests passed**, release build and all
70-file upstream patch replay checks passed. Real isolated PTY/Rust Hub/Chromium
acceptance passed 11 orchestration checks plus all 16 browser subchecks; evidence
`.mesh/web-management-040-third.json`. The browser run verified reload without a
Token, activation without a second Token, hierarchy, both deletions, mobile
layout and logout. Backend checks verified actual file/DB deletion, Node 401 and
connection closure. No native model/daemon or production fleet was touched;
fake transport Agents mean native-history behavior was not re-accepted here.
No npm publication, remote deployment or Git push occurred.

## 2026-12-05 — standalone management TUI launcher removed

Read AGENTS.md, this progress log, ARCHITECTURE.md and the original objective
before implementation. Reported the code-search dependency findings before
editing: `Command::Tui` was the only production caller of `bridge::listen` and
`viewer_node_id`; `scripts/native-router-probe.py` independently calls `/v1/app`,
and lifecycle/recovery/existing-session probes independently call `mesh.native`.

Removed `codex-mesh tui`, its exclusive CLI arguments, viewer discovery,
subprocess/token/environment setup and bridge startup/teardown. Deleted the
exclusive terminal harness `scripts/native-tui-smoke.py` and its pinned pyte
dependency list `scripts/requirements-tui.txt`. Removed active launcher/shortcut
instructions and optional-TUI product claims. Historical TUI evidence is retained
and explicitly labelled; it is not current command availability.

Retained Hub/web dashboard, browser node authorization, Node, ordinary Codex
MCP/Skill, setup/doctor, agents, messaging/wake, all other Rust subcommands and
existing permission boundaries. `/v1/app`, native router/global listing,
approval/request correlation, `mesh.native`, App Server integration and upstream
patches/build scripts are unchanged. `bridge.rs` and its authentication/proxy
tests remain; its now-unused production module has a scoped `dead_code` allowance
with an explicit reason. Further bridge or native UI patch cleanup is separate
future work and was not performed.

Final measured checks: `cargo fmt --all --check`, locked all-target Clippy with
`-D warnings`, locked workspace tests (**49 passed, 1 opt-in ignored**), release
build, **19/19 npm tests**, Python syntax, Skill validation and diff checks passed.
The rebuilt local npm tarball passed **50/50** isolated global/npx/browser/model
checks, including six new help/rejected-command assertions, setup/doctor recovery,
ordinary native MCP eight-tool discovery, genuine query/send/wake/reply/inbox/leave
and Hub-side membership cleanup. Node admission HTTP passed **20/20**; the actual
empty-Hub dashboard passed **11/11** Chromium checks. Supplemental Rust CLI/RPC
checks passed, including removal rejection and retained `/v1/app` authentication
and destination resolution. Packaged agents JSON/table pagination passed against
a clearly synthetic 501-row endpoint, preserving native paths.

Actual environment: Linux x86_64/glibc 2.35, Rust 1.95.0, Node 24.19.0, npm
11.17.0, ordinary CLI/isolated owning daemons 0.174.0. Test Nodes/private daemons
were stopped and the uniquely managed systemd unit removed; daily daemon remains
running. No installed Codex, daily Skill/MCP, remote Hub or fleet was upgraded.
No npm publication, Git push or remote deployment occurred. Private evidence is
under ignored `.mesh/tui-removal/`; exact artifact hashes and test limits are in
TEST_REPORT.md. No new three-host acceptance, native patch rebuild/replay,
production TLS or full retained native-router model/approval suite was run.

## 2026-12-05 — merged web management and TUI removal

Merged local commit `7ed6fe0` (web sessions, setup names, real management deletion,
node/Agent hierarchy and dashboard copy cleanup) with detached-worktree commit
`07a01db` (standalone TUI launcher removal). Both source changes are retained.
The only conflicts were concurrent append-only sections in PROGRESS.md and
TEST_REPORT.md; both dated evidence records were preserved.

Validation on the combined tree: formatter and locked warning-denied all-target
Clippy passed; **53 Rust tests passed / 1 conditional ignored**, **21 npm tests
passed**, and the release build passed. All eight upstream patches and 70 touched
files still match the pinned baseline. The rebuilt CLI omits `tui` and rejects
`tui --help` with exit 2. Real isolated Rust Hub/Chromium management acceptance
passed **11 orchestration checks and all 16 browser subchecks**; evidence is
`.mesh/web-management-merge.json`. The merged release executable SHA-256 is
`35fae177e86ff9ee086cbad50bcf1120107c36e49962aecb2408648cfa567530`.

The merged management acceptance uses a fake transport Node and no Codex
daemon/model/native history; PTY setup stops before approval/service installation.
Earlier branch-specific model/package evidence is not relabelled as a new merged
model acceptance. No three-host run, npm publication, remote deployment or Git
push was performed for this merge.

## 2026-12-05 — README rewrite and container deployment option

Read AGENTS.md, this progress log, ARCHITECTURE.md and the original objective
before implementation. The user asked for three README changes: state clearly
what Codex Mesh does with polished SVG diagrams, explain client installation and
use, and explain server deployment with a container option in this repository.

Rewrote `README.md` (Chinese, 316 lines) around those three goals and added
three hand-written SVG diagrams under `docs/assets/`: `architecture.svg`,
`client-onboarding.svg` and `server-docker.svg`. All three were rendered to
PNG with the installed Playwright Chromium and visually inspected; two overlap
defects in `server-docker.svg` (footer text collision, and a public-traffic
arrow that wrongly pointed at the Hub container) were found and corrected before
delivery. Every relative link in the README was checked to exist (21/21) and
each referenced subcommand was compared against real `--help` output.

Added a container deployment option under `deploy/docker/`:
`Dockerfile`, `docker-compose.yml`, `Caddyfile`, `entrypoint.sh`,
`.env.example`, plus a repository-root `.dockerignore`. Investigation of the
existing source established four constraints that shaped the design: Hub refuses
any non-loopback `--bind`; it refuses credential files readable by group/others;
it refuses a credentials document with zero entries; and
`crates/mesh/src/node.rs` embeds `docs/MESH_POLICY.md` through
`include_str!`, making that file a build input. The shipped image therefore
keeps Hub on container loopback `127.0.0.1:9010`, places Caddy in the same
network namespace to terminate TLS, and bootstraps one management credential on
first start using the real `credentials issue` command rather than a hand-written
document. `network_mode: service:hub` cannot be combined with `ports`, so the
80/443 publications are declared on the namespace owner (the hub service) while
only Caddy listens on them.

Measured container results are recorded in TEST_REPORT.md. No Rust source,
protocol, Hub/Node behaviour, upstream patch or installed Codex was changed. No
npm publication, Git push, remote deployment or production TLS deployment
occurred; the container stack was verified only on loopback with Caddy's
internal CA, not against a real public domain or ACME issuance.


## 2026-12-05 — 0.5.0 release candidate preparation

Bumped the Rust workspace, lockfile, npm package, Skill and active installation
references to 0.5.0. This minor release carries the post-0.4.0 web sessions,
node display names, grouped management/deletion and standalone-TUI removal; it
is not presented as a documentation-only patch. Exact Hub/client release checks
mean the two sides must be upgraded together deliberately.

Added `deploy/docker/docker-compose.host-caddy.yml` for existing multi-site
hosts. It starts only the Hub, publishes no ports and uses host networking so
the current host Caddy can retain all sites and proxy to loopback 9010. The
tradeoff versus the default isolated container Caddy is documented. Docker
files belong to the GitHub source tag, not the npm runtime package. No container
registry image is being published.

The upgrade guide now stops Hub before copying SQLite/WAL state with
`docker compose cp`; the previous live-directory tar example was removed. An
isolated real 0.5.0 container/volume backup passed, including database,
credentials and a mode-0600 manager Token. Both Compose modes validate, and the
0.5.0 Docker image builds and reports the expected version.

Measured before final packaged acceptance: formatter and warning-denied locked
Clippy passed; **53 Rust passed / 1 conditionally ignored**; **21 npm tests
passed**; release build and all eight patches/70 upstream files matched. Real
isolated management Chromium passed 11 orchestration checks plus all 16 browser
subchecks; enrollment HTTP passed 20/20. Release binary SHA-256 is
`0489134f5f8f9b21875a35c635564a303ca5c70c1a84077d14a856febdde0431`.
Final candidate tarball SHA-256 is
`6bd027e07f84183a741c52ea053d890b5c43eb3edae558c6f2c578b08d0be43c`.
The first full package attempt stopped before browser approval because its
environment lacked `CODEX_MESH_PLAYWRIGHT_MODULE`. The second reached repeated
interactive setup and exposed its missing default answer for the new display-name
prompt; the harness was corrected. The third passed 38 installation/browser/MCP
checks, then the provider returned HTTP 503 (all providers temporarily blocked)
before the model made any MCP call. The harness now surfaces native terminal
errors directly. None of these failed attempts is counted as full acceptance. After the provider
recovered, the exact final tarball passed **50/50 checks** in 279.1 seconds;
evidence is `.mesh/npm-install-050-retry.json`. Real Chromium approval,
systemd/process Nodes, repeated setup, MCP discovery and genuine model
join/query/send/wake/result/inbox/leave all passed, including numeric result 899
and Hub-side cleanup. No publication, Git push or 0.5.0 remote deployment has
occurred yet.


## 2026-12-05 — 0.5.0 publication verified

Pushed release commit `f34bff1a1e6ca4536b5b61261b4378a2e3e4b17e` and annotated
tag `v0.5.0`. GitHub Release v0.5.0 is public with the Linux x86_64 GNU Hub
binary and SHA-256 sidecar. Downloaded assets matched the checksum; after
applying the normal executable bit, the downloaded binary reported
`codex-mesh 0.5.0`. The source tag contains both Docker Compose modes.

The interactive npm publication required operator browser/OTP authorization in
the user's terminal. Registry metadata now reports `@balababa/codex-mesh@0.5.0`
and `latest` 0.5.0, with SHA-1 `d9db206b6c1040e1a16fec61df795fd278ef6d07`
matching the final accepted tarball. A fresh isolated global registry install
and an independent-directory `npm exec` both returned `codex-mesh 0.5.0`. An
initial npx attempt in a repository subdirectory resolved the ambient 0.1.0
command and was rejected as invalid registry evidence, not counted as a pass.

No Docker registry image was published and no 0.5.0 remote Hub deployment was
performed. The existing `ld` Hub remains operator-managed; upgrading it and its
clients is a separate deliberate action.


## 2026-12-06 — 0.5.1 saved-credential reauthorization candidate

Interactive setup now offers default-negative browser reauthorization only when
its default saved Node Token receives HTTP 401 from the selected Hub. Declining,
an explicit token file, non-interactive setup, transport errors and version
mismatches do not silently replace credentials. The old Token remains until the
replacement is authenticated and atomically saved. Authenticated grant identity
now determines the saved Node UUID, including post-approval recovery; an explicit
mismatched `--node-id` is still rejected. Existing enrolled/active-work deferral
is unchanged.

Final source passed formatter, warning-denied locked Clippy, **53 Rust tests plus
one conditional ignore**, **22 npm tests**, release build and all eight patches /
70 upstream files. Both Compose modes validated and the local Docker image
reported `codex-mesh 0.5.1` (image ID
`sha256:e1eb3ed7ca00827358101856adadf636adfb1166d18ce69e094988ce28842971`).
Release executable SHA-256 is
`4cb6a9456342720ef4200a06a20ed2525ee5eeab996797e85de643d7ee01cb28`.

The exact final 13-file npm tarball has SHA-256
`9a5f30f0c8b91ea7e19a5a98cc2638c701be245036fe4cdd28f39bd51eed4469`
and SHA-1 `17bc6bdb7c244572d00f2bf85a9ad184ee43a9ec`. Its isolated global/npx,
systemd/process Node, real Chromium and genuine model acceptance passed **58/58**
checks (`.mesh/npm-install-051.json`). The new checks revoked only the isolated
Node grant, observed real HTTP 401, proved non-interactive/declined attempts kept
the old Token, approved reauthorization in Chromium, verified Token/UUID rotation,
doctor readiness and explicit UUID-mismatch rejection. Real model join, query,
send, automatic wake, numeric result 899, inbox, leave and Hub cleanup all passed.
No production Hub or daily Codex installation was changed; no remote deployment or
container registry publication is implied by this candidate.


## 2026-12-06 — 0.5.1 publication verified

Release commit and annotated tag resolve to
`3d9b1195361ae5fc3ed74810b348869cb8ed60f3`; `master` and `v0.5.1` were
pushed. GitHub Release v0.5.1 is Latest and its binary/SHA-256 sidecar passed an
actual download, checksum and `codex-mesh 0.5.1` execution check. The source tag
contains both Compose deployment modes.

The operator completed npm's required interactive OTP authorization. Registry
metadata reports `@balababa/codex-mesh@0.5.1`, latest 0.5.1, SHA-1
`17bc6bdb7c244572d00f2bf85a9ad184ee43a9ec` and the exact accepted integrity
string. A fresh isolated global prefix/cache installed from the registry and
returned `codex-mesh 0.5.1`. An independent `/tmp` working directory with a fresh
cache returned 0.5.1 through `npm exec`; a repository-subdirectory attempt picked
the ambient 0.1.0 command and was rejected as registry evidence. No production
Hub, remote Node, daily Codex installation or Docker registry was changed.


## 2026-12-06 — 0.6.0 multi-account candidate verified

Implemented a single-Hub/single-SQLite multi-account architecture. Accounts use
UUIDs, normalized usernames, Argon2id password hashes, bounded blocking password
work, rate-limited login and account/version-bound opaque web sessions. Existing
credentials and records migrate transactionally to `legacy`/`owner`. Composite
Node/Thread/message/create keys, account-scoped routing, native leases, response
correlation and filtered events prevent cross-account access. Administrators manage
accounts without a cross-account Mesh view; disabling closes existing connections.
No public registration, social/email flow, account deletion or JWT was added.

The separate `/login` page adapts Pico's official v1-sign-in template with pinned
Pico CSS 1.5.13 (72,305 bytes, SHA-256
`b0e7671adf208f5b56ed041adde521d3ba980ee1bcdacea0202169284be7024a`). No React,
Sass, CDN, external font/image, analytics or production frontend dependency exists.
Dashboard hierarchy and deletion behavior remain. Account create/disable/enable/
reset, self password change and activation return are implemented. Account-bound
client/Node Tokens are available through `credentials issue --account-id`.

Measured on the final candidate: formatter and warning-denied locked Clippy passed;
**57 Rust passed / 1 conditional ignored**, **23 npm tests**, real two-account
WebSocket **39/39**, authorization HTTP **21/21**, Chromium orchestration **11/11**
plus browser **26/26**, real 0.5.1 migration **22/22**, and final npm global/npx,
systemd/process, browser and genuine model workflow **58/58**. Both Compose modes
validated. Local Docker image `codex-mesh-hub:0.6.0` built and fresh initialization
plus an actual 0.5.1 container-volume upgrade preserved manager/Node credentials
and Node records. Image ID is
`sha256:99103dd32cf70a8c3949d30f4fde5f02049c88509017eac29731f0d70ddb3d2a`.
Login and dashboard desktop screenshots were visually inspected; visual rerun also
passed all checks.

Release executable SHA-256:
`46bd62b00b292040e75aee0529882bbea5900fd57e7e2e5626c50f9cddce2edb`.
Final 13-file tarball SHA-256:
`83695fee98ccacdc5b1e53d58313adc35adb75c19f430a2f560d0a3789418487`.
Private evidence is under `.mesh/`. No Git push, npm/GitHub release, Docker registry
push, production Hub upgrade, remote Node change or daily Codex modification was
performed. Public-domain ACME/multi-user load and a new three-machine native run
remain unverified; shared SQLite/host resource fairness is bounded by documented
limits, not presented as full performance isolation.


## 2026-12-06 — invitation-only registration added to 0.6.0 candidate

Any enabled account can now issue one-time 64-hex invitations valid for 24 hours.
Only SHA-256 digests are stored; plaintext is returned once. Inviters see/revoke
only their own invitations. Registration at `/register` always creates a normal
non-admin account, using an immediate SQLite transaction for invitation validation,
account creation and code redemption. Concurrent use has one winner, username
failure does not consume a code, and revoked/expired/used codes are rejected.
The manually initialized `owner` remains the bootstrap account. Schema advances to
version 2 by adding the invite table without discarding prior data.

The registration page and inviter dashboard reuse the existing local Pico/static
UI. Registered users can generate/copy codes and view status/expiry/invitee; no
plaintext is persisted in browser storage. Account/Mesh tenant boundaries are
unchanged.

Measured after this addition: **58 Rust passed / 1 conditional ignored** and **23
npm tests** passed; real two-account/invitation transport **51/51** passed,
including concurrent redemption, hashing, used/revoked/expired rejection, scoped
list/revoke, invited password login and non-admin permissions. Real 0.5.1
migration advanced to schema 2 with **23/23 checks**. Chromium orchestration
**11/11** plus **30 browser checks** passed, including owner-generated invitation,
public invitation registration and the invited user's separate empty Mesh. The
register page was visually inspected at `.mesh/060-register.png`.

A rebuilt Docker image reported `codex-mesh 0.6.0` and performed real owner login,
invitation creation, single-use registration and invited login. Image ID:
`sha256:6852df31dc0326011f32fff7fcfcec8847a0ce5d3324a050a0631a28c2c26f8a`.
Candidate binary SHA-256:
`d70ca952d0b10704ea00cdb53407d0388775d243c066113b6111d118fa6cc35a`.
Final tarball SHA-256:
`29f53e94ed3c5378dceb52f3c1b9cc436a8cebe0cd07279af228dfbcb187b5f2`.
No production deployment, Git push, package publication or registry-image push
was performed.


## 2026-12-06 — invitation candidate full regression

The exact final 0.6.0 tarball also passed the complete **58/58** packaged workflow
(`.mesh/npm-install-invites-060.json`): global/npx, systemd/process Nodes, real
Chromium initial authorization and saved-Token reauthorization, genuine model
join/query/send/automatic wake/result 899/inbox/leave and Hub membership cleanup.
The evidence has `mock_model=false` and `passed=true`. Both isolated native daemon
graceful stops timed out; the harness then terminated only processes verified as
test-owned, which it recorded in `cleanup_notes`. No test failure or production
service interruption occurred. No Git push, release or deployment is performed.


## 2026-12-06 — 0.6.0 publication verified

Release commit and annotated tag resolve to
`a3c48127a507fa830b02c49ca2686b982649b4db`; `master` and `v0.6.0` were pushed.
GitHub Release v0.6.0 is Latest and its binary/SHA-256 sidecar passed an actual
download, checksum and `codex-mesh 0.6.0` execution check. The source tag contains
both Compose deployment modes. Release executable SHA-256 is
`d70ca952d0b10704ea00cdb53407d0388775d243c066113b6111d118fa6cc35a`.

The operator completed npm authentication. Registry metadata now reports
`@balababa/codex-mesh@0.6.0` and `latest` 0.6.0, with SHA-1
`dd6730c79bd5869c812b4ff767cb126f5a72ab05` and the exact accepted integrity
string. Tarball SHA-256 is
`ef3bf66f5c39541f4ecfe0aa7101e6671d94f7c7816c67862cfb6e2198421b3c`.
A fresh isolated global prefix/cache installed from the registry and returned
`codex-mesh 0.6.0`; independent `/tmp` `npm exec` with a fresh cache also returned
0.6.0. The first version-specific metadata query returned 404 during propagation,
then the package/version list became public and all checks passed. Temporary
install/download fixtures were removed. No production Hub, remote Node, daily
Codex installation or Docker registry was changed.


## 2026-12-06 — capability-based daemon checks and same-major Hub compatibility

Read the repository instructions, architecture, progress and original objective
before implementation. Traced the ordinary MCP path: the per-host Node attaches
to the owning daemon's App Server for native identity/ownership checks, explicit
session subscription, task/name synchronization and queue/steer delivery. Hub and
the web dashboard do not execute Codex or require a daemon on the Hub host.

Replaced the 0.173/0.174 daemon-version allowlist with ten required-interface
probes on the actual private Unix endpoint. New Rust `daemon-check --socket`
reuses AppServer initialization, socket-mode/ownership and kernel-peer checks.
Probes send invalid typed parameters, never valid session operations. Recognized
parameter rejection confirms method recognition; unknown methods fail as
unsupported and other results fail as unverified. Structured native error codes
are preserved rather than inferred from a flattened error string. Setup runs
this before managing services; doctor repeats it and names failing methods.
Old version flags remain deprecated no-ops and saved skip policies cannot bypass
the probe. New state no longer saves the skip flag. No daemon restart is needed.

Shared Hub compatibility validation now requires equal release major numbers
and Mesh protocol 1, explicitly including all 0.x minor/patch releases. Token
setup, browser-approved grants, ordinary doctor and management-only setup/doctor
share the policy. Local package/manifest/binary/Skill/managed-Node consistency is
still exact. Manager settings do not need refreshing just because npm changed.
New server features require an implementing Hub, not a blanket release match.

Measured: formatter and locked warning-denied all-target Clippy passed; **60 Rust
tests passed / 1 opt-in ignored**, **26 npm tests passed**, release build,
Python syntax and diff checks passed. Actual owning daemon 0.174.0 passed **10/10
interface probes** without session access or inference. A locally packed source
client (still labelled 0.6.0, not republished) completed **50/50 checks** against
the actual unchanged 0.5.1 Hub binary: isolated global/npx installation,
systemd/process Nodes, setup/doctor/repeat/repair, manager-only access, genuine
model MCP join/query/send/automatic wake/result 899/inbox/leave and final Hub
membership cleanup. The harness records the old Hub hash and verifies its live
version remains 0.5.1. Evidence: `.mesh/compatibility/npm-hub-051.json` and
`.mesh/compatibility/daemon-0174.json` (private, ignored).

One test-owned native daemon's graceful stop timed out; the harness verified its
ownership and terminated only that daemon/children, recording the cleanup note.
The other isolated daemon, Nodes, unique user service and Hub were stopped.
This is a one-host/two-logical-Node acceptance, not a new three-machine run.
Browser grant compatibility is unit-tested; no new Chromium run was performed.
Actual 0.172/future daemon behavior is not claimed: metadata admission tests use
fixtures, and method recognition alone does not prove all execution semantics.
No upstream patches, installed daily Codex/Skill/MCP, production Hub, remote Node,
publication or push were changed. A future npm client release is still required
to deliver this policy to users; minor client upgrades then need only local
setup/doctor, not a matching Hub upgrade. Exact hashes are in TEST_REPORT.md.


## 2026-12-06 — 0.7.0 release candidate verified

The user authorized npm and GitHub Release publication. Live npm metadata and
GitHub tags/releases confirmed 0.6.0 was the published baseline and 0.7.0 was
unused. Raised npm/Rust/lockfile/Skill metadata and active installation examples
to 0.7.0. Historical evidence and intentional compatibility fixtures retain their
original versions. This release introduces the compatibility policy implemented
in `dd0a584`; it does not require a compatible Hub upgrade.

The exact 0.7.0 release binary and 14-file npm tarball passed formatter,
warning-denied workspace/all-target Clippy, **60 Rust tests / 1 opt-in ignored**,
**26 npm tests**, Python harness syntax, package publication dry-run, manifest
consistency and whitespace checks. The existing owning 0.174.0 daemon passed
**10/10** actual interface probes without session access or inference.

Two separate packaged acceptance runs passed with real models (`mock_model=false`):

- **50/50** against the unchanged real **0.5.1 Hub**. Global/npx, systemd/process
  Nodes, setup/doctor/repair, manager-only access, genuine MCP join/query/send,
  automatic wake/result 899/inbox/leave and empty final Hub membership passed.
  Live Hub version checks before and after setup confirm no Hub replacement.
- **62/62** against the new **0.7.0 Hub**, adding real Chromium browser approval,
  saved-Token HTTP 401 reauthorization, credential rotation, Node UUID validation
  and all of the genuine model/Node lifecycle checks above. Browser subchecks
  also passed. One test-owned daemon graceful stop timed out; ownership was
  verified before terminating only its fixture daemon/children. Other fixtures
  and unique systemd services were cleaned up.

Evidence: `.mesh/compatibility/npm-070-hub-051.json`,
`.mesh/release-070/npm-070-hub-070-browser.json` and
`.mesh/release-070/daemon-0174.json` (private, ignored). Executable SHA-256:
`3293c30528418fbede3074fe0ecae2beb0ac5e68b192c69991268426eefc0c90`.
Tarball SHA-256:
`881996a0c6dc663fd7c37cb0a96182053e8f17d551d1721dc70e68184aa9d2fb`.

Both runs use two logical Nodes on one host, not new cross-machine acceptance.
No new Docker build, public TLS, additional platform, future daemon or major
Hub integration is claimed. No installed daily Codex/Mesh, production Hub or
remote Node was upgraded. Publication verification follows separately.


## 2026-12-06 — 0.7.0 publication verification

Release preparation commit and annotated tag resolve to
`4e046cd69ee94944ec507cecf2e2f1d9fc800bb9`. The implementation, `master` and
`v0.7.0` were pushed to the authorized origin. GitHub Release v0.7.0 is published
as Latest, with the Linux x86_64 GNU executable and SHA-256 sidecar. An actual
GitHub download passed the sidecar check, byte-for-byte comparison with the tested
executable and `codex-mesh 0.7.0` execution. Both Docker Compose deployment modes
are present at the source tag; no container registry image was published.

The operator completed npm's browser publication authentication. Publishing the
exact verified 14-file tarball was accepted as `@balababa/codex-mesh@0.7.0`.
After initial propagation, public registry metadata reports version and `latest`
0.7.0 (publication time `2026-12-06T07:50:55.884Z`). SHA-1 and SHA-512 integrity
match the dry-run/tested tarball; an actual registry tarball download has SHA-256
`881996a0c6dc663fd7c37cb0a96182053e8f17d551d1721dc70e68184aa9d2fb`.

A fresh isolated global prefix/cache registry installation reports
`codex-mesh 0.7.0`, with the installed binary hash matching its manifest and the
tested executable. Independent npm-exec from an empty temporary cwd and separate
fresh cache also reports 0.7.0; command resolution was verified to come from that
cache, not an ambient installation. Temporary verification directories were
removed. Evidence: `.mesh/release-070/registry-verification.json` and
`.mesh/release-070/github-verification.json` (ignored).

Compatible existing Hubs do not need an upgrade. No production Hub, remote Node
or daily Codex/Mesh installation was automatically upgraded during publication.


## 2026-12-06 — ld Hub update prepared; sudo activation pending

The user authorized updating the existing Hub reached through `ssh ld`.
Read-only inspection found a running 0.6.0 Docker Hub, an existing host Caddy
and loopback-only port 9010. Source Compose configuration declares a persistent
named state volume; live Docker project/service labels and the actual volume
name were not accessible to the SSH user and were not verified. Both loopback and
verified public HTTPS `/health` report 0.6.0/protocol 1. Remote Linux x86_64,
glibc 2.36 and Python 3.11.2 meet the prepared runtime requirements. The host
Docker socket rejects the SSH user and `sudo -n -l` requires a password; no
privileged deployment action was attempted.

Built a Linux amd64 Hub image from exact v0.7.0 source commit
`4e046cd69ee94944ec507cecf2e2f1d9fc800bb9` using the repository Dockerfile,
retaining UID/GID 10001. Container version is 0.7.0. Compressed Docker archive
SHA-256: `e051186b4db08f3b36f265a189653a6d405d3f69d5640d5b884bec7d1749d760`.
An isolated real-Docker 0.6.0 → 0.7.0 → 0.6.0 rehearsal passed **15/15** checks:
stopped-volume backup, schema 2/SQLite integrity, fixture owner/Node identities,
unchanged credential document/Token, actual original-Token RPC authentication,
new login/registration pages, unauthenticated RPC rejection and old-image
rollback. It contains no native Agent sessions, inference or production data.

Prepared a private host/container-bound updater, pinned Compose file, exact image
archive/checksums and review instructions under the remote user's private Mesh
staging directory. Upload checksums, remote Python syntax and Compose validation
passed. The updater checks active task metadata before stopping only Hub, creates
a private complete stopped-state tar and old-image rollback configuration, then
recreates the Hub against the same external volume. It checks loopback/public
TLS version, identity/credential preservation, SQLite integrity and unchanged
Caddy PID. A failed switch attempts the original image against the same volume;
it does not overwrite the live database. Stopped SQLite metadata checks operate
on private copies to avoid root-owned WAL/SHM files in the production volume.

Evidence and all host-specific deployment artifacts remain ignored under
`.mesh/ld-upgrade-070/`. The first local rehearsal exposed an incorrect account
table name in the new private updater; this was corrected to `users.account_id`
before the successful rehearsal/final upload. Production remains **0.6.0** and
Caddy PID 637 remains active. Production backup, container replacement, actual
sudo updater execution and post-update Node recovery are **pending operator
authentication**, not passed by the local rehearsal. No Rust/npm source changed;
the published 0.7.0 regression results above remain the code baseline.

## 2026-12-06 — ld activation stopped at ownership preflight

The operator authenticated sudo and ran the staged updater. It returned
`RuntimeError: Unexpected container owner/service`. This guard runs immediately
after read-only inspection, before image tagging/loading, backup creation,
container stop or any state-volume access. Fresh SSH checks confirm both loopback
and verified public HTTPS still report **0.6.0**, with Caddy active at PID 637.
The staging checksums still pass and no backup directory or result file exists.

The plan incorrectly treated the static Compose defaults `docker` and
`docker_hub-state` as verified live deployment identifiers. The failed guard
shows that the actual project/service labels do not match the expected
`docker`/`hub` pair; the actual values and state volume still need an
authenticated, narrowly filtered Docker inspection. Non-interactive SSH sudo
continues to require authentication. Do not remove the guard or guess replacement
identifiers. Production activation is blocked on that read-only operator query,
not on release publication. No new updater execution or application-code change
was performed during this diagnosis.

## 2026-12-06 — ld live ownership pinned; corrected updater staged

The operator supplied filtered, sudo-authenticated inspection of the pinned
production container: name `codex-mesh-ld-hub-1`, Compose project
`codex-mesh-ld`, service `hub`, named volume `codex-mesh-ld_hub-state` mounted
at `/var/lib/codex-mesh`, with source
`/var/lib/docker/volumes/codex-mesh-ld_hub-state/_data`. These actual identifiers
replace the incorrect static defaults in the ignored deployment plan and
Compose file. The original external volume remains the target; no new volume
is requested. Host/container, ownership, network and volume guards remain
enabled. Ownership/volume failures now show expected and actual nonsecret names.

The corrected updater/configuration/review and a new mocked preflight test suite
were uploaded to the same private ld staging directory. Previous staged text
files are retained in `before-ownership-fix/`. Local and remote Python syntax,
Compose validation and all six artifact checksums pass; the image archive is
unchanged. Mocked preflight tests pass **17/17 locally and 17/17 on ld**. They
accept the operator-observed labels/mount and reject wrong ownership/volume,
network changes, stopped containers, changed arguments/binary, wrong host,
missing privileges and archive mismatch, without production state access or
Docker mutations. These are not a privileged updater end-to-end run.

Rust formatter and warning-denying workspace Clippy were rerun successfully;
workspace tests pass **60**, with **1 opt-in test ignored**. No Rust/npm source
changed. Fresh public HTTPS health remains **0.6.0** and Caddy remains active at
PID 637. Production backup, activation, full updater/rollback and Node recovery
still require the operator to rerun the corrected sudo updater; none are claimed
complete. No publication or push was performed during this correction.

## 2026-12-06 — ld production Hub upgraded and independently verified

The operator ran the corrected updater with sudo and it completed successfully:
**9/9 production checks passed**. The remote `result.json` agrees with the
operator's output. It reports the original external volume and credential/Token
hashes unchanged, schema/integrity checks passed, and all **2 users** preserved.
Registered Nodes and Agents were **0 before and 0 after**. A private stopped-state
backup was created at
`/home/chh/.local/share/codex-mesh/ld-upgrade-0.7.0/backups/20261206-162823-ondlyo5g`,
with reported archive SHA-256
`ba22abbdb134027fbcc9d2ec44be753f98c9d747b2f3e1ec1d98adefa87ad389`.

Independent read-only SSH verification at 16:30 UTC+08:00 confirms both loopback
and verified public HTTPS `/health` report **0.7.0 / protocol 1**. Port 9010
listens only on `127.0.0.1`; public login/registration return HTTP 200 and
unauthenticated RPC returns HTTP 401. Caddy remains active with original PID 637.
Hub PID 636599 has the new container's cgroup, matching the updater result.
The production update is complete; the one-shot updater remains pinned to the
removed 0.6.0 container and should not be rerun as a routine health check.

Production Node/Agent reconnect recovery was not exercised because none were
registered. Authenticated browser login and production rollback were not tested;
no artificial sessions, messages or model turns were created to inflate coverage.
Raw production state/backup contents were not independently read without sudo;
their preservation checks are attributed to the operator-run updater. Safe result
and independent verification evidence remain ignored under
`.mesh/ld-upgrade-070/production-result.json` and `production-verification.json`.
No additional Rust/npm source changes, publication or push occurred.

## 2026-12-06 — session-derived project scope, unpublished

The user approved removing manual directory configuration, not filesystem
authorization. Setup/help no longer offer `--allow-dir` or a directory prompt;
saved `allowed`/`allowed_directories` values are ignored, including nonexistent
legacy directories. Doctor does not stat configured project paths. New records
identify the scope policy as `enrolled_session_cwd`.

Node stores a canonical per-session project grant after explicit native join.
Remote file/create requests require an active joined grant, with canonical path
and symlink boundaries. No membership means no project access; another joined
session can retain a shared project after one leaves. Leaving/archiving removes
that session's contribution, and explicit rejoin can select its current cwd.
Legacy joined IDs missing grants are restored from `thread/read` metadata only;
private sessions are not enumerated. An unavailable/invalid cwd fails closed.
Native sandbox, approval, read-only filesystem routing and enrolled/active-session
upgrade protections remain unchanged. The reported setup deferral is still an
upgrade safety check, not a directory error.

Local formatter and warning-denying workspace Clippy pass. Workspace tests pass
**67**, with **1 opt-in ignored**; npm tests pass **28**. Release build and probe
syntax checks pass. Isolated real npm/native/browser acceptance passes **72/72**
with a real model (`mock_model=false`). It verifies both service backends,
browser authorization/reauthorization, no directory prompts or stored manual
roots, obsolete nonexistent directory handling, scoped reads/remote create,
symlink rejection, last-member revocation, actual MCP wake/reply and retained
upgrade protection. Evidence and remaining gaps are in `docs/TEST_REPORT.md`.
Package/Rust/Skill version metadata remains 0.7.0 for this unpublished source
snapshot. The exact published 0.7.0 archive was preserved/restored; no production
Node/daemon/Hub changes, npm/GitHub publication or push are part of this work.

## 2026-12-06 — 0.7.1 npm publication preparation

The user authorized npm publication and explicitly selected **0.7.1**. Scope is
the joined-session project policy from `1382be5`, aligned Rust/npm/Skill metadata
and updated installation guidance. Hub application logic, protocol 1 and Hub
database schema are unchanged. Existing Hub 0.7.0 requires no deployment change.
This task does not publish a new GitHub Release or push Git history.

Formatter, warning-denying Clippy, locked workspace tests (**67 passed, 1 opt-in
ignored**), release build and npm tests (**28 passed**) pass on 0.7.1. The staged
archive contains **14** allowlisted files with matching version/checksum metadata;
public/latest npm publish dry-run passes. The exact tarball passes **72/72**
real isolated systemd/process Node, Chromium and model checks against the
original published Hub 0.7.0 executable, not a rebuilt Hub. The checks retain
the old Hub version throughout, exercise actual MCP wake/reply and scoped
read/create/revocation, and clean up with no warnings. Registry publication and
fresh installation verification subsequently completed; no production service
has changed.

Publication required npm's browser authentication for the write operation.
The first attempt stopped when the headless host could not run `xdg-open`;
the retry used `--browser=false` and waited for the operator at npm's official
authentication page. The link was provided privately in the conversation and
is not recorded in Git. Browser authentication subsequently completed and npm
exited successfully with `+ @balababa/codex-mesh@0.7.1`, reporting that the package
is being processed. The first public version lookup returned 404; later public
availability and registry download/global/npx checks passed as recorded below.

## 2026-12-06 — npm 0.7.1 published and independently verified

Browser authentication completed and npm accepted the exact tested archive.
After registry processing, public metadata shows **0.7.1**, with `latest` set to
**0.7.1**. A fresh cache downloads the exact tarball; SHA-1, SHA-512 integrity,
archive/binary SHA-256 and Skill/manifest versions match the candidate. Fresh
isolated global installation and npx both run `codex-mesh 0.7.1`, show the new
project-scope help and use the verified packaged binary. All **15/15** registry
checks pass; temporary verification installations/caches are removed.

Evidence is retained under ignored `.mesh/release-071/`, including
`publish-accepted.json`, `registry-publication-poll.json`,
`registry-verification.json` and the **72/72** real-model compatibility result
against the unchanged original Hub 0.7.0. Users update npm, leave joined sessions
before changed setup, then rerun setup/doctor and explicitly rejoin. The ld Hub
requires no update or restart. No GitHub Release, Git push or daily service
upgrade was performed by this npm publication.

## 2026-12-06 — local enrollment recovery after website Node deletion (unreleased)

The user reported a new native thread could not leave Mesh and setup remained
deferred after website Node deletion and successful machine reauthorization.
Code inspection found three distinct causes: website deletion is Hub-local;
`agents()` includes reconciliation records for left/archived sessions but health
counted all of them as enrolled; and local leave waited for successful Hub RPC
before clearing the local joined bit. A newly opened unjoined thread cannot
leave some other original thread's membership.

Node health and source setup now use exact `sessions.joined=1` enrollment. The
new packaged `node-state` helper reads only the managed local Mesh database and
supports metadata-only idle checks of already enrolled IDs. Thus a new package
can safely upgrade an older running Node with false historical enrollment totals.
Doctor reports the actual local joined IDs and joined/archived/left counts.

Leave is local-first and idempotent, revoking project grants even offline. Known
left records remain available for best-effort Hub sync and reconnect publication;
an unknown native ID creates no record and is never advertised. Normal changed
setup still defers for joined or active work. Diagnostics include actual counts,
original thread IDs and the difference between Hub deletion and local membership.

`setup --reset-node` explicitly detaches old local memberships only after the
managed Node has no active work and enrolled native metadata confirms idle.
Unavailable, active, unknown or mismatched native responses prevent reset. The
original state directory is preserved in full; a fresh private directory prevents
prior identity grants/messages/create journals from carrying into the new Node.
Desired native sessions need explicit rejoin; no native histories are copied,
read, interrupted or deleted. A changed Node UUID gets fresh state after the
normal enrollment guard passes, even without explicit reset.

The saved-new-credential recovery test exposed an additional race: the old Node
reloads its token file on reconnect and could publish previous memberships under
the replacement credential. Browser setup now stages approved credentials until
admission and safely resumes approvals without reopening the browser. Recovery
from older clients' already replaced live tokens stops only the managed Node,
holds its state lock and leaves exact known local enrolled IDs advertised under
the replacement Node over the existing authenticated WebSocket. No management
credential, Hub update or native thread enumeration is needed.

Formatter, warning-denying Clippy, release build and npm syntax checks pass.
Workspace tests pass **69**, with **1 opt-in ignored**; npm tests pass **33**.
The exact final candidate passes **23/23** original-archive recovery checks,
including forced republication under an already replaced credential, and
**72/72** real browser/systemd/process/MCP/model regression checks. Both runs use
the unchanged original Hub 0.7.0 executable. Exact scope and gaps are recorded in
`docs/TEST_REPORT.md`. The original published 0.7.1 tarball remains unchanged;
the candidate is stored separately under ignored `.mesh/node-recovery/` and has
not been published. Hub business logic, schema and protocol are unchanged; the
existing Hub 0.7.0 requires no update. No production/daily service was changed,
and no claim is made that LEGION has already recovered.

## 2026-12-06 — npm 0.7.2 release preparation

The user authorized publishing the local membership recovery fix as npm 0.7.2.
Rust, lockfile, npm, Skill and current installation guidance now identify 0.7.2.
The original published 0.7.1 archive is preserved for legacy recovery testing.
The exact archive contains 14 allowlisted files; its SHA-256 is
`5e7c1a19d446faf795850baafe8f146774728e2056f654242c055c9bf5003e4b` and its
binary SHA-256 is `47e75fd266a0c07a0dbdc1012fd082db46252a581152281a2ce4b1ee4fc21b17`.
Cargo fmt, warning-denying workspace Clippy, release build and 69 Rust tests
(one opt-in test ignored) pass; npm has 33 passing tests. Real isolated checks
pass 23/23 previous-0.7.1 recovery cases and 72/72 browser, managed-service,
MCP and real-model regressions with Hub 0.7.0 unchanged. npm publish dry-run
matches the verified archive. Registry publication and independent public
install verification are the remaining release steps.

The production Hub does not require an update. No Hub deployment, Git push or
GitHub Release is part of this npm publication.

## 2026-12-07 — npm 0.7.2 published and independently verified

After the user completed npm login and the separate publication authorization,
`npm publish` exited successfully with `+ @balababa/codex-mesh@0.7.2`. The registry
initially returned 404 while processing; anonymous version lookup then succeeded.
Public metadata now reports version 0.7.2 and the `latest` tag points to 0.7.2.

All 17 independent registry checks pass. The downloaded archive matches the
previously tested release candidate's SHA-256, SHA-1 and SHA-512 integrity; the
embedded binary matches its manifest and tested binary, and the Skill is 0.7.2.
Fresh isolated global and npx installations run `codex-mesh 0.7.2`, expose
`setup --reset-node`, omit `--allow-dir` and contain the same binary. Evidence is
ignored under `.mesh/release-072/registry-verification.json` and its command log.

Recommended recovery on the affected host is upgrading npm to 0.7.2, then running
`codex-mesh setup --reset-node` and `codex-mesh doctor`. Reset still refuses active
or unverified native work, preserves previous local Mesh state and native Codex
threads, and requires desired sessions to rejoin explicitly. This publication
does not claim that LEGION has already recovered. Hub 0.7.0 stays unchanged;
there is no Hub deployment, Git push or new GitHub Release.

## 2026-12-07 — Legacy backend, native children and phantom Node fixes

Read-only host inspection confirms that `codex-mesh --version` reports npm 0.7.2
while global MCP and `codex-mesh-stock-node.service` still point to the preserved
0.1.0 stock executable. Its old configuration allowlists only the development
repository. Installing npm/removing a PATH symlink did not migrate that backend.
The original stock PID remains **2367010**; its exact local membership contains
zero enrolled and six left records. No private native histories were inspected.
The website's reported Node/request UUIDs both exactly match the local approved
enrollment record; authorization succeeded but the Node never completed setup.

Implemented:

- `setup --migrate-stock` recognizes only matching owned stock manifest/config,
  binary checksum, MCP identity/socket, marked Skill and managed systemd unit.
  It preserves the credential/state, privately backs up configuration/Skill,
  and stops/disables only the verified old Mesh Node after admission. It is
  resumable/idempotent and retains the explicit idle-only reset path. No manual
  directory configuration is adopted. Existing native clients must reload MCP.
- A stock backend's missing health interface is detected by its actual response,
  not its version. Fallback verifies metadata only for its known explicit members;
  active/unverified work and general health failures still fail closed. Doctor
  diagnoses old MCP/Node even alongside an incomplete browser authorization.
- `mesh_get_status` verifies the calling native thread is loaded and reports its
  own membership/connectivity without joining or exposing peers. Discovery,
  inbox and sending still require explicit join. The Skill directs explicitly
  delegated Mesh children to join with their own native ID, never a parent's.
- Hub discovery excludes unused credential reservations, including historical
  zero-activity browser rows. WebSocket admission alone does not imply presence.
  Genuine offline/legacy Agent-owning Nodes stay visible; hidden grants remain
  explicitly revocable by exact Node UUID. Unknown activity displays `—`.

Measured acceptance: Rust **71 passed, 1 opt-in ignored**; npm **39 passed**;
new-Hub real npm/systemd/browser/native-child matrix **98/98**; final-candidate
stock migration/interrupted-MCP recovery **33/33** and original Hub 0.7.0 matrix **72/72**;
web fixture **14/14** with **30/30** real Chromium assertions. Actual model-spawned
children performed status → own join → identity → cross-Node result/notify → leave;
the parent stayed enrolled. The final migration run covers the stricter metadata
re-snapshot and recovery when a pending migration's MCP still points to the exact
verified old adapter. The 98-check and Hub 0.7.0 runs precede only these isolated
migration-path tightenings; all use the same Rust runtime. Exact scopes/hashes are in
`docs/TEST_REPORT.md`, under ignored `.mesh/fixes-20261207/`.

This is source acceptance, not publication or production repair. No npm release,
Git push, GitHub Release, ld deployment or daily Node migration occurred. An ld
read-only SSH privilege probe confirms sudo still requires the operator's
password; no production Docker/SQLite access or credential deletion was attempted.
