# Measured test report

## 2026-12-07 — npm 0.7.3 and GitHub Release publication verification

The authorized publication is complete. npm returned
`+ @balababa/codex-mesh@0.7.3` with exit 0 after the user completed browser
authorization. The first attempt to open a browser on this headless host failed;
the replacement command used `--browser=false`, without changing authentication
requirements. The registry initially returned 404 while processing, then exposed
0.7.3 on visibility attempt 7. After npm accepted publication, no republish or
dist-tag-only workaround was used during registry propagation. `latest` now
points to **0.7.3**.

| Independent publication check | Result | Ignored evidence |
| --- | --- | --- |
| Public npm metadata, SHA-1/SHA-512 integrity, downloaded archive/binary/manifest/Skill, fresh isolated global and npx installations | 19/19 | `.mesh/release-073/registry-verification.json` |
| Public/latest GitHub Release, exact asset set, anonymous binary/checksum downloads, executable version, remote tag commit and fix ancestry | 10/10 | `.mesh/release-073/github-verification.json` |

The public npm archive has SHA-256
`c73653e1aee20e013ad7261e63074bc83a600a993c5ce482368af49fbc95fbc1`,
identical to the 99/99 new-Hub and 72/72 original-Hub test candidate. Both fresh
registry installs report `codex-mesh 0.7.3`, expose `--migrate-stock` and
`--reset-node`, omit `--allow-dir`, and contain the matching binary and Skill.
Only temporary prefixes/caches were used; the daily CLI/Node/MCP was not migrated.

GitHub Release `v0.7.3` is public/latest at
`https://github.com/CBalaa/codex-mesh/releases/tag/v0.7.3`, published at
**2026-12-07 06:57:51 UTC**. The annotated remote tag resolves to release commit
`3c84acb3e62dbc85ca9316ecde8580a4d79c5320`, which includes fix commit `45bd79d`.
Two assets are attached: `codex-mesh-0.7.3-linux-x86_64-gnu` and its `.sha256`
sidecar. Anonymous downloads match the candidate binary SHA-256
`8e2e5ae9f64cd72e5f20e74c025903b9e3e44be068974ca85d3c562760390e69`;
the downloaded executable reports 0.7.3. No container image was published.

This is publication, not production deployment or daily-host recovery. The old
stock service remains active at PID **2367010**. On a verified legacy stock
installation, the operator still needs `setup --migrate-stock`, followed by doctor
and a supported MCP/client reload; active/enrolled-work guards remain. Hub 0.7.0
is compatible with the npm client, but hiding unused browser-authorization Nodes
and fixing unknown activity dates requires deploying Hub 0.7.3. No ld service,
production state, credentials, native Codex daemon or unrelated process changed.

## 2026-12-07 — Exact 0.7.3 npm/GitHub release candidate

The user authorized npm and GitHub publication. All versioned Rust/npm/Skill
metadata and current install instructions target **0.7.3**. The following results
are for the exact new archive, not the earlier source-version 0.7.2 candidates or
the published 0.7.2 package. Publication and downloadable-release checks are
still pending at this candidate checkpoint.

| Check | Result | Ignored evidence |
| --- | --- | --- |
| `cargo fmt --all --check` | Passed | `.mesh/release-073/fmt.log` |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed | `.mesh/release-073/clippy.log` |
| `cargo test --locked --workspace` | 71 passed, 1 opt-in native test ignored | `.mesh/release-073/rust-tests.log` |
| `npm test` | 39 passed | `.mesh/release-073/npm-tests.log` |
| `cargo build --locked --release` | Passed; binary reports 0.7.3 | `.mesh/release-073/build.log` |
| `npm run pack:release` and exact archive allowlist/version/checksum checks | 17/17; 15 regular allowlisted files | `.mesh/release-073/artifact-verification.json` |
| `npm publish --dry-run --access public` against the exact archive | Passed; integrity matches tested archive | `.mesh/release-073/publish-dry-run.json` |
| New Hub 0.7.3, real stock migration/systemd/browser/native/model/child matrix | 99/99 | `.mesh/release-073/native-migration.json` |
| Original Hub 0.7.0, native/model/child compatibility matrix | 72/72; Hub unchanged | `.mesh/release-073/hub-070.json` |
| Rebuilt Hub web/HTTP/WebSocket fixture and real Chromium dashboard/accounts | 14/14 plus 30/30 browser assertions | `.mesh/release-073/web.json` |

Archive `artifacts/npm/balababa-codex-mesh-0.7.3.tgz`:

- SHA-256: `c73653e1aee20e013ad7261e63074bc83a600a993c5ce482368af49fbc95fbc1`.
- npm integrity: `sha512-lTXD4sXRUHSV9Bvlas9HcgmZsfsxNo0I0Ha4DLKzO7rQBJEl1orGt2PXuR3gz3loXGoNWEcRs8IRkpVNcWyaqQ==`.
- Bundled/release binary SHA-256: `8e2e5ae9f64cd72e5f20e74c025903b9e3e44be068974ca85d3c562760390e69`.
- Original Hub 0.7.0 SHA-256: `3293c30528418fbede3074fe0ecae2beb0ac5e68b192c69991268426eefc0c90`.

Both native matrices install the same archive through isolated global npm and
npx paths, attach only to new isolated ordinary Codex **0.174.0** daemons, and
use real **gpt-6.1-sol** inference. Actual model-spawned children perform status,
own explicit join, identity, cross-Node messaging and leave; their parents remain
enrolled. This is native child identity, not a copied/fabricated enrollment.
The 99-check matrix also reproduces the genuine legacy 0.1.0 allowlist error,
retains the original PID when migration is deferred, verifies private backups,
credential/identity/state preservation, switches only its test-owned stock unit,
joins the same previously rejected thread, and repairs interrupted old-MCP
registration without restarting the new Node or owning Codex daemon. Browser
approval and rejected-credential reauthorization run in actual Chromium.

Reproduction commands use `.mesh/venv/bin/python scripts/probe-npm-install.py`
with `--tarball artifacts/npm/balababa-codex-mesh-0.7.3.tgz`, `--subagents`,
`--model gpt-6.1-sol` and `--timeout 240`. The new-Hub run additionally selects
`--systemd --browser-enrollment --stock-binary <preserved-stock-0.1.0-binary>`;
the old-Hub run instead uses `--hub-binary .mesh/release-071/hub-0.7.0`.
Browser probes select the locally installed Playwright module through
`CODEX_MESH_PLAYWRIGHT_MODULE`. Each run needs a new private `--evidence` path.

Scope: two logical Nodes on one host, not new cross-machine/TLS/Docker or
additional-platform acceptance. The web-only fixture uses synthetic owned Node
transport; native Node behavior is verified separately. No daily service or
production Hub was upgraded. The daily original stock service remains PID
**2367010**. The client works with Hub 0.7.0, but the website/discovery fix needs
a deliberate Hub 0.7.3 deployment. Same-major compatibility is unchanged.

## 2026-12-07 — Unreleased legacy/subagent/discovery regressions

The new source fixes three reported issues; it does **not** describe the public
0.7.2 package or claim the user's running services have already been repaired.
Source versions remain 0.7.2 for isolated candidate tests; no version was published.
The older release and acceptance sections remain historical evidence.

### Read-only diagnosis

`.mesh/fixes-20261207/live-diagnosis.json` records the npm CLI at **0.7.2**, global
MCP adapter at **0.1.0**, and unchanged original stock Node PID **2367010**. Exact
local membership is **0 enrolled, 6 left**. The reported unexpected browser
Node UUID and request UUID both match the local staged approved enrollment.
No token/digest/claim secret or private native history is printed in this evidence.
The old stock backend, not current session-derived scope code, emits the literal
canonical-allowlist rejection. The website entry is that unfinished authorization's
Node reservation, not a native Agent (it contains zero Agents).

### Commands and results

| Check | Result | Evidence |
| --- | --- | --- |
| `cargo fmt --all --check` | Passed | Current source |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed | Current source |
| `cargo test --locked --workspace` | 71 passed, 1 opt-in native test ignored | `.mesh/fixes-20261207/rust-tests.log` |
| `npm test` | 39 passed | `.mesh/fixes-20261207/npm-tests.log` |
| Real npm/global+npx, stock migration, systemd/process, browser authorization/reauthorization, native MCP/model/child and project-scope matrix with updated Hub | 98/98 | `.mesh/fixes-20261207/native-migration-4.json` |
| Final-candidate stock migration, interrupted-MCP recovery and repeated setup/doctor | 33/33 | `.mesh/fixes-20261207/migration-final-2.json` |
| Pre-recovery-tightening candidate native/model/child matrix with original Hub 0.7.0 | 72/72; Hub unchanged | `.mesh/fixes-20261207/hub-070.json` |
| Real isolated web/HTTP/WebSocket fixture | 14/14 | `.mesh/fixes-20261207/web-final.json` |
| Real Chromium dashboard/accounts/authorization assertions | 30/30 | `browser_checks` in the same web evidence |

Native integration uses unmodified owning Codex **0.174.0**, real provider
inference (`gpt-6.1-sol`), new isolated `HOME`/`CODEX_HOME` and private test Nodes.
Only fixture threads are created/read. Authentication/provider settings are
referenced read-only; no daily daemon is restarted, session imported or history
copied. Web acceptance uses a real Hub/browser with fixture-owned synthetic Node
transport; the actual native Nodes and child identities are verified separately
by the model matrices. No production credentials or services are used for them.

Migration reproduces the exact rejection with a copy of the genuine stock 0.1.0
binary. An enrolled fixture defers migration before backup/config/service changes
and retains the exact old PID. After explicit leave, the same previously rejected
native thread joins successfully on the migrated Node. Identity, credential and
state are preserved, the old Skill/config backup is private, only the unique
fixture stock unit is disabled, repeated migration keeps the new PID, and the
owning daemon survives. A simulated interrupted pending migration with the exact
old MCP registration repairs itself without restarting the new Node; disabled,
unmanaged or checksum/backup ownership mismatches cannot qualify for this recovery.
General health failures do not qualify for the missing-
interface fallback; unknown ownership, checksum, identity, socket, marker,
permission and symlink mismatches are rejected by npm regressions.

Actual model-spawned native children use status without joining, then explicitly
join, identify themselves, send a uniquely marked cross-Node result/notify and
leave. Native parent/source metadata confirms they are real children. Sender ID
is the child, never the parent; tool-call order is verified; leaving the child
preserves parent membership and removes only the child's advertisement. Unjoined
status reveals no peers, discovery still requires join, and random unloaded IDs
cannot query status. Rust tests also reject model-supplied parent/sender identities.

Web acceptance verifies that authenticated unused browser approval and a socket
without hello create no visible machine, actual hello supplies the display name,
registered offline Nodes remain visible, missing timestamps never show 1970, and
an exact hidden reservation can still be explicitly revoked. No schema migration,
bulk deletion, allowlist-to-`/` workaround or native permission relaxation is used.

### Artifact scope and remaining gaps

Final local candidate archive SHA-256:
`1091f641b787dd0f479c529e7c3a758b6cf293517be18267d9b81826c93e01d0`.
The 33-check final stock migration/interrupted-MCP recovery used this exact archive.
The Hub 0.7.0 matrix and earlier 32-check migration used archive
`71a5ca2ee1090890a7c18218f915385349f37719ae3cdea2afbd315a0cd2b27e`,
before only the added pending-migration recovery of its verified original MCP.
The 98-check new-Hub matrix used archive
`839d7e3e8be25a7b967b9205cb440683d79d8d36c924429f71f31fd2ea9cb4a1`,
before the legacy-fallback membership re-snapshot and pending-MCP recovery
tightenings; the 33-check final migration rerun covers both changes. The shared tested Rust
binary SHA-256 is
`93ddb06b442cdf1f262a49ce87a8984a5b492eb0b77432d5323d90ed1772eccf`.
The original published archive is preserved unchanged at SHA-256
`5e7c1a19d446faf795850baafe8f146774728e2056f654242c055c9bf5003e4b`.

Earlier unsuccessful fixture runs remain in the same ignored evidence directory:
the first attempted resume before the test thread had a persisted native turn;
subsequent runs exposed the stock backend's absent health operation. The fixture
now creates genuine harmless turns, and product migration verifies exact native
membership metadata rather than bypassing the health/admission guards.

The standard Rust suite still ignores its opt-in native runtime test; real native
coverage above is separate, not a claim that every Codex frontend/version or the
user's already-open side conversation was exercised. Reloading native MCP clients
and upgrading the affected daily Node remain operator/release steps. The live
Node/MCP/Skill, pending authorization and installed Codex remain untouched. The
new client works with Hub 0.7.0, but the website/discovery fix requires updating
the Hub. ld sudo requires an operator password, so its production database was
not inspected or edited. No npm publish, Git push, GitHub Release or production
Hub deployment occurred during this work.

Current scope, **2026-12-06**: the user-authorized 0.7.0 npm/GitHub release is
published and independently verified, with daemon interface probes and same-major
Hub compatibility (protocol 1, including 0.x). The 0.6.0 multi-account isolation,
password login and invitation-only registration remain. The final dated sections
distinguish source acceptance, release acceptance and publication verification.
The standalone management TUI
launcher remains removed; Hub/web, Node, ordinary Codex MCP/Skill and native
routing infrastructure remain. Earlier TUI runs are historical evidence and do
not describe current command availability.

The initial cluster status below was recorded on **2026-12-04**. This report
separates measured native/runtime capabilities from full project acceptance;
unverified items are not passed by inference.

Initial cluster runs: **15:05–15:07 UTC**, with earlier model/recovery runs below. The complete native runtime
package passed the final merged TUI slash/diff PTY checks and a real offline
enqueue wake/reconnect test in addition to model-to-model communication, remote
creation/idempotency/follow-up, peer/native renaming, and recovery/security checks.
Earlier failed runs remain documented below and preserved as evidence.

## Acceptance status

| Test | Current evidence | Status |
| --- | --- | --- |
| A — Node discovery | Real ali Hub and ascend/gpuplct Nodes; authenticated discovery, actual host/home/CPU/allowlist metadata and loopback listener verification | **Passed for initial deployment** |
| B — Existing Agent join | Loaded/restart restore verified on both versions; isolated saved-original restore and shared-backend join preserve ID/history/name/cwd/policies. Opted-in native existing-session tool attachment and actual isolated Node/Hub tool calls, messaging and rebind are also verified | Identity/history and original-session tools verified within the documented native ownership scope |
| C — Bidirectional Agent tools | Actual A/B native callback records, authentic B result envelope, exact same message consumed by A and understood result/nonce; fresh-recipient automatic request turn succeeded with correlated native output | **Passed on complete patched native package** |
| D — Remote create | Real A model creates gpuplct C twice with same key/ID; C sends an authentic follow-up consumed by A, and native ID/cwd/creator are verified | **Passed** |
| E — Bidirectional rename | A model's peer rename changes B's native name; native `/rename` persists and syncs to Hub; native API/Mesh renames and restart persistence also verified | **Core bidirectional rename verified** |
| F — Global native command center | Final deployed-package PTY checks passed local/global views, remote Project groups/details, selection/Enter, `/mesh` reads, `/status`, successful `/send` delivery and `/spawn` creation, rendered fixture `/diff`, and no model turn; earlier real model-turn/rename checks and raw approval/interrupt probes remain separate | **Core TUI and shortcuts verified; wider native feature matrix remains** |
| G — Disconnect/recovery | Real offline notify survives Hub restart and reconnect without wake; a separate real enqueue sent while B was offline persisted once, woke B after reconnect, completed one native result turn, and did not replay after a second Node restart | **Core recovery verified; ambiguous crash timing remains** |
| H — Security/native compatibility | Real HTTP/WS 401, controller 409, forged operator sender denial, destination path/create/fs denial, disabled fs mutation, mapped human approval denial and notify dedup/no-wake verified; additional ACL/stress/native UI combinations remain | Measured security boundaries verified; broader matrix incomplete |

## Final Rust workspace and artifact export checks

The latest Rust workspace run passed `cargo fmt --all --check`, Clippy with
warnings denied, `cargo test --workspace --locked` (**34 passed, 1 ignored**),
and `cargo build --release --locked`. The ignored test requires a separate
normal-auth native App Server and is not counted as a pass. The pinned merged
native source passed its 331 protocol/schema tests (one ignored), 5 focused TUI
tests, 24 command-center tests and protocol/App Server/TUI Clippy with warnings
denied. Fresh 70-file patch replay verified the official baseline. Its helper
still uses the version-matched public official package because the source V8
binding download was unavailable; file hashes are retained in native package
provenance.

The deployed Hub/Node test build opted in to artifact export only for dedicated
private Node directories; defaults remain disabled. Downloaded synthetic test
fixtures from both Nodes using the real CLI, checked exact bytes/SHA-256/size and
mode `0600`, rejected traversal and refused to overwrite an existing output.
The reader rejects symlinked path components/files, non-regular files, permissive
ownership/modes and oversized or changing files via descriptor-relative opens.
Evidence is `.mesh/cluster/manifest.json` (`artifact_exports_enabled`) plus the
command outputs captured during this final turn.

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

## Genuine cluster communication, creation and rename acceptance

The fresh acceptance run at **12:58:00–12:59:59 UTC** exited 0 with all **17**
recorded checks true. It used the complete isolated native runtime package,
including `codex-code-mode-host`, and these exact deployed artifact hashes:

| Artifact | SHA-256 |
| --- | --- |
| Mesh binary | `cb4debe32e14fefc00638b1fc49abf3ecbe25a56df5343227fbf1cb2564624ce` |
| Native Codex binary | `5f77600b6427fece9b3fd2ebdd5c842a9f37314f115bf9f486b6215d33f116b0` |
| Complete native runtime package | `466ea99ff1b70a5343f20fa8c88be9800c6b15ca1935f2f0a7cc38835a530fbf` |

The real project-owned native Sessions were:

- A on ascend: `01a24122-0e97-79b2-a129-768f159d2b21`.
- B on gpuplct: `01a24122-afc4-7fa3-86e0-d2429088d2b7`.
- C created by A on gpuplct: `01a24123-461d-7b91-93e1-5ac9c17519b8`.

For **Test C**, A used actual model-callable `mesh_list_agents` and
`mesh_send_message`, B automatically processed the request and called
`mesh_send_message` with its real result, and A consumed that exact result through
`mesh_wait`. Native callback records exist for both Agents. B's authenticated
result envelope had message ID `d5748da7-fc8b-445f-8c77-02cb914ce090`; A's actual
tool output contained that same message ID, then its model reported the expected
437 and nonce. A numeric answer alone was not accepted as communication proof.

For **Test D**, A's model called remote creation twice using the same stable
request key and received C's same real native Session ID. C's model sent an
authenticated follow-up to A, which consumed and understood it. The target cwd,
native identity and creating Session attribution matched the real gpuplct test
environment. Operator-only duplicate-create evidence remains separate.

For **Test E**, A's model renamed B through a real Mesh tool; a native read on B
verified the actual task name. A subsequent native name change synchronized to
the Hub, and another Mesh rename changed B's native name. The recovery run below
also verified those names survived Hub/Node restarts. A create outside the remote
directory allowlist was rejected as a real destination check.

Evidence is `.mesh/cluster/acceptance-evidence.json`, archived separately as
`acceptance-evidence-ABC-delivery-passed.json`. Both the earlier orphan-output
protocol failure and the missing-runtime-helper failure remain preserved and are
not replaced with manufactured successes. The complete package/correlated native
output path supersedes those failures for this fresh successful run.

## Earlier acceptance failures and their scope

The first genuine cluster acceptance run started at **11:54:26 UTC** and, while still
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
The original failure remains in `acceptance-evidence-fresh-output-failed.json`. This recipient
history contains the invalid orphan output and must not be reused for a clean
protocol retest. The later successful fresh run above uses a correlated native
output extension and a complete runtime package; it does not repair or reuse this
failed recipient's history.

A second fresh run at **12:49:41–12:50:33 UTC** failed because the isolated native
installation was missing the sibling `codex-code-mode-host` runtime helper. A
reported numeric answer/nonce was insufficient: the native callback check found
no genuine Mesh tool records and correctly failed. Neither Agent sent the
required peer request. Evidence is retained in
`acceptance-evidence-helper-missing.json`. Installing and verifying the complete
runtime package resolved that deployment defect for the later successful run.

## Real recovery and security acceptance

At **13:01:20–13:02:00 UTC**, `acceptance-recovery.py --run` exited 0 with all
**22** checks true against Mesh SHA-256
`cb4debe32e14fefc00638b1fc49abf3ecbe25a56df5343227fbf1cb2564624ce`.
Before service interruption, authoritative native status reads found every known
project Session idle or unloaded. Only the project gpuplct Node and project ali
Hub user services were stopped/restarted; all services were restored afterward.

Agent A's actual model made **two distinct completed native callbacks** to
`mesh_send_message` using the identical stable message ID
`mesh-recovery-5fa03875d28343e6bf518b19d2a1c134`, with `message_type=result` and
`delivery_mode=notify`. The tool results bound the actual A sender to B, and the
second call returned `duplicate:true`. The operator did not impersonate a sender.

With gpuplct stopped, one durable Hub row existed at `hub_received` and no target
delivery row existed. After a real Hub stop/start, that same pending row/content
hash and Agent IDs/names survived. Once gpuplct reconnected, the stage advanced to
`node_received`, explicitly **not** `processed`. The destination had exactly one
durable row, `turn_id:null`, `wake_counted:0`. A further ordinary Node restart and
inbox replay still produced one copy, with no new B model turn. B's canonical
native history remained
`021eb05abf2ae3ec51c9d1c54ba91ab09ba2eed0700199f64fe6dbfdf14115ff`.
Both Nodes registered new connection generations; native IDs/names survived.

While the Hub was actually stopped, an independent ordinary installed native
Codex App Server completed a genuine local model/dynamic-tool turn on Session
`01a24125-6d52-7770-8c4d-10b82e7f0ebe`, with read-only/on-request safety,
20 streamed Agent deltas, trusted matching caller identity, and original-ID/history
preservation after child restart. This verifies local native inference remains
usable during Mesh infrastructure downtime.

Real negative checks returned HTTP **401** for an unauthenticated request, refused
an operator attempting to forge an Agent sender, refused a native read outside
the destination allowlist, and refused a disabled native filesystem mutation
method. No live Node credential was used to fence a connection. Approval/WS
controller checks remain the separate genuine router procedure below.

Evidence: `.mesh/cluster/recovery-evidence.json` and
`.mesh/recovery-local-native-evidence.json`. These demonstrate durable
notification replay and deduplication; they do not prove every crash timing,
unbounded stress case, permission combination or exactly-once model execution.

## Actual patched native TUI evidence

The primary upstream-integration agent's real PTY test
`.mesh/native-tui-model.json` exited 0 with **17** checks true. Captured raw terminal
output and frame text verify native command-center styling/layout, simultaneous
local/remote tasks, local/global toggle behavior, exact remote selection and Task
Details, Enter into the native remote conversation, and a real composer prompt.
Independent structured native-history inspection proved exactly one new completed
model turn executed `hostname; pwd` on `plct-gpu` in the authorized gpuplct cwd and
returned the unique test nonce. It also verified actual native
`/rename Mesh native TUI renamed acceptance` persisted after client exit and
synchronized to the Hub on Session `01a240ed-3734-7593-8b49-c017a0893a7b`.

A subsequent **11**-check no-model run,
`.mesh/native-tui-final-groups.json`, verifies the corrected left Project groups:
local `~/...` remains separate from
`gpuplct:~/gitproject/codex-mesh-test/workspace`, and the right Task Details shows
the same remote path. Exact-ID search, Enter, original native history and composer
also pass. Both JSON artifacts and their referenced `.ansi`/frame captures are
real rendered evidence. The native lifecycle and Git protocol checks below are
separate from rendered `/diff` or every possible model/permission UI setting.

## Real remote native lifecycle, Git and capability checks

At **13:23:03–13:23:07 UTC**, `acceptance-native-lifecycle.py` passed all **21**
checks, with zero model turns or service interruptions, against Mesh SHA-256
`8207621c7618e389d622d8df080e2b210dfc23e01c76186dcd44504d3d2f894f` and native
binary SHA-256 `5f77600b6427fece9b3fd2ebdd5c842a9f37314f115bf9f486b6215d33f116b0`.

- Native fork created actual new gpuplct ID
  `01a24139-83f4-7950-81f5-19991c14615d` with inherited exact history and cwd.
  It remained undiscoverable until explicit Mesh join. The original B Session's
  ID/name/cwd/history/model/safety policy remained unchanged.
- The fork selected actual available `gpt-6.2-sol` with `low` reasoning. Native
  read-only/no-network sandbox, human reviewer and `on-request` approval were
  maintained; a dangerous sandbox setting was rejected before application.
- Native archive moved the joined fork to the separate `archived` membership
  state and global native archive filter. Native unarchive restored the same ID,
  Task Name and exact history to normal discovery.
- The fork's cwd was changed to its own fixture under
  `gpuplct:~/gitproject/codex-mesh-test/workspace/native-lifecycle-ffd1b488aafe`.
  Native `gitDiffToRemote` returned the exact remote commit base and change;
  its SHA-256 `426f6cea576c717f3d67dbe92e4f9844be4c62a415d2e440e82e88655de00478`
  matches Git's independently observed remote diff. Native file reading matched
  the target file hash, and an outside-allowlist diff cwd was denied.
- Both real Nodes reported OS, architecture, actual CPU count and memory, local
  software versions, allowed directories, tag lists, 11 available models each
  and four concurrent turns of capacity. Accelerator runtime was explicitly
  `not_probed`; these descriptors do not establish working GPU/NPU drivers.

Evidence: `.mesh/cluster/native-lifecycle-evidence.json`. The earlier run during
the staging/deployment transition passed 15 checks against the old backend but
failed native archive metadata synchronization. It is preserved as
`native-lifecycle-evidence-old-backend.json`; the newer deployed artifact passed
the full procedure. These are actual native RPC checks. The fork/fixture is ready
for the independent rendered TUI `/diff` check, which this evidence explicitly
does not claim (`actualTuiDiffTest:false`).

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

## Shared-backend privacy boundary

A source audit found that forwarding every notification from a shared native
backend could expose unjoined Session events. Node and Hub now filter native
events by explicitly enrolled Session ownership, and an external Node leaves
unjoined approvals and non-Mesh tools to their original frontend. The following
real probe verifies this fix independently of the deployed cluster evidence.

At **13:10:46–13:11:00 UTC**, the isolated shared-backend procedure with
`--privacy-turn` exited 0 with all **20** checks true against Mesh SHA-256
`e6a9a927cf6b57a95e57990d66fc642625867ca67a4a11e80bc487b5b48e860d`
and installed native Codex 0.173. It created its own unjoined native Session
`01a2412d-c287-77c2-a998-1057cd3d95d1` and ran exactly one harmless genuine model
turn. The original frontend's distinct `original_host_probe` dynamic tool received
the trusted matching native thread/call ID and was answered successfully; one
real command approval reached the original frontend, was declined and resolved.

Throughout that unjoined turn and native rename, a live authenticated Hub
WebSocket subscriber received **zero** events containing the unjoined ID,
private task name/nonce, conversation content or approval. Discovery never
advertised that Session. After explicit enrollment of the earlier original test
Session, the same subscriber received its joined native event, proving the
subscriber/filter path was working. The original saved-ID/history/safety and
external-runtime lifecycle checks also remained true. All owned processes were
reaped after the privacy turn was confirmed terminal; no deployed cluster service
or real private Session was touched.

Evidence is `.mesh/existing-join-privacy-evidence.json`. The preceding run had
already measured the same 20 checks successfully but its harness failed while
closing the Hub observer's WebSocket because no close frame was echoed. Its
failed aggregate is preserved as
`existing-join-privacy-evidence-close-failed.json`. Client close handling and the
cleanup `finally` path were corrected, every recorded old PID was verified
terminal, then the scoped isolated procedure was repeated to verify cleanup and
produce the successful evidence above. This privacy test is independent of the
existing-thread tool attachment evidence below.

## Genuine existing-session tools and callback ownership

At **13:19:40 UTC**, `scripts/probe-existing-mesh-tools.py` passed all **19**
checks using a separately packaged native CLI, SHA-256
`5f4a26da88e8cf164c20000f5ab57e769806dc98f64bc4e007014a506dbd3ddf`,
including its adjacent runtime helper. The probe first ran a real model turn
and original dynamic tool on native ID `01a24135-e689-7e33-818a-397c3be10652`.
After the experimental Mesh join on that same loaded App Server, the exact prior
history hash, native ID/name/cwd, and approval/sandbox policy remained unchanged.
The real model still used its original tool and original developer marker, and
also called `mesh.mesh_whoami` with native caller, turn and call IDs. The original
frontend did not receive the reserved Mesh callback. A competing owner and an
arbitrary policy parameter were rejected. A separate same-home native process
was refused a second writer while the actual owner was live.

Disconnecting the Mesh tool host and rebinding during a pending callback resolved
the same original turn without replay. After the owned native server exited,
explicit same-ID restore preserved the complete just-recorded history, and both
original and Mesh tools genuinely worked after restart. Evidence:
`.mesh/existing-mesh-tools-native-safety.json`. A separate no-inference run with
the host flag omitted verified no advertised capability, a rejected join, and
unchanged native metadata (`.mesh/existing-mesh-tools-host-optin-negative.json`).
The earlier unpackaged CLI attempt did not invoke tool callbacks because it lacked
its native helper; that failed result remains in `.mesh/existing-mesh-tools-native.json`.
These results validate native attachment, not the three-host Test C.

At **13:22:16 UTC**, `scripts/probe-existing-node-tools.py` passed all **16**
checks using that native binary SHA and Mesh SHA-256
`8207621c7618e389d622d8df080e2b210dfc23e01c76186dcd44504d3d2f894f`.
It ran an original model/tool turn **before** creating the isolated Hub and Node,
then used `mesh.join_agent` to attach Node to that same privately authenticated
Unix App Server. Original thread `01a24138-4a0f-7c22-bb36-35ae7d27684f` kept ID,
name, cwd, exact history and native safety settings. The real model called
namespaced `mesh_whoami`, `mesh_list_nodes`, and `mesh_send_message` through the
actual Node and Hub. The real peer `01a24139-09a8-76d3-8984-9c2e49c20c55` received
an attributed notify without a new inference turn. The original tool continued
to use only its original frontend. Restarting **only the Node** preserved the
native server and prior history; a subsequent genuine model callback was rebound
to the restarted Node. All isolated test processes were reaped. Evidence:
`.mesh/existing-node-tools-evidence.json`. No deployed test service was restarted
for this isolated procedure.

At **13:32:57 UTC**, the same genuine isolated procedure passed all **16** checks
again with the merged native package SHA-256
`4630223be8814b051fa28450458887a155cb278d60c3b4b31431ba153a84746f` and Mesh SHA-256
`62c71d6f4e49dd52fbf130dd410c9fa4c402783b97a38078ba4bcc5c3c336a62`.
Original native ID `01a24142-1133-7cb3-b934-e946ac555590` and notify peer
`01a24142-7161-7d91-9766-4ff705ee6f39` were distinct fresh sessions; all prior
identity/history/safety, real tool, privacy, rebind, and cleanup assertions were
true. Evidence is `.mesh/existing-node-tools-final-evidence.json`.

Two focused native App Server unit tests also passed callback target, response
ownership, existing-tool routing and rebind semantics; these deterministic tests
are separate from the real model/native/Node evidence above. Native App Server
and protocol Clippy with `-D warnings` exited 0 on the merged patch stack.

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

## Final merged native TUI and offline enqueue wake acceptance — 2026-12-04 14:34–14:41 UTC

Patch 0006 now carries the source-level `find_builtin_command` fix that lets the
router-enabled native TUI resolve `/mesh`, `/send` and `/spawn`; clean replay still
verifies all 70 touched upstream files against pinned commit
`fcff6f6317b59220fa4a928b10c8f75cc706960d`. The final native CLI was rebuilt as
Codex 0.173.0 and deployed separately on both Nodes with its version-matched
official helper package. It did not replace either system `codex` installation.

The real command-center PTY run `.mesh/native-tui-fixed.json` passed all
**20 checks** with deployed Mesh SHA-256
`6b20fe6f1b97356e575d7df77f7087e02cc628ef0bb39a137ea1d970301aedc9` and native CLI SHA-256
`07a060c8e6839215abde5fef387daedd8f0f95e2be820d00df4cb23c817da0e0`. It verifies local/global roster and remote Project
labels/details, exact remote Session selection, entering the native conversation,
`/mesh nodes|agents|whoami|inbox`, `/status`, `/send` and `/spawn` argument-error
help, and a rendered remote `/diff` pager containing the known fixture marker.
The slash reads did not add a model turn. `/send` and `/spawn` are verified here
for command resolution and safe missing-argument handling; this run did not send
a message or create an Agent through those shortcuts.

The new real three-machine acceptance `scripts/acceptance-offline-wake.py`
passed **16 checks** in 45 seconds. It resumed A's original test
Session without changing its ID/history; stopped only the managed gpuplct Mesh
Node; had A's actual native model call `mesh_send_message` once with a stable
`enqueue` request; and read-only SQLite observations found one Hub row while
offline and no target copy. After Node reconnect, B completed one genuine native
turn, understood the request marker and result, and sent an attributed result to
A. The delivery became `processed` exactly once with `wake_counted=1`. A second
managed Node restart left the delivery, turn ID and canonical B history unchanged.
Evidence: `.mesh/cluster/offline-wake-final-evidence.json`; new B turn
`01a24180-eb67-7703-a230-db49de0ee034`.

At that checkpoint the Hub/Node deployment was online at Mesh SHA-256
`6b20fe6f1b97356e575d7df77f7087e02cc628ef0bb39a137ea1d970301aedc9`. The final runtime package hash is
`01af81bdd0f32ed2f8e8cf0a6c29303abd1b02caad14b692d1997f63d65afb72`; its V8 helper is the matching official installed package
(`ce6427e9edfadc3bf1fbc0c60b4724eff534e4dabd1193185897c87ce5838da8`), not a
source-built helper.

The strengthened offline-wake harness passed another **16 checks** at
**14:50:25–14:50:56 UTC**, against the same deployed Mesh/native hashes. It
checks every page of gpuplct native session statuses before stopping the Node,
excludes all previous B turn IDs and asserts the delivery turn ID equals the
single new turn. Evidence: `.mesh/cluster/offline-wake-final-verified-evidence.json`;
new B turn `01a24189-c517-78b0-bace-0753916ef1ee`. The earlier success is retained.
The first attempt before explicit A resume was rejected with native `thread not
found`; it sent no request and cleanup restarted the managed Node. That failed
aggregate was overwritten by the successful run; its error is documented here,
not claimed to exist in a separate evidence file.


## ACL-fixed final deployment and successful TUI shortcut actions

A final review found that `mesh/control` checked only the outer `mesh.native`
grant. The fix maps every supported inner operation to its corresponding Mesh
grant and rejects it before a controller claim or Node forwarding. Unknown
operations fail closed. Two new unit tests cover helper grant mapping and the
real async dispatch path. The complete workspace now passes **34 tests with one
ignored**, formatter, Clippy with warnings denied and a release build.

A real isolated Hub HTTP probe (no Node or Codex process) passed seven checks,
including denial of six inner operations using a `mesh.native`-only client.
This is an actual HTTP authorization test with synthetic test credentials, not a
model or three-host acceptance. Evidence: `.mesh/native-acl-http-final-evidence.json`.

The fixed release was deployed only after every managed test session was idle or
unloaded. The final real PTY run passed **27 checks** against Mesh SHA-256
`17f3da9988c169765f09b804ee095d2f5bca7f79c322ab9f88197ebecc772f1d` and native CLI SHA-256
`07a060c8e6839215abde5fef387daedd8f0f95e2be820d00df4cb23c817da0e0`.
The tested and deployed hashes agree. In addition to roster, path, Mesh read,
status and rendered diff checks, `/send` delivered one authenticated ordinary
message from the remote fixture Session to an explicitly joined ascend test
Session. Native history proves the recipient did not start inference. `/spawn`
created one distinct joined gpuplct native Session with the exact allowed cwd
and creating Session attribution; its history has zero turns. This supersedes
the earlier validation-only shortcut limitation for these tested actions.
Evidence: `.mesh/native-tui-final-actions-verified.json`; spawned ID
`01a24198-5f82-7ed1-b442-45c7dd8c8865`.

The first action smoke failed because the harness sent Escape to the diff pager,
which requires `q`; shortcut text stayed in that pager. It created no Agent,
delivered no message and started no model turn. Its failed evidence and frames
remain in `.mesh/native-tui-final-actions.json` and companion files. The harness
now sends `q` and checks that the native composer is visible before further
input. Both the PTY and offline-wake scripts now refuse an existing evidence
path at startup so a rerun cannot overwrite prior results.


Final read-only deployment verification at **15:08:04 UTC** passed all seven
checks: Mesh hashes match the manifest on ascend/ali/gpuplct, native CLI hashes
match on both Nodes, both expected persistent Node IDs are online, and every
managed native Session is idle or unloaded. Connection generations were 20 on
ascend and 26 on gpuplct. Evidence: `.mesh/final-deployment-verification.json`.
The corresponding runtime state, credentials, terminal captures, databases and
build artifacts remain ignored by Git.

## Ordinary Codex MCP / automatic wake, 2026-12-05

Implemented and exercised real unmodified stock App Servers, real stdio MCP,
private same-user Node ingress and an isolated actual Hub. Ordinary model calls
supply `_meta.threadId`; selected original native IDs persist through explicit
join and wake. The test never attaches to or restarts the user's running daemon,
never reads unrelated histories and never changes installed Codex/configuration.

Final command:

```sh
.mesh/venv/bin/python scripts/probe-stock-mcp.py \
  --codex /home/chh/.codex/packages/app-server-daemon/current/bin/codex \
  --evidence .mesh/stock-mcp-final-verified-evidence.json
```

Final Mesh SHA256:
`714f0ca4ee99f4f4b17369daabf1a56a7c489ba2b2e10d78b7794cce2f45e078`.
Stock0.174.0 executable SHA256:
`3ad531ae35b6619a9a6545d8d337aefb6efe9a63c7595da813a2c1e837944c1f`.
**22 checks passed**, with all owned test processes reaped. Sender Thread ID
`01a2444b-2f67-78a0-83f8-6cdcaf7fd3db`, recipient
`01a2444b-3308-7250-808a-94b3b810a1d0`. Checks prove:

* No custom Mesh native capability on the stock backend; unjoined threads remain
  private until the original model explicitly calls real MCP join.
* Original native identity is used for whoami and actual attributed send.
* Sender model sends a request; idle recipient automatically wakes, computes
  37*41, replies1517 through actual MCP and completes; durable delivery reaches
  processed. The first request produces exactly one recipient turn in this run.
* Generated provenance header is in native history. Result/notify causes no
  automatic sender turn, preventing this probe's reply loop.
* Busy enqueue persists without steering the current turn and executes in a
  different next turn. An immediate steer bypasses already-queued backlog and
  targets the original held active turn. Separate steer uses the same expected
  native Turn ID and the original turn completes.
* Native approval/sandbox/permissions settings match before/after for both peers.

For busy tests the real model calls one harmless test-only dynamic tool whose
response the original test frontend holds/releases. This latch synchronizes the
active turn; MCP, Mesh transport, native queue/steer and inference are real. The
frontend grants only per-call Mesh MCP approval requests and declines execution,
file and permission requests; no approval-policy downgrade/persistent grant was
installed. This is not a real keyboard approval/interruption test.

Intermediate ordinary0.173.0 (`.mesh/stock-mcp-full-evidence.json`) and0.174.0
(`.mesh/stock-mcp-daemon174-evidence.json`) each passed21 checks on Mesh hash
`faad36d14cb7e3eafc32e346108e35781db35330a01eb9ff7a8c2c55f34aeb33`.
Those runs do not cover the final streaming-slot fix or queued-backlog priority.
The earlier15-check run is `.mesh/stock-mcp-third-evidence.json`, on hash
`24fceb2668f90a61b4ae1f1ab1c2a0851ffe238821db49595f4d8c517e342157`.

Retained failed runs:

* `.mesh/stock-mcp-first-evidence.json`: original test frontend rejected native
  MCP approval requests; tool-call existence alone was insufficient proof of join.
  The stronger harness verifies actual Hub membership and per-call approvals.
* `.mesh/stock-mcp-second-evidence.json`: harness assumed inbox object, whereas
  the service returned a list. The receiving task had started before cleanup;
  this is not a completed-wake acceptance.
* `.mesh/stock-mcp-final-evidence.json`: genuine native event burst exhausted
  Hub per-connection request slots and a read was rejected. Fixed by inline
  handling of authenticated `mesh.node_event` notifications with backpressure,
  preserving existing bounds and authorization. A real WS burst regression is
  included in the Rust suite. This failed run is not counted as pass.

Final local checks: `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets --locked -- -D warnings`,
`cargo test --workspace --locked` (**39 passed,1 ignored**), release build and
Python harness compile passed. No upstream native patch was changed.

Scope/gaps: two logical Nodes on one machine, not fresh remote-host acceptance;
no existing production/default daemon attachment; current three-machine deployment
not switched to this build; no automatic global MCP install. Stale-socket recovery
and exact-client-ID history reconciliation are implemented but not claimed as a
complete stock-path restart/failure matrix. Ambiguous cross-database insertion or
steer outcomes are not automatically replayed; no general exactly-once guarantee.
Only request enqueue/steer wakes opted-in threads, with bounded lifetime budgets.
See STOCK_CODEX.md for one-time host setup and the user-input-role tradeoff.

Artifact scope: the real-model run used the retained private fixture binary
`714f0ca4ee99f4f4b17369daabf1a56a7c489ba2b2e10d78b7794cce2f45e078`. The later release rebuild,
after test-only source additions, has SHA256
`0e6568f5507434687bb48c9c6945cd8bbc9dda7f3c461996975309ad7ccd13a2`. It is not byte-identical and
is not substituted into the earlier evidence. Production source did not change
after that successful run; the new burst/auth regressions passed in the workspace.
Neither artifact has been installed into the existing three-machine fleet.

## 2026-12-05 — Installed Skill/global MCP on ordinary daemon

Artifacts: `skills/codex-mesh`, `scripts/install-stock-skill.py`,
`scripts/probe-stock-install.py`. This unit changes instructions/install/probe/docs,
not production Rust. Actual installed Mesh Node/Hub SHA256:
`0e6568f5507434687bb48c9c6945cd8bbc9dda7f3c461996975309ad7ccd13a2`.
CLI 0.173.0, running managed native daemon 0.174.0. Neither executable/daemon was
replaced or restarted. Only the project-managed Hub restarted for its new
per-node credential/binary; all enrolled peers were checked idle first.

Final real evidence `.mesh/stock-install-verified.json`: **9/9 passed**.

| Check | Measured result |
|---|---|
| Skill discovery | Native skills/list forceReload finds exactly one codex-mesh Skill at the installed user path |
| No implicit join | Both new native threads denied Mesh identity reads before explicit join |
| Installed Skill | Explicit native skill input invokes global Mesh MCP join |
| Native identity | Node reports the exact new native recipient thread ID |
| Natural-language workflow | Real sender invokes join, list nodes, list agents and send |
| Automatic wake | Peer request wakes the recipient on the existing ordinary daemon |
| Real reply | Recipient invokes Mesh MCP and returns 19*23=437, result/notify |
| Inbox and leave | Sender model reads inbox and invokes leave |

The no-implicit-join check is performed once per new thread, hence nine checks.
Known new thread IDs: `01a24469-50a5-7340-9948-e25b04558f2b` and
`01a24469-50cf-7561-aecf-f2c5dbacbbc5`. Frontend approves only Mesh MCP calls;
execution/file approval requests are declined by the inherited probe client.
No per-thread MCP override or synthetic Mesh tool response. The stock Node database had zero joined threads afterward, but follow-up Hub
verification found one stale test advertisement. This nine-check run therefore
does not establish end-to-end leave cleanup. It led to the state-only update fix
and expanded final acceptance below.

First run `.mesh/stock-install-first.json` is **not** successful acceptance: actual
reply arrived, but the harness inspected inbox fields above their message envelope.
The run was interrupted, its test memberships cleaned up, the predicate corrected
and the probe rerun with a fresh evidence file/new threads. Both files are private
ignored runtime state. No claims of keyboard TUI testing or new cross-machine
ordinary-daemon deployment; remote gpuplct still uses its previous test Node.

Other validation: Skill quick_validate passed, installed SKILL.md byte-equals the
versioned source, MCP initialize and all eight tools verified, `codex mcp list`
shows Mesh enabled alongside preserved Notion. Python compilation passed.
`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D
warnings`, and `cargo test --workspace --locked` passed: **39 passed,1 ignored**.

## 2026-12-05 — Final three-entry build and membership cleanup

Final source adds the independent `agents` command and fixes the demonstrated
leave/state race. Task snapshots use `state_only=true`; Hub atomically ignores
them for unknown/left/archived members. Older Node binaries do not emit the flag
and need upgrade to get this fix. The earlier nine-check result did not include
Hub-side leave verification and is not substituted for this final run.

Actual final release, installed local Node/management executable and ali Hub
SHA256 all match:
`05ff87f480429f0aaa2a18904392aae402b6d57abdf763c1dfbc44a96b05f3b5`.
Immutable installation paths and mixed-fleet metadata are in private runtime
installation/manifest files. Ordinary Codex CLI/daemon and existing test Nodes
were not replaced. Only the managed Hub and separate stock Node restarted.

`.mesh/stock-install-final.json`: **10/10 real checks passed**, adding Hub-side
absence of the new test thread IDs after leave and delayed native events.
The same actual owning daemon used installed user Skill and global MCP, with no
per-thread MCP override. Real model request/auto-wake/reply again produced 437.
The known test IDs were
`01a24470-7788-7b01-930c-150025f853e0` and
`01a24470-8b4d-7d50-b4f8-83bba8cc4219`; they were explicitly removed from Mesh.
The native test frontend still approves only Mesh MCP requests and declines
execution/file approval requests. This is App Server integration, not a keyboard
TUI claim.

`.mesh/stock-product-final.json`: actual `codex-mesh agents --json` exactly matches
Hub's advertised IDs, **11 Agents**; three Nodes online; zero stock test sessions
joined; installed Skill bytes match the source; release/installed/remote digests
match. The default table was also run against that Hub, with native paths intact.

Final workspace **42 passed,1 ignored**. New regressions cover 501-row pagination
with authenticated loopback HTTP, terminal control/column injection, and late
state updates after leave/archive, foreign ownership and explicit rejoin. Formatter
check, all-target Clippy with warnings denied, release build, Skill validator,
Python compile and diff whitespace checks passed. No private histories or runtime
credentials committed; no push. Public TLS, generic fleet provisioning, remote
ordinary-daemon installation and keyboard TUI acceptance remain outside this unit.

## 2026-12-05 — npm 0.2.0 build and onboarding verification

Distribution package: @codex-mesh-local/cli@0.2.0 (unpublished placeholder).
The real unscoped npm name was already occupied (registry returned0.1.0); this
repository claims no ownership. No npm publish, remote Release or Git push.

Maintainer command `npm run pack:release` stages only allowlisted package files,
checks Rust/npm/binary/Skill version equality and calls actual `npm pack --json`.
Consumer install uses the resultant local tarball, with no Rust/source/build step.
Only Linux x86_64 GNU is shipped; Node24.19.0, npm11.17.0 and glibc2.35 were run.
Other OS/architectures/musl and glibc<2.35 are rejected by platform selection.

Final release binary SHA256:
`531429c37563df5f487b5813db4981c29151d94e030347e2b6051bb84cc442c9`.
Final candidate tarball SHA256:
`9fdcc0c86919ba1ec98c5c9b25887dc916667dbbcd01aea944a3e8476b3cc5a8`.
Tarball file: `artifacts/npm/codex-mesh-local-cli-0.2.0.tgz`, 5,672,823 bytes,
12 allowlisted files. Pack manifest/evidence remains ignored under .mesh/artifacts.
Installed fixtures retain immutable copies of their exact tested tarball; later
packaging does not substitute bytes into previous evidence.

New source tests: local credential issuance permissions/idempotence/conflicts;
new grant authentication against a running Hub object without restarting it or
enrolling a thread; npm unsupported platform cases, management saved/explicit
arguments and file modes; absence of install hooks/runtime build dependencies;
direct authenticated Hub access despite enabled Node environment HTTP proxies.
Rust suite:44 passed,1 ignored. npm suite:4 passed. Formatter/Clippy warnings-denied,
release build, Python compile and Skill quick_validate passed.

Real npm integration uses installed global CLI and npx from local tarball, two
new isolated HOME/CODEX_HOME native daemons using the existing stock0.174.0 managed
package read-only (CLI0.173.0), a new packaged Hub, freshly issued node/client
grants, default managed systemd Node A and explicit process Node B. Provider
configuration is copied only into private runtime; auth is referenced by private
symlink, never packaged or uploaded. No development thread/session enumeration.
Only model calls in known new test threads use read-only sandbox/on-request
policy; original probe frontend approves Mesh MCP calls and declines native
execution/file approval requests. There are no fake model/Mesh tool results.

Intermediate .mesh/npm-install-fourth.json passed36 checks and returned899 via
actual automatic wake and MCP reply. Its own retained tarball SHA256 is
84e3d08e3b1a3d12d545907785fcc4ddc986976932e3d57bce3672d86ecca8c4;
it is not substituted for the final candidate.

Failed runs are retained and not counted as acceptance:

- .mesh/npm-install-first.json: isolated test config used removed native
  approval_policy=untrusted; corrected to supported on-request plus read-only.
- .mesh/npm-install-second.json: setup incorrectly rejected native private
  rendezvous symlink; fixed to the existing Rust owner/two-parent/target checks.
- .mesh/npm-install-third.json: Python async-generator predicate bug after real
  send; cleanup native stop timed out. Only its known test daemon/startTicks/
  CODEX_HOME and child were verified and terminated, then the probe was corrected.
- .mesh/npm-install-final.json: pseudo-terminal driver sent defaults before
  successive readline questions, losing replies; the harness now answers each
  observed prompt. This was not successful interactive acceptance.

Packaged pagination .mesh/npm-pagination-final.json uses an explicitly synthetic
501-row authenticated HTTP metadata fixture (not claimed as actual native
Agents). Both --json and table traverse offsets0,500, return501 unique rows and
preserve native paths. Existing Rust authenticated loopback501-row regression
also passed. Real Hub acceptance separately checks the two actual native peers.

Final exact-artifact `.mesh/npm-install-final-verified.json`: **39/39 passed**,
tarball digest `9fdcc0c86919ba1ec98c5c9b25887dc916667dbbcd01aea944a3e8476b3cc5a8`.
All test state is private and isolated; no mock inference or tool outputs.

| Scope | Measured result |
| --- | --- |
| Release contents | Binary and versioned Skill in12 allowlisted files; no runtime/auth/history/database files |
| Global install/npx | npm install --global into an isolated prefix; local-tarball npm exec version and real MCP initialize/eight tools |
| Actual setup | New credentials issued after Hub startup; both ordinary isolated owning daemons discovered without restart |
| Background runtime | Default managed systemd Node A and explicit detached-process Node B; stable copied binaries outside npm cache |
| Repeat/interactive | Same setup retains PID; PTY interactive setup accepts saved defaults |
| Failed setup/recovery | Wrong-role management credential fails, leaves pending, doctor fails; correct rerun repairs it |
| Manager | Manager-only setup/doctor without local Node, saved agents configuration and explicit overrides |
| Privacy | Setup/doctor and MCP discovery leave Hub membership empty; no private histories read |
| Skill/native identity | Native skills/list discovers installed Skill; actual model explicitly joins via global MCP |
| Upgrade guard | Unchanged setup while joined retains Node; changed setup is deferred without replacing running process |
| Real communication | Native peer query/send, automatic wake and actual MCP result29*31=899 |
| Inbox/leave | Model reads inbox/leaves; after delayed events Hub has no remaining joined test IDs |
| Doctor failures | Unsafe token mode and pending installation fail with repair guidance; repaired configurations pass |

Native test IDs: `01a2448d-fe5b-71e3-aef3-62d63d2c56f0` and
`01a2448e-8267-7fb0-8851-0469df759026`. The local fixture systemd unit was removed,
process Node and private owning daemons/Hub stopped. Existing actual project
services, daily MCP/Skill and user Codex were not replaced. Exact tested tarball
is retained privately at the runtime path recorded in evidence.

Final packaged pagination evidence validates501 synthetic metadata rows over an
authenticated real HTTP socket, offsets0/500 for both JSON and table. It is
explicitly separate from the two real native Agents. The4 npm and44 Rust tests
passed (1 Rust integration test remains conditionally ignored; the separate
real-model npm acceptance above was actually run). Source prepack guard prevents
accidentally packing an incomplete source checkout; staging runs npm pack on the
actual distributable and strips source lifecycle scripts.

Remaining unverified scope: other platforms/architectures/musl, remote physical
host npm deployment, public TLS, keyboard TUI, an actual subsequent-version npm
upgrade/reboot persistence acceptance. The changed-configuration guard and both
service backends were exercised; future-version artifacts were not invented.
All39 real checks are on one physical host with two logical nodes. Native daemon
0.174.0 was actually exercised, not every patch in the guarded0.173/0.174 range.

## 2026-12-05 — renamed package acceptance

Current package: `@codex-mesh/cbalaa@0.2.0`. npm rejected the requested uppercase
`@codex-mesh/CBalaa`; lowercase registry lookup returned E404 (not a claim of
publish permission). No publish/push occurred. The preceding placeholder-package
39-check real-model evidence and its digest remain historical, not relabelled as
a run of this newly named archive.

New artifact: `artifacts/npm/codex-mesh-cbalaa-0.2.0.tgz`, 5,672,781 bytes.
SHA256: `2a8da736af8d49a0b854b310a636252f5f5a8d673b0658e59cb308f81288bbf9`.
Actual npm pack, package metadata inspection, isolated global installation and
local-tarball npx version execution passed. npm tests: 4 passed; whitespace check
passed. Evidence: ignored `.mesh/npm-cbalaa-smoke.json`. This change only renames
the package and updates documentation/Skill setup references; the Rust executable
is unchanged. No additional model inference or fleet changes were needed.

## 2026-12-05 — personal-scope artifact acceptance

Package: `@balababa/codex-mesh@0.2.0`.
Artifact: `artifacts/npm/balababa-codex-mesh-0.2.0.tgz`, 5,672,708 bytes.
SHA256: `caa6423ed72d18ffdd541054549ced29bd2234a22d8b262e965597567c3466d9`.
Actual npm pack, metadata/no-lifecycle-script inspection, isolated global install
and local-tarball npx version execution passed. npm tests: 4 passed. Evidence:
ignored `.mesh/npm-personal-smoke.json`. Rust binary is unchanged; earlier
real-model evidence remains attributed to its original archive. The prior
organization-scope publish attempt failed with `Scope not found` after auth;
this local acceptance does not claim registry publication success.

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

## 2026-12-05 — Hub web UI 0.3.0 and deployed ali checks

- cargo fmt --all --check: passed.
- cargo clippy --workspace --all-targets --locked -- -D warnings: passed.
- cargo test --workspace --locked: 45 passed, 1 conditionally ignored.
- npm test: 5 passed, including actual shipped dashboard script pagination 0/500
  over 501 synthetic metadata rows, hostile-text rendering and credential clearing.
- cargo build --release --locked: passed; deployed binary SHA256
  `83ff1768379f66447f45e933613a94d89c649ee0bca9adf13caea69714179eda`.
- Actual npm pack, isolated global install and independent-directory npx local
  artifact execution: passed, version 0.3.0. Tarball 5,678,930 bytes, SHA256
  `68affee7a42b54cd16c1e9274e1419ba193dd418df5402fbc07fcbbd17592687`.
- `caddy validate --config deploy/public/Caddyfile.example --adapter caddyfile`:
  valid configuration, on the local development host only.

Actual ali managed service upgraded with preflight joined-task-state check and
private rollback backup (unit + SQLite). Health reports 0.3.0; root serves the
embedded dashboard with CSP/frame/no-store headers. Joined rows before/after:
11/11. Existing three Nodes are online after reconnect. No model inference,
private-history read, new session enrollment or user Codex restart was involved.

Actual headless Chromium against ali via SSH-forwarded loopback: 11/11 checks
passed. Assets/security headers, unauthenticated RPC rejection, bad-token error,
valid management login, input clearing, empty browser storage/cookies, metadata-only
RPC methods, no page JS errors, 390px layout and disconnect clearing. Rendered
11 Agents and 3 Nodes from the existing real Hub. Evidence is ignored runtime:
.mesh/hub-030-deployment.json, .mesh/hub-030-browser.json,
.mesh/hub-dashboard-030.png and .mesh/npm-web-030-smoke.json.
Reproduction: set CODEX_MESH_PLAYWRIGHT_MODULE to an installed Playwright module,
then run `node scripts/probe-hub-web.mjs <trusted-origin> <private-manager-token>`.
The script never prints credentials or performs enrollment/inference.

Gaps: hostname/DNS not yet supplied, ali account lacks passwordless sudo for a
system reverse proxy/privileged ports, no live public TLS or domain WebSocket
acceptance, no 0.3.0 npm publication, no new native-model message roundtrip under
0.3.0. Existing cross-node connectivity and real read-only metadata were checked;
the earlier 0.2.0 model acceptance is not relabelled as a new-version run. Public
npm remains 0.2.0 and setup enforces an exact Hub/package version match: use the
local 0.3.0 artifact pending a deliberate release. Do not point stock 0.2.0 setup
at the upgraded Hub and claim compatible onboarding.

## 2026-12-05 — daemon version configuration acceptance

npm suite: 8 passed. New tests use a simulated Codex executable and actual
isolated Unix sockets: unknown daemon 0.172.0 defaults to refusal, opt-out returns
its actual version, 0.174.0 passes by default, stopped daemon/unsafe socket and
socket-directory modes still fail. Policy tests cover default, persisted skip,
repeat use and explicit restoration. These are setup/version-policy tests, not
actual daemon 0.172 native queue/steer validation. No model calls were made.

cargo fmt --all --check, all-target locked Clippy warnings denied and workspace
locked tests passed: 45 passed, 1 ignored. Rust executable unchanged.
Actual pack/global-install help/npx help and conflicting flags rejection passed.
Updated unreleased archive `artifacts/npm/balababa-codex-mesh-0.3.0.tgz`:
5,679,571 bytes, SHA256
`760cd2afbb7d37d07f5722d2b6006511d5bf8b3a94ec0e007a1fb8b86286a02f`.
Evidence: ignored `.mesh/npm-daemon-optout-smoke.json`. Earlier 0.3.0 archive
hashes refer to their historical contents. No Hub or user daemon service changes,
no npm publication. Full setup against an actual 0.172 daemon is still pending.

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

## 2026-12-05 — 0.4.0 browser node authorization

Local untracked evidence (private): `.mesh/npm-browser-040-first.json`,
`.mesh/enrollment-http-040.json`. The npm integration run builds/installs the
local tarball globally and uses npx; a real Chromium browser approves the second
isolated test Node against the actual packaged Rust Hub. It then runs normal
real isolated Codex daemons and model sessions. **44/44 recorded checks passed on the final tarball SHA-256 `211a840c79bd90f9f1396045c7a85c904dd94b6bc49f15b761edd52da29617c4`**,
covering approval/setup, Skill discovery, MCP initialize/eight tools, no autojoin,
real explicit join, real inter-session send, automatic wake, response, inbox,
leave and Hub membership cleanup. Real model used; this does not touch the
current developer session or existing session history. Both test threads and
runtime live only in ignored private `.mesh` evidence/runtime storage.

`probe-enrollment-http.py` uses the actual Rust binary and loopback HTTP without
models or enrolled sessions. **20/20** checks passed for public URL/body bounds,
strict JSON fields, no-store, public metadata minimization, no link-based claim,
manager permission default-off and explicit enable, idempotent grants/approval,
wrong-code denial, Node authentication before/after approval, fixed identity,
restart and completion recovery, no plaintext grant/log leakage, no Hub members
and poll rate limit. The handler also has Rust tests for deny/cancel/expiry,
wrong claim, failed capacity recovery, parallel-file locking and origin validation.

Node unit tests **19/19**, Rust workspace **49 passed / 1 conditional ignored**,
`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked --
-D warnings`, Skill validation, JS/Python syntax and `git diff --check` passed.
The global and npx acceptance is against an unpublished local 0.4.0 tarball, not
npm registry publication. Public production Hub/Caddy upgrade and external TLS
browser admission are explicitly not tested. Self-reported host metadata is not
cryptographic machine attestation; in-memory rate limits reset after Hub restart.


## Publication verification — 0.4.0 (2026-12-05)

Git `master` push and `v0.4.0` tag push succeeded. Public GitHub Release v0.4.0
contains the Linux x86_64 GNU Hub executable and a separate SHA-256 checksum.
The executable reports `codex-mesh 0.4.0`; source artifact SHA-256 is
`3cf6a2c17d6aff3824ce2f8ccc9f3fd3837b91ce565b47c2bc1dc35708d38b8a`.

npm publish succeeded as `@balababa/codex-mesh@0.4.0`; registry metadata
reported package SHA1 `90e00d9f48bfd9569245ed2f26378f3c592f232f` and dist-tag
`latest` 0.4.0. Fresh isolated global install and npx install/launch both returned
`codex-mesh 0.4.0`. Existing full browser/model E2E evidence remains the final
published tarball SHA-256 recorded in the preceding section. The public Hub was
not upgraded; remote deployment remains operator-run.

## 2026-12-05 — web sessions, setup names and real management deletion

Source-only validation on the current 0.4.0 workspace. The release executable
used for the final isolated acceptance has SHA-256
`c622a7c73096d7650e5b087b5b77aa31c70be56d9b4f4186f904b3c35fda6423`.

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `cargo test --workspace --locked`: **53 passed, 1 conditionally ignored**.
- `npm test`: **21/21 passed**, including 501-row pagination, reload session
  restoration, node/Agent containment and deletion RPCs.
- `cargo build --release --locked`: passed.
- JavaScript syntax, Python compilation and `git diff --check`: passed.
- `python3 scripts/check-native-patches.py`: all eight patches replayed and all
  70 touched upstream files matched the pinned checkout.

Final real acceptance evidence: `.mesh/web-management-040-third.json`.
`scripts/probe-web-management.py` started an isolated actual Rust Hub and a fake
WebSocket transport Node, then drove real Chromium through
`scripts/probe-web-management-browser.mjs`. **11 orchestration checks and all 16
Chromium subchecks passed**. Two actual PTY setup runs verified blank input saves
the machine hostname and custom input saves the requested name. The credential
label was deliberately `browser-fixture`; hello's setup name replaced it in the
rendered UI.

Chromium verified HttpOnly/Strict opaque cookies without Token/localStorage,
reload without re-entry, activation approval using the existing dashboard session,
node/Agent containment, collapse/expand, 390px layout, confirmed Agent and Node
deletion, no page errors and logout cookie cleanup. The owning Node received the
exact `node.leave` request. After Node deletion its WebSocket closed, its original
Token received HTTP 401, its credential JSON entry was absent, SQLite Node/Agent
counts were zero and the manager credential remained usable.

The first harness attempt (`.mesh/web-management-040.json`) failed before any
Node connection/deletion because websockets 15 defaulted to the ambient proxy.
The script now uses `proxy=None` for its direct loopback transport. The subsequent
browser/deletion run passed (`.mesh/web-management-040-second.json`); the final
run added the two PTY setup checks and passed as reported above.

Scope limits: synthetic transport Agents, no Codex daemon/model/native history
and no production Hub were used. PTY setup intentionally stopped at pending
approval before service installation. Seven-day web sessions are Hub-memory-only
and do not survive Hub restart. No remote deployment, npm publication or Git push
was performed.

## 2026-12-05 — standalone management TUI removal validation

The user explicitly removed `codex-mesh tui` while retaining the other Mesh
surfaces and underlying native transport. Baseline for this change was local
commit `38dbc8e`. Code search, reported before implementation, established:

| Component | Callers/dependencies found | Result |
| --- | --- | --- |
| `main.rs` `Command::Tui` and `viewer_node_id` | The launcher alone owned viewer discovery, CLI-only flags, native subprocess/env/token setup and bridge lifecycle | Removed |
| `native-tui-smoke.py`, `requirements-tui.txt` | Only the real-terminal launcher harness used the command and pyte dependency | Deleted; active usage instructions removed |
| `/v1/app` and native routing | `native-router-probe.py` connects directly; native requests also enter via operator `mesh.native` from lifecycle/recovery/existing-session probes | Retained unchanged, including query parameters, controller leases, global listing and approval routing |
| `bridge.rs` | Its only production caller was the removed launcher; its authentication/proxy regression tests still apply to retained transport code | Retained with tests; a module-scoped `dead_code` allowance documents the absent production caller |
| Ordinary Codex workflow | npm forwards Rust commands; setup/doctor, private Node socket, MCP and Skill are independent of the launcher | Retained; no changes to npm runtime, Skill, admission, Node, Hub or permission implementations |

README and active product/protocol/testing instructions no longer advertise the
launcher. Architecture, plan, audit, upstream research and dated progress/report
entries distinguish retained native infrastructure and historical UI evidence.
Search included CLI/help, README/install docs, all Skills, scripts, tests and
upstream patches. INSTALL.md and Skill had no launcher references to remove.
Native `actualTuiTest:false` / `actualTuiDiffTest:false` evidence fields remain
because those probes test the retained native protocol independently of the
removed command. Upstream patches and their exact pinned baseline are unchanged.

### Final checks on this change

| Check | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed, warnings denied |
| `cargo test --workspace --locked` | **49 passed, 0 failed, 1 ignored**; ignored test requires explicit native authentication and was not separately invoked |
| `cargo build --release --locked` | Passed |
| `npm test` | **19 passed, 0 failed** |
| `python3 -m py_compile scripts/probe-npm-install.py`, Skill `quick_validate.py`, `git diff --check` | Passed |
| `npm run pack:release` | Local staged tarball built; no publication |
| `probe-npm-install.py --browser-enrollment --systemd` on that tarball | **50/50 passed**, real Chromium and real Codex model; no mock model |
| `probe-enrollment-http.py` on the rebuilt Rust binary | **20/20 passed**, actual isolated loopback Hub, no native sessions/inference |
| Supplemental CLI/Hub probe | **17/17 passed**, including all eight retained Rust commands' help, three removed-command rejection forms, native local version delegation, health, authenticated RPC and `/v1/app` checks |
| `probe-hub-web.mjs` on an isolated empty Hub | **11/11 passed**, actual Chromium; **0 Agents / 0 Nodes** |
| `probe-npm-pagination.py` on the isolated global package | Passed: **501 synthetic rows**, JSON/table offsets `0,500` each, unique IDs and unchanged native paths; not 501 genuine Agents |
| Fixture cleanup verification | **8/8 passed**: both Nodes stopped, test systemd unit removed, both private native daemon sockets/processes gone, existing daily daemon still running |

The six added packaged-command assertions check both global install and npx:
help retains all existing commands (including setup/doctor), omits `tui`, and
`tui --help` exits **2** with an unrecognized-subcommand error. The direct Rust
probe also rejects `tui`, `tui --help` and `help tui`. No replacement launcher is
introduced.

The 50-check npm run used a fresh global prefix/cache, independent working
directory, new private HOME/CODEX_HOME daemons, per-node credentials and only its
new known native threads. It verified actual browser approval, manager permission,
setup/doctor no-enrollment, discovered installed Skill, MCP initialize/eight tools,
real model join/query/send, automatic request wake, genuine MCP result **899**,
inbox/leave and Hub membership cleanup. Both systemd and detached-process Nodes,
unchanged/deferred setup, management-only agents, unsafe-token detection/repair
and pending-setup recovery passed. The normal installed Codex authentication
reference was read-only; no histories were copied or private threads inspected.

The separate dashboard checks cover actual asset/authentication headers, invalid
credential rejection, memory-only credentials, metadata-only RPC, disconnect
cleanup, mobile layout and no page errors. The retained `/v1/app` route returned
**401** for an unauthenticated upgrade and **400** for an authenticated unknown
destination. This proves route/auth/lookup presence, not a new full native-router
turn/approval acceptance. The workspace also exercised existing approval ID
correlation, native operation ACL, local bridge authentication, original-thread
identity, message deduplication, path/sandbox restrictions and delayed-leave state.

Measured platform: Linux x86_64, **glibc 2.35**, Rust/Cargo **1.95.0**, Node
**24.19.0**, npm **11.17.0**, ordinary native CLI and isolated daemons **0.174.0**;
real model **gpt-6.1-sol**. Release binary SHA-256:
`7b93aec7b493a57d11f64fbad2c8e3fbb1ecb53a4fee4afb7b59c2be05a66b1f`.
Local tarball `artifacts/npm/balababa-codex-mesh-0.4.0.tgz`, **5,669,677 bytes**,
SHA-256 `06a5cf7b6d90d09593468b14dba0922e4b63711333885bbc6e976dd64765f076`.
This is a new local artifact, distinct from the earlier published 0.4.0 archive.

Private ignored evidence/logs: `.mesh/tui-removal/npm-install-verified.json`
(50 checks, 254.2 seconds), `enrollment-http.json`, `web-cli.json`,
`npm-pagination.json`, `cleanup.json`, final fmt/Clippy/test/build logs, and the
referenced isolated fixture's browser evidence. Initial formatting caught attribute
wrapping/trailing newlines and was corrected before final checks. The first npm
invocation stopped at import with missing `websockets`, before setup/inference;
installing documented `websockets==15.0.1` in the ignored test venv resolved it.
The failed precondition log is retained separately and is not counted as a pass.

Limits: no new remote-host/three-machine acceptance, production TLS, full retained
native-router model/approval matrix, upstream native build/patch replay or other
OS/architecture test. The explicitly ignored native-auth Rust test remains
unrun; the ordinary MCP path was independently exercised by the real packaged
integration. No installed Codex or daily Skill/MCP replacement, daemon takeover,
unrelated-service stop, sandbox/approval relaxation, npm publish, Git push or
remote Hub deployment occurred. Potential removal of unused bridge/native UI
patch code is a separate proposal, not part of this change.

## 2026-12-05 — merged web management and TUI removal validation

Combined local commit `7ed6fe0` with detached-worktree commit `07a01db` using a
non-fast-forward merge. Only the append-only PROGRESS.md and TEST_REPORT.md
sections conflicted; both records were retained. No Rust or web asset conflicts
occurred.

| Check on the merged tree | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `cargo test --workspace --locked` | **53 passed, 0 failed, 1 conditionally ignored** |
| `npm test` | **21 passed, 0 failed** |
| `cargo build --release --locked` | Passed; SHA-256 `35fae177e86ff9ee086cbad50bcf1120107c36e49962aecb2408648cfa567530` |
| `python3 scripts/check-native-patches.py` | Eight patches and all 70 touched files match the pinned checkout |
| Merged CLI checks | Help omits `tui`; `tui --help` exits 2 with an unrecognized-subcommand error |
| Isolated real Rust Hub + Chromium management acceptance | **11 orchestration checks and all 16 browser subchecks passed**; `.mesh/web-management-merge.json` |
| Changed JavaScript/Python syntax and whitespace checks | Passed |

The final real management acceptance again covers setup default/custom names,
HttpOnly/Strict cookie restoration, activation-session reuse, node/Agent grouping,
collapse/expand, 390px layout, both deletion operations, actual credential/DB
removal, Node disconnect/HTTP 401, manager preservation and logout. It uses a
synthetic transport Node without Codex daemon/model/native history; setup stops
before approval and service installation. No new packaged model run, three-host
acceptance, production deployment or native-history acceptance was performed for
the merge. Earlier branch-specific results retain their original scope. No npm
publication or Git push occurred.

## 2026-12-05 — README rewrite and container deployment measurements

Scope: `README.md`, `docs/assets/*.svg`, `deploy/docker/*`, `.dockerignore`.
No Rust source change, so the workspace test suite is unchanged from the merged
tree and was re-run only to confirm no regression.

| Check | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `cargo test --workspace --locked` | **53 passed, 0 failed, 1 conditionally ignored** |
| README relative links | **21/21** targets exist on disk |
| README subcommands vs real `--help` | Consistent (`hub`, `credentials`, `agents`, `mcp`, `node`, `setup`, `doctor`) |
| SVG XML well-formedness | **3/3** parsed |
| SVG visual inspection | Rendered at 2x via Playwright Chromium; two `server-docker.svg` defects found and fixed |

### Container deployment, measured on this machine

Environment: Docker Engine 29.7.2, Compose v5.4.0, host Linux x86_64 glibc 2.35.
Image built from `deploy/docker/Dockerfile` with `rust:1.95.0-bookworm` and
`debian:bookworm-slim`; no published registry image is used.

| Check | Measured result |
| --- | --- |
| `docker build` | Passed; two-stage build, Hub runs as uid/gid 10001 with a 0700 state directory |
| First-start credential bootstrap | `credentials issue` + `allow-node-enrollment` succeeded; token written to a 0600 file |
| Hub loopback isolation | `netstat` inside the namespace shows only `127.0.0.1:9010` for the Hub |
| Host access to Hub port 9010 | Refused (not published) |
| `/health` through Caddy HTTPS | `{"protocol_version":1,"service":"codex-mesh","version":"0.4.0"}` |
| Unauthenticated `/v1/node/check` | **401** |
| Unauthenticated `/v1/rpc` | **401** |
| Dashboard `/` and `/dashboard.js` | 200, correct content types |
| Node credential issued by `credentials issue --role node` | `/v1/node/check` returned the matching `node_id` and `protocol_version: 1` |
| Management token on node-only endpoint | **401** (role separation holds) |
| Management `mesh.list_nodes` RPC | 200, returned the enrolled node |
| Node WebSocket through the TLS proxy | `HTTP/1.1 101 Switching Protocols`, then a real `mesh.hello` reply with `capabilities`, `generation` and `heartbeat_interval_seconds` |

### Limits of this verification

* TLS used Caddy's internal CA on `localhost` with published loopback ports.
  **No real public domain, DNS record, ACME certificate issuance or external
  network path was tested.**
* No multi-day run, no production traffic, no restart-recovery cycle of the
  containerised Hub, and no backup/restore rehearsal of the `hub-state` volume.
* The container Hub was exercised with a protocol-level Node WebSocket client
  only. **No Codex daemon, model inference, native history, real Agent join or
  peer message delivery was run through the container stack.**
* Browser node enrollment (`/activate/*`, `/v1/enrollment/*`) was not
  exercised in the container; only its unauthenticated rejection path and the
  `can_enroll_nodes` grant issuance were confirmed.
* Docker images `rust:1.95.0-bookworm`, `debian:bookworm-slim` and
  `caddy:2-alpine` were pulled for this test. No image was pushed anywhere.
* An ambient HTTP proxy on this host initially made loopback `curl` checks
  fail with TLS/502 errors; `--noproxy` was required. This matches the
  proxy-interference behaviour already recorded for Mesh clients and is a test
  environment property, not a container defect.
* No npm publication, Git push, remote deployment, installed-Codex change or
  unrelated-service stop occurred.


## 2026-12-05 — 0.5.0 release candidate

Scope: post-0.4.0 management/onboarding changes, TUI removal and both container
deployment modes, with all active release metadata bumped to 0.5.0. Historical
0.4.0 records above retain their original artifacts and scope.

| Check | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `cargo test --workspace --locked` | **53 passed, 0 failed, 1 conditionally ignored** |
| `cargo build --release --locked` | Passed |
| `npm test` | **21/21 passed** on the final source versions |
| `python3 scripts/check-native-patches.py` | 8 patches and 70 upstream files matched |
| Default Compose | `docker compose config --quiet` passed with synthetic public settings |
| Existing-host-Caddy Compose | Validation passed; only `hub`, `network_mode: host`, no `ports`, no container Caddy |
| Docker image | `codex-mesh-hub:0.5.0` built; container executable reports `codex-mesh 0.5.0`; UID/GID 10001 |
| Stopped-Hub backup | Real isolated container/volume; `docker compose cp` copied SQLite, credentials and mode-0600 manager Token; fixture and volume removed |
| Real management browser | **11 orchestration checks + 16/16 Chromium subchecks passed**, `.mesh/web-management-050.json`; fake transport Node, no native model/history |
| Real enrollment HTTP | **20/20 passed**, `.mesh/enrollment-http-050.json`; no enrolled native sessions or inference |

Release executable: `codex-mesh 0.5.0`, Linux x86_64 GNU, SHA-256
`0489134f5f8f9b21875a35c635564a303ca5c70c1a84077d14a856febdde0431`.
The GitHub asset copy and basename SHA-256 sidecar passed `sha256sum -c` from
`artifacts/release-0.5.0/`. Docker image ID is
`sha256:5ede08f3ed49d961e871a894d87bc9fade34bd863d626d75e8cb094696c54cef`;
this local build is not a published registry image.

Final npm candidate: 13 allowlisted files, no install hooks or runtime dependency
downloads. Tarball SHA-256
`6bd027e07f84183a741c52ea053d890b5c43eb3edae558c6f2c578b08d0be43c`.
An earlier documentation-only candidate is superseded. The first full install
attempt passed 19 setup/CLI checks then stopped at browser approval because the
harness lacked `CODEX_MESH_PLAYWRIGHT_MODULE`. The second passed 27 checks and
exposed the missing display-name answer in repeated interactive setup; this was
a harness defect, corrected in `scripts/probe-npm-install.py`. The third passed
38 installation/browser/MCP checks, then native `task_complete` recorded HTTP
503 from the configured provider pool before any MCP call. It was not a Mesh
join failure. The harness now reports native terminal errors explicitly. Failed
fixtures were cleaned after process checks. After provider recovery, the exact final tarball passed **50/50 checks** in
279.1 seconds, evidence `.mesh/npm-install-050-retry.json`, SHA-256
`6bd027e07f84183a741c52ea053d890b5c43eb3edae558c6f2c578b08d0be43c`.
This used real Chromium and genuine Codex models, not a mock model: explicit
Skill/MCP join, node/agent queries, one request, automatic wake, genuine result
899 through `result`/`notify`, inbox, leave and empty Hub membership after
cleanup. It also covered systemd/process Nodes, repeated/deferred setup,
management-only operation, wrong-role recovery, token permission repair and
pending-state recovery. Only two new isolated native threads were used; no
private histories or development session were inspected. No new three-machine
or public 0.5.0 deployment was performed.


## Publication verification — 0.5.0 (2026-12-05)

Release commit and annotated tag both resolve to
`f34bff1a1e6ca4536b5b61261b4378a2e3e4b17e`. `master` and `v0.5.0` pushed
successfully. Public GitHub Release v0.5.0 is marked Latest and contains the
Linux binary and SHA-256 sidecar. `gh release download` followed by
`sha256sum -c` passed; the HTTP-downloaded file required the normal executable
bit before it reported `codex-mesh 0.5.0`. GitHub's source contents for the tag
include `docker-compose.yml`, `docker-compose.host-caddy.yml`, Dockerfile,
entrypoint, Caddyfile and environment example.

After interactive operator authentication, npm accepted
`@balababa/codex-mesh@0.5.0`. Once registry propagation completed, metadata
reported `latest` 0.5.0, SHA-1 `d9db206b6c1040e1a16fec61df795fd278ef6d07`
and the same integrity string as the local accepted archive. A new isolated
global prefix/cache installed from the registry and returned `codex-mesh 0.5.0`.
A separate working directory outside the repository, also with a fresh cache,
returned `codex-mesh 0.5.0` through `npm exec --package=@balababa/codex-mesh@0.5.0`.
The earlier repository-subdirectory npx result `0.1.0` was ambient command
resolution and is explicitly not accepted as registry verification.

No production Hub, installed daily Codex or remote Node was upgraded by these
publication checks. No container image was pushed to a registry.


## 2026-12-06 — 0.5.1 saved-credential reauthorization

Scope: saved default Node Token rejection, explicit browser reauthorization and
Node UUID recovery. No protocol change is introduced; Hub and clients still enforce
the same exact release version, now 0.5.1.

| Check | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `cargo test --workspace --locked` | **53 passed, 0 failed, 1 conditionally ignored** |
| `cargo build --release --locked` | Passed |
| `npm test` | **22/22 passed** on final 0.5.1 versions |
| Native patch replay | 8 patches and 70 upstream files matched |
| Compose validation | Both default and existing-host-Caddy configurations passed |
| Docker image | Built locally and returned `codex-mesh 0.5.1`; image ID `sha256:e1eb3ed7ca00827358101856adadf636adfb1166d18ce69e094988ce28842971` |
| Package inspection | 13 allowlisted files, no lifecycle scripts/runtime dependencies; manifest digest matched the bundled executable; 21 README relative links exist |

Release executable SHA-256:
`4cb6a9456342720ef4200a06a20ed2525ee5eeab996797e85de643d7ee01cb28`.
The GitHub asset copy passed its basename SHA-256 sidecar. Final npm tarball
SHA-256 is `9a5f30f0c8b91ea7e19a5a98cc2638c701be245036fe4cdd28f39bd51eed4469`;
local npm SHA-1 is `17bc6bdb7c244572d00f2bf85a9ad184ee43a9ec`.

The exact tarball passed **58/58 checks**, evidence
`.mesh/npm-install-051.json`, with `mock_model=false`. In addition to the prior
global/npx, systemd/process, management, recovery and genuine model workflow, the
run used `mesh.delete_node` on only the isolated test Node to produce a genuine
saved-token HTTP 401. It verified:

- non-interactive setup failed without a reauthorization prompt or Token change;
- declining the interactive prompt retained the old Token and created no pending
  enrollment;
- accepting performed a second real Chromium approval and completed setup;
- the replacement Token differed, remained mode 0600, and the authenticated new
  Node UUID replaced the old saved UUID;
- doctor recovered and an explicit stale `--node-id` was still rejected;
- genuine model join/query/send, automatic wake, result 899, inbox/leave and empty
  Hub membership after cleanup all passed.

The test fixture reported no cleanup notes. Only two new isolated native threads
were used; no private/development session was inspected. No production Hub,
remote Node, daily Codex installation or unrelated service was changed. No new
three-machine or production-domain acceptance was performed. The Docker image was
local-only, not pushed to a registry.


## Publication verification — 0.5.1 (2026-12-06)

Commit/tag: `3d9b1195361ae5fc3ed74810b348869cb8ed60f3`. GitHub Release
v0.5.1 is a non-draft, non-prerelease Latest release. Downloaded Linux binary and
sidecar passed `sha256sum -c`; the downloaded executable reported
`codex-mesh 0.5.1`. Source-tag inspection found Dockerfile, both Compose files,
Caddyfile, entrypoint and environment example.

After the operator completed npm OTP authentication, registry metadata reported
latest 0.5.1 with SHA-1 `17bc6bdb7c244572d00f2bf85a9ad184ee43a9ec` and integrity
`sha512-+zjFnHfTuWkU5a745ToEyBZ5BPjEDRFkZuA0Z79rZjZxXetIMYSCv44Z7TQpEVAGYe3+aFb/5qzzCF2PYpP7Ag==`,
matching the accepted 58/58 tarball. A fresh global prefix/cache registry install
returned `codex-mesh 0.5.1`. Independent `/tmp` `npm exec` with a fresh cache also
returned 0.5.1. A repository-subdirectory attempt returned ambient 0.1.0 and is
not counted as registry evidence. Temporary registry installations/caches and the
GitHub download fixture were removed. No production or daily installation was
changed.


## 2026-12-06 — 0.6.0 multi-account candidate

Scope: account authentication, compatible owner migration, full tenant routing,
account administration, browser enrollment ownership and Pico official-template
login. Protocol version remains 1; source/package versions are 0.6.0.

| Check | Final measured result |
| --- | --- |
| Formatter / warning-denied locked all-target Clippy | Passed |
| `cargo test --workspace --locked` | **57 passed, 1 conditionally ignored** |
| `npm test` | **23/23 passed** |
| Native patch replay | 8 patches / 70 upstream files matched |
| `probe-multi-account.py` | **39/39 passed**, `.mesh/multi-account-060.json` |
| `probe-enrollment-http.py` | **21/21 passed**, `.mesh/enrollment-http-060.json` |
| `probe-web-management.py` | **11 orchestration + 26 browser checks passed**, `.mesh/web-management-060.json` |
| `probe-account-migration.py` | **22/22 passed**, `.mesh/account-migration-060-dev.json` |
| Final packaged workflow | **58/58 passed**, `.mesh/npm-install-060.json` |
| Compose / Docker | Both configurations valid; image built and reports 0.6.0 |

The real two-account run used actual Node/client/native WebSockets and transport
metadata, no Codex/model/history. It verified password and Token login, generic
unknown login rejection, rate limiting, account creation, Alice password-approved
enrollment and Bob's 404/decision rejection, identical Node/Thread/message IDs,
cross-account get/send/rename/native/delete rejection, event filtering, independent
native controller leases, and account disable closing existing Alice connections
without affecting Bob. Re-enabling restored only Alice's admission.

Real migration first ran the downloaded, checksum-verified 0.5.1 GitHub binary. It
created an actual old Node, Agent, durable message, create idempotency record and
completed browser enrollment, then opened the same database/credentials with 0.6.0.
Both Node Tokens and the manager Token worked, the old message was readable, the
owner account was enabled/admin with no initial password, every old table mapped to
`legacy`, foreign keys passed and `user_version=1`. A new account was then created
through the migrated Hub. Schema unit tests also proved invalid old relationships
roll back rather than partially migrating.

Chromium used the actual Pico login, Token and password sessions, local immutable
Pico CSS (72,305 bytes), reload/logout, activation session reuse, account create/
reset/disable/enable, separate empty user Mesh, self password change/relogin,
mobile layout, existing grouped deletion and no third-party requests or browser
Token storage. Cross-origin login was rejected and no page errors occurred. Desktop
screenshots `.mesh/060-login.png` and `.mesh/060-dashboard.png` were visually
inspected; a visual rerun passed the same checks.

The final 13-file npm tarball used global/npx installations, systemd/process Nodes,
real Chromium initial authorization and saved-Token reauthorization, genuine Codex
join/query/send/automatic wake/result 899/inbox/leave and Hub cleanup. It reported
`mock_model=false` and no cleanup notes. Tarball SHA-256 is
`83695fee98ccacdc5b1e53d58313adc35adb75c19f430a2f560d0a3789418487`;
release executable SHA-256 is
`46bd62b00b292040e75aee0529882bbea5900fd57e7e2e5626c50f9cddce2edb`.

Docker image ID:
`sha256:99103dd32cf70a8c3949d30f4fde5f02049c88509017eac29731f0d70ddb3d2a`.
Fresh container setup performed owner Token login, account creation and password
login. A separate 0.5.1 container volume was stopped and restarted with 0.6.0;
manager Token, Node credential and actual Node record remained usable. Test
containers, volumes and private credentials were cleaned. These were loopback
checks, not public TLS/ACME tests.

Early harness iterations corrected test-only HTTP method, WebSocket close handling
and current-websockets API assumptions; failed development evidence was not counted
as final acceptance. No production defect is claimed from those harness mistakes.
No new three-machine run, production deployment, Git push, package publication or
registry-image push occurred. Account deletion and distributed/performance-grade
isolation remain outside this candidate.


## 2026-12-06 — invitation registration lifecycle

`invites.rs` stores only invitation digests, inviter, expiry, revocation and
invitee. Codes have a 24-hour lifetime, per-account/global active limits and
inviter-only revocation. The immediate registration transaction serializes code
redemption and non-admin account creation; duplicate usernames roll back
redemption. The first `owner` remains manually initialized.

Measured results:

- Rust **58 passed / 1 conditional ignored**; npm **23/23**.
- `probe-multi-account.py`: **51/51**, `.mesh/multi-account-invites-060-retry3.json`.
  Two simultaneous registrations with the same code produced exactly one success;
  another use returned 400. The database contained only the code's SHA-256. Used,
  revoked and expired codes were rejected, Bob could not list/revoke Alice's invite,
  and the invited user had password login but no admin rights.
- Real migration: **23/23**, `.mesh/account-migration-invites-060.json`; all old
  records remained under `owner`, schema version is 2 and the invite table exists.
- Chromium: **11 orchestration + 30 browser checks**, `.mesh/web-management-invites-060.json`.
  Owner generated a valid code in the dashboard, then the invitee registered via
  the Pico `/register` page, logged in and saw an independent empty Mesh. The code
  never appeared in a URL. The page was visually checked in `.mesh/060-register.png`.
- Container: real owner login, invitation creation, one successful registration,
  duplicate-use rejection and invited login passed with rebuilt image
  `sha256:6852df31dc0326011f32fff7fcfcec8847a0ce5d3324a050a0631a28c2c26f8a`.

Candidate executable SHA-256:
`d70ca952d0b10704ea00cdb53407d0388775d243c066113b6111d118fa6cc35a`;
tarball SHA-256:
`29f53e94ed3c5378dceb52f3c1b9cc436a8cebe0cd07279af228dfbcb187b5f2`.
Test containers, volumes and credentials were removed. No production Hub, remote
Node, registry or daily installation was changed.


## 2026-12-06 — full packaged regression for invitation candidate

The final tarball passed **58/58 checks** with `passed=true` and
`mock_model=false`, evidence `.mesh/npm-install-invites-060.json`. It exercised
real global/npx installations, systemd/process Nodes, Chromium authorization and
reauthorization, and genuine model join/query/send/automatic wake/result 899/
inbox/leave, ending with no joined test members on the isolated Hub.

Both isolated native daemon graceful stops timed out. The fixture then terminated
only daemon/child processes verified as belonging to that test and recorded this
in `cleanup_notes`; it is not hidden as a clean stop and is not a failed Mesh check.
No unrelated Codex daemon, production Hub or remote service was changed.


## Publication verification — 0.6.0 (2026-12-06)

Commit/tag: `a3c48127a507fa830b02c49ca2686b982649b4db`. GitHub Release
v0.6.0 is a non-draft, non-prerelease Latest release. The downloaded Linux binary
and sidecar passed `sha256sum -c`; the downloaded executable reported
`codex-mesh 0.6.0`. Source-tag inspection found Dockerfile, both Compose files,
Caddyfile, entrypoint and environment example.

Registry metadata reports latest 0.6.0 with SHA-1
`dd6730c79bd5869c812b4ff767cb126f5a72ab05` and integrity
`sha512-qGUfY5UqwUhwlmXYcvyA9Fv+msfAlODb1sxG/KXf46w07gfQLqKGzeNQYvp2ajGNAlQvV3Y2quxf+DdcNFcwPA==`,
matching the final accepted tarball. Its SHA-256 is
`ef3bf66f5c39541f4ecfe0aa7101e6671d94f7c7816c67862cfb6e2198421b3c`.
A fresh global prefix/cache registry install returned `codex-mesh 0.6.0`.
Independent `/tmp` `npm exec` with a fresh cache also returned 0.6.0. An initial
version-specific 404 was propagation delay, not accepted as failure evidence; the
subsequent version list and all installation checks passed. Temporary fixtures
were removed. No production or daily installation was upgraded.


## 2026-12-06 — daemon interfaces and independent Hub/client releases

Scope: source-only compatibility changes, with no version bump/publication.
The published 0.6.0 package is unchanged. Hub implementation, native patches,
authentication/enrollment boundaries and local sandbox/approval policies are
unchanged. Source setup/doctor now check ten actual daemon methods; Hub admission
uses equal release major numbers and Mesh protocol 1, including 0.x. The local
client binary/manifest/Skill/Node must still match the installed package.

Environment: Linux x86_64, Ubuntu 22.04, glibc 2.35, Rust/Cargo 1.95.0,
Node 24.19.0, npm 11.17.0, ordinary CLI/owning daemon 0.174.0 and the existing
ignored Python environment with websockets 15.0.1.

### Local regression

- `cargo fmt --all --check`: passed.
- `cargo clippy --locked --workspace --all-targets -- -D warnings`: passed.
- `cargo test --locked --workspace`: **60 passed / 1 opt-in ignored**.
- `cargo build --release --locked`: passed.
- `npm test`: **26 passed**, including same-major older/newer releases,
  different-major/protocol/malformed-version rejection, private daemon socket
  enforcement, browser grant validation with token preservation, explicit
  missing-interface errors before service changes, doctor diagnostics despite a
  saved legacy version opt-out, and proxy-free manager checks on an older Hub.
- Python harness syntax and `git diff --check`: passed.
- Rust transport fixtures verify all probe parameters are invalid, unknown
  methods with either native error encoding are rejected, and generic errors
  cannot count as supported interfaces. These fixtures are not real Codex.

### Actual daemon probe

`target/release/codex-mesh daemon-check --socket` against the running owning
0.174.0 daemon passed **10/10 methods**: loaded-list/read/resume/start/name-set,
queue-add/start and turn-start/steer/interrupt. Probes initialize a separate
authenticated frontend and send `params: false`; the typed decoder rejects them
before a session handler can run. No histories or session IDs are queried, no
session is resumed/created, no input is delivered and no model turn starts.
Evidence: `.mesh/compatibility/daemon-0174.json`.

### Actual old-Hub packaged acceptance

Built a local 14-file npm tarball labelled 0.6.0 and ran:

```sh
.mesh/venv/bin/python scripts/probe-npm-install.py \
  --tarball artifacts/npm/balababa-codex-mesh-0.6.0.tgz \
  --hub-binary .mesh/compatibility/hub-0.5.1 \
  --evidence .mesh/compatibility/npm-hub-051.json --systemd
```

Result: **50/50 checks passed**, `passed=true`, `mock_model=false`. The Hub is
the real binary extracted from the prior 0.5.1 local artifact, not a synthetic
version response. Its live `/health` reports 0.5.1 before and after the workflow.
The new package was installed only into isolated global/npx prefixes, with two
new HOME/CODEX_HOME daemons and test-native threads. Systemd and process Node
setup/doctor/repeated setup, genuine Skill/MCP discovery, failed setup repair,
manager-only setup/doctor, read-only agents, native model join/query/send,
automatic wake, actual MCP result 899, inbox/leave and Hub membership cleanup all
passed. Changed setup while enrolled is still deferred, and unsafe credentials
still make doctor fail. The Hub was not upgraded or replaced during the run.

Exact SHA-256 values:

- New Mesh release executable:
  `31394aec890530ba7b0f7903d34f3c063bec266e674baca84d5f635c259f2e57`.
- Tested local npm tarball:
  `750a148dedcfbe1915fae93e423a9b64fd261f0eabbba6f0b982e14f7269a4ba`.
- Unchanged 0.5.1 Hub executable:
  `4cb6a9456342720ef4200a06a20ed2525ee5eeab996797e85de643d7ee01cb28`.

One fixture daemon's graceful stop timed out. Its recorded process identity and
test CODEX_HOME were verified before terminating only its daemon/children; the
evidence retains this cleanup note. Other fixture processes and the unique
systemd service were stopped/removed. Daily Codex remains running.

Limits: this is two logical Nodes on one physical host, not new cross-machine
acceptance. No new Chromium, public TLS, future-major Hub, other-platform or
actual older/future-daemon model test ran. Browser compatibility and unusual
daemon versions are fixture tests; successful interface recognition does not
certify every field, event or execution semantic. No installed daily configuration,
production service, remote Node, upstream source/patch, registry or Git remote
was modified. Tests/evidence/credentials/build outputs remain ignored; a future
npm release is needed before registry users receive the source policy.


## 2026-12-06 — exact 0.7.0 publication candidate

The user authorized publication. Release scope is the daemon-interface and
same-major Hub policy from `dd0a584`, coherent 0.7.0 metadata and documentation.
Hub protocol remains 1. Local binary/Skill/Node release equality remains exact.
The environment remains Ubuntu 22.04 x86_64, glibc 2.35, Rust/Cargo 1.95.0,
Node 24.19.0, npm 11.17.0 and native CLI/daemon 0.174.0.

| Check on exact 0.7.0 candidate | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed |
| `cargo test --locked --workspace` | **60 passed, 1 opt-in ignored** |
| `cargo build --release --locked` | Passed, `codex-mesh 0.7.0` |
| `npm test` | **26 passed** |
| Python harness syntax and `git diff --check` | Passed |
| Owning daemon interface probe | **10/10 passed**; no sessions/inference |
| Package manifest, staged binary and Skill | All 0.7.0; SHA-256 matches release executable; 14 allowlisted files |
| `npm publish ... --dry-run --access public --tag latest --json` | Passed; no actual publication implied |
| Exact tarball against unchanged real 0.5.1 Hub | **50/50 passed**, real model, `mock_model=false` |
| Exact tarball against new 0.7.0 Hub with browser enrollment | **62/62 passed**, real Chromium and model, `mock_model=false` |

The old-Hub run is recorded at `.mesh/compatibility/npm-070-hub-051.json`:

```sh
.mesh/venv/bin/python scripts/probe-npm-install.py \
  --tarball artifacts/npm/balababa-codex-mesh-0.7.0.tgz \
  --hub-binary .mesh/compatibility/hub-0.5.1 \
  --evidence .mesh/compatibility/npm-070-hub-051.json --systemd
```

The current-Hub run uses `--browser-enrollment --systemd`, with evidence at
`.mesh/release-070/npm-070-hub-070-browser.json`. It reuses an existing isolated
Playwright module (1.64.0-alpha-1789764292000) and installed Chromium. Both runs
verify independent global/npx installation, systemd/process Nodes, readiness,
repeat/repair, Skill/MCP discovery, manager-only checks and genuine model
join/query/send/automatic wake/result **899**/inbox/leave. Setup/doctor leave
membership empty. Enrolled setup changes are deferred. Unsafe credentials and
pending installation state fail doctor and repair succeeds. Old-Hub checks
confirm the selected binary/live version remains 0.5.1 throughout. Current-Hub
checks add actual browser authorization/reauthorization, preserved declined
credentials, newly bound Node identity and explicit mismatch rejection.

Exact release artifacts:

- Executable SHA-256:
  `3293c30528418fbede3074fe0ecae2beb0ac5e68b192c69991268426eefc0c90`.
- npm tarball SHA-256:
  `881996a0c6dc663fd7c37cb0a96182053e8f17d551d1721dc70e68184aa9d2fb`.
- npm tarball SHA-1: `55d4f5e5843a4eaf3f7256269f79964b95fc7d45`.
- npm integrity:
  `sha512-60QwAryDviIcAqoBdXJavymTkIXlPPYGSOiFZa9SB5StQUzS/eHeL+ikKW/ihTPeOpN8mq5cTRxji1Y4JW4Gog==`.
- Unchanged old-Hub executable SHA-256:
  `4cb6a9456342720ef4200a06a20ed2525ee5eeab996797e85de643d7ee01cb28`.

Old-Hub fixtures stopped without cleanup notes. One current-Hub fixture daemon
graceful stop timed out; the harness verified its start identity and test
CODEX_HOME before terminating only that daemon/children, retaining the note.
Other fixture daemons, Hubs, Node processes and unique systemd units were cleaned
up. Daily services were not upgraded. Evidence and credentials remain ignored.

Limits: two logical Nodes on one host, no new cross-machine/public-TLS acceptance,
Docker build, additional platform or actual future/older-daemon model run.
Method recognition does not certify all execution semantics. Prior evidence
remains historical. Registry/GitHub publication will be verified separately.


## 2026-12-06 — 0.7.0 publication verification

The authorized release commit/tag target is
`4e046cd69ee94944ec507cecf2e2f1d9fc800bb9`; remote master and the peeled
annotated tag matched it after the atomic push. GitHub Release v0.7.0 is
published, non-draft/non-prerelease and Latest (published at
`2026-12-06T07:46:33Z`). Its 14,842,168-byte executable and 100-byte checksum
sidecar were actually downloaded. Sidecar verification, byte comparison with
the tested executable and execution reporting `codex-mesh 0.7.0` all passed.
Both source-tag Docker Compose modes are present.

The operator completed npm browser authentication, and publication of the exact
5,996,461-byte tarball was accepted. The CLI reported processing/propagation;
initial public metadata still showed latest 0.6.0. Subsequent independent public
metadata reports version/latest 0.7.0 with publication timestamp
`2026-12-06T07:50:55.884Z`. This propagation delay was not treated as successful
registry installation.

| Post-publication check | Measured result |
| --- | --- |
| Public version and `latest` | Both **0.7.0** |
| Registry SHA-1 and SHA-512 integrity | Match the exact candidate values in the preceding section |
| Actual registry tarball download | SHA-256 `881996a0c6dc663fd7c37cb0a96182053e8f17d551d1721dc70e68184aa9d2fb`, identical to the tested tarball |
| Fresh global prefix/cache registry install | `codex-mesh 0.7.0`; includes compatibility helper and matching binary manifest |
| Installed executable SHA-256 | `3293c30528418fbede3074fe0ecae2beb0ac5e68b192c69991268426eefc0c90` |
| Independent npm-exec registry install | `codex-mesh 0.7.0`; empty temporary cwd, separate fresh cache, executable resolution verified inside that cache |
| GitHub downloaded executable and sidecar | Checksum, byte comparison and version passed as recorded above |

Evidence: `.mesh/release-070/registry-visible.json`,
`.mesh/release-070/registry-verification.json` and
`.mesh/release-070/github-verification.json` (private/ignored). Temporary registry
verification directories were removed. No installed daily Codex/Mesh,
production Hub or remote Node was upgraded; compatible Hubs may remain on their
existing minor/patch release. Publication does not extend the integration scope
or platform coverage recorded for the candidate.


## 2026-12-06 — ld deployment preparation and real-Docker rehearsal

User scope: update the existing Hub on SSH alias `ld`. Live read-only discovery
finds Docker Hub **0.6.0**, Mesh protocol 1, loopback 127.0.0.1:9010 and an existing
host Caddy. Source Compose declares a named volume, but live Docker labels and
the actual volume name were not verified. Existing public HTTPS validates without
TLS bypass and reports the same version. The ordinary SSH user cannot access
the Docker socket, and non-interactive sudo requires a password. No production
stop, data backup, image load or container replacement has run.

| Check | Measured result |
| --- | --- |
| Remote runtime | Linux x86_64, glibc 2.36, Python 3.11.2, Compose 5.8.1 |
| Exact v0.7.0 source image build | Passed using release commit `4e046cd69ee94944ec507cecf2e2f1d9fc800bb9` and repository Dockerfile |
| New container executable/user | `codex-mesh 0.7.0`, UID/GID 10001:10001 |
| Isolated real Docker upgrade/rollback rehearsal | **15/15 passed** |
| Private updater Python syntax | Passed locally and on ld |
| Pinned deployment Compose configuration | Syntax passed locally and on ld; external volume is declared, but its name and project were inferred from static defaults, not live Docker metadata |
| Uploaded image, updater, plan and review checksums | Passed |
| Private updater stopped-SQLite metadata probe | Passed on the actual rehearsal snapshot; source files/ownership preserved |
| Current production `/health` | Still **0.6.0**, over loopback and verified HTTPS |
| Existing host Caddy | Active, unchanged PID 637 |
| Production activation and native Node recovery | **Pending sudo authentication; not claimed** |

The rehearsal uses only a new labelled Docker volume/container pair on the local
development machine, the actual 0.6.0 and newly built 0.7.0 images, an owner
account and one test Node credential. It stops 0.6.0 before copying the full state
tar, starts 0.7.0 on the same volume and verifies schema 2, SQLite integrity,
existing nonempty owner/Node IDs and byte-identical credential/manager-Token
files. The original manager Token performs a real authenticated read-only RPC;
unauthenticated RPC is HTTP 401. Login and registration return HTTP 200. Starting
the original 0.6.0 image against that volume restores health and accepts the
original Token. Fixture containers/volume were removed. Native Agents, histories,
model turns, cross-machine messages and production users are outside this run.

The first rehearsal stopped at metadata validation because the newly prepared
private helper assumed an `accounts` table. The real schema uses
`users.account_id`; the helper was corrected before the successful 15-check run
and final upload. The initial failure remains in ignored evidence. The stopped
metadata probe now reads a private database/WAL copy; live read-only probes
require existing WAL/SHM files so root cannot create new files in the Hub volume.

New Docker image index ID:
`sha256:88c405536164c68855d6ada90fea2b1bf843dee6c6eb5762093a1f82a7f1cfda`.
Compressed image archive SHA-256:
`e051186b4db08f3b36f265a189653a6d405d3f69d5640d5b884bec7d1749d760`.
Evidence: `.mesh/ld-upgrade-070/rehearsal-evidence.json`, image build log, private
plan/updater/checksums and retained private fixture snapshots. The Docker-built
artifact is separate from the published GNU npm executable; no hash equality is
implied. This deployment preparation changes no Rust/npm source and does not
expand the previously measured 0.7.0 release/platform acceptance.

The staged updater is bound to the observed host/container and an assumed
Compose service. It refuses stale identity, unexpected state/configuration or active/unknown enrolled
task state. After a private stopped-state backup it switches only Hub and checks
same volume, credentials and account/Node/Agent IDs, integrity, verified public
TLS version, login/registration, unauthorized RPC rejection and unchanged Caddy
PID. On failure after stop it attempts the original image without restoring over
the database. The full sudo path, actual production backup/rollback and updated
production Node reconnection remain unexecuted until operator authentication.

## 2026-12-06 — ld ownership preflight failure diagnosis

The operator ran the updater with sudo; it rejected the expected container with
`Unexpected container owner/service`. The plan's expected `docker` project and
`hub` service are not both present in the actual labels. Static Compose defaults
were insufficient evidence of live ownership. The actual labels and state volume
must be read using an authenticated, filtered Docker inspection before correcting
the plan; no ownership or volume guard has been relaxed.

| Follow-up check | Measured result |
| --- | --- |
| Failure location | Before image tag/load, backup, Hub stop or state-volume access |
| Loopback and verified public HTTPS `/health` | Both **0.6.0**, protocol 1 |
| Host Caddy | Active, unchanged PID 637 |
| Uploaded staging checksums | All five files pass |
| Production backup/result files | Neither created by the failed preflight |
| Non-interactive filtered Docker inspection | Rejected: sudo still requires a password in this SSH session |
| Live project/service/volume identifiers | Pending operator-provided read-only metadata; not guessed |

Only deployment diagnosis/documentation changed. No Rust/npm source changed and
no regression rerun or successful production activation is claimed.

## 2026-12-06 — corrected ld ownership and deployment preflight regression

The operator's sudo-authenticated, filtered live Docker inspection establishes
project `codex-mesh-ld`, service `hub` and state volume
`codex-mesh-ld_hub-state` for the exact pinned container. The ignored plan,
Compose project and external-volume name now use those values. The updater's
ownership/volume conditions are unchanged; only mismatch diagnostics now include
the expected and actual nonsecret identifiers. No production volume, container,
credentials, native daemon or host Caddy was changed.

| Check | Measured result |
| --- | --- |
| Corrected plan/Compose identity and external-volume agreement | Passed locally; uses the operator-inspected existing volume |
| Mocked updater preflight checks | **17/17 locally; 17/17 on ld** |
| Remote Python syntax and Compose validation | Passed |
| Uploaded artifact checksums | All six pass; image archive unchanged |
| Rust `cargo fmt --check` | Passed |
| Rust workspace/all-targets Clippy with `-D warnings` | Passed |
| `cargo test --workspace` | **60 passed, 0 failed, 1 opt-in ignored** |
| Verified public HTTPS `/health` after staging | Still **0.6.0**, protocol 1 |
| Host Caddy after staging | Active, unchanged PID 637 |
| Corrected privileged production updater and post-upgrade recovery | Pending operator sudo execution; not passed |

The preflight tests mock privilege/host/hash/inspect/version/health calls and stop
before state inspection. They accept the supplied live metadata and reject wrong
project/service, missing labels, wrong/missing/duplicate/bind state mounts, stale
containers, changed network or published ports, changed command/binary, wrong
host, missing privileges and archive mismatch. Mock command hooks permit only
the expected version query and never invoke Docker. They do not verify actual
production SQLite, backup, image load, switch or rollback. The earlier **15/15**
real-Docker fixture rehearsal remains separate evidence and was not rerun for
this configuration correction. No Rust/npm application source changed.

Evidence remains ignored under `.mesh/ld-upgrade-070/`: revised plan/configuration,
`test_preflight.py`, `preflight-tests.log`, checksums and `rust-regression.log`.
The previous staged text files were retained privately on ld before replacement.

## 2026-12-06 — ld production activation and independent post-update checks

The operator's corrected sudo updater completed the actual **0.6.0 → 0.7.0**
production switch with **9/9 checks passed**. A read-only SSH fetch of its
mode-0600 `result.json` matches the supplied output. Independent checks at
16:30 UTC+08:00 confirm the running service, not just a locally tested artifact.

| Production check | Measured result / evidence source |
| --- | --- |
| Loopback `/health` | Independently verified **0.7.0**, service `codex-mesh`, protocol 1 |
| Public HTTPS `/health` | Independently verified **0.7.0** with normal TLS verification |
| Hub listener | Independently verified only `127.0.0.1:9010` |
| Public `/login` and `/register` | Independently verified HTTP **200 / 200** |
| Unauthenticated `/v1/rpc` | Independently verified HTTP **401** |
| Host Caddy | Independently verified active, original PID **637** |
| New Hub process/container | PID **636599**; `/proc` cgroup matches the updater's new container ID |
| Same state volume, credentials and manager Token | Passed in the privileged updater report |
| SQLite integrity and preserved identities | Passed in updater report; **2 users**, **0 Nodes**, **0 Agents**, unchanged |
| Private stopped-state backup | Created and hashed by updater; SHA-256 `ba22abbdb134027fbcc9d2ec44be753f98c9d747b2f3e1ec1d98adefa87ad389` |

The backup directory is
`/home/chh/.local/share/codex-mesh/ld-upgrade-0.7.0/backups/20261206-162823-ondlyo5g`.
Raw production database/credentials/backup were not copied or read during the
unprivileged independent verification. Production preservation results above are
explicitly attributed to the operator-run privileged updater, not duplicated
claims of direct Docker/state access. Safe evidence is retained under ignored
`.mesh/ld-upgrade-070/production-result.json` and `production-verification.json`.

Scope gaps: no Nodes/Agents were registered before activation, so production
reconnect recovery was not exercised. Authenticated browser login, model turns
and production rollback were not exercised. The earlier isolated real-Docker
rollback rehearsal remains separate evidence. No new application code changed;
the immediately preceding formatter/Clippy/**60 passed, 1 ignored** workspace
regression remains the source baseline. The deployment is complete; do not rerun
the one-shot updater against the already replaced old container.

## 2026-12-06 — session-derived project scope, unpublished source

Scope: remove setup's manual project-directory option/prompt/checks, including
obsolete saved directories, while deriving destination filesystem/create bounds
from explicitly joined native-session canonical cwd. Preserve native sandbox and
approval restrictions, read-only filesystem routes and the existing upgrade
guard. This source snapshot is not the published npm 0.7.0 package, even though
version metadata has not yet been bumped. No Hub code/protocol changes are needed.

| Check | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed |
| `cargo test --locked --workspace` | **67 passed, 1 opt-in ignored** |
| `npm test` | **28 passed** |
| `cargo build --release --locked` | Passed, unreleased source with 0.7.0 metadata |
| Python probe syntax, JavaScript syntax, `git diff --check` | Passed |
| Real isolated packaged native/MCP/browser acceptance | **72/72 passed**, real model, `mock_model=false` |

Seven added Rust tests cover joined-only grants/revocation, missing legacy scope
selection, shared-project deduplication/last-member revocation, explicit rejoin,
invalid cwd, replaced-root symlinks, no empty-scope home fallback, and ignoring
obsolete Node config directories. Existing native policy tests still reject
unrestricted sandbox/network/config overrides, filesystem writes and outside
reads. Two npm tests cover help and early rejection of removed `--allow-dir`.

Private logs/evidence and the unpublished candidate remain under ignored
`.mesh/project-scope/`. The first probe attempt used system Python without
`websockets` and failed before startup. A second run passed **23** checks before
the optional browser harness failed to locate Playwright; its evidence is
retained as `npm-integration-browser-no-module.json`. The full retry uses the
existing `.mesh/venv` and cached Playwright module, without installing/updating
dependencies. No production service or ordinary daily daemon is restarted.

The successful final run is recorded at `.mesh/project-scope/npm-integration.json`.
It uses the fresh candidate tarball with SHA-256
`e4da74f08f40e0ceeeef86965db3b94ce347cbbb32af774b6ddc62fb70af322d`, whose
release binary SHA-256 is
`3985a43764c695e113a45ac851f1cf0c446b3b899f0bb7a72df582a6d4c48752`.
Reproduce with the existing cached browser package:

```sh
CODEX_MESH_PLAYWRIGHT_MODULE=/home/chh/.npm/_npx/31e32ef8478fbf80/node_modules/playwright \
  .mesh/venv/bin/python scripts/probe-npm-install.py \
  --tarball .mesh/project-scope/candidate.tgz \
  --evidence .mesh/project-scope/npm-integration-repeat.json \
  --systemd --browser-enrollment
```

The run tests global/npx installation, systemd/process Nodes, actual isolated
owning-daemon interface probes and real Chromium authorization/reauthorization.
Both setups generate no manual project directories; interactive repeat has no
directory prompt. Setup/doctor leave membership empty. Before explicit join,
remote fixture reads fail. After the real model joins through installed MCP,
its canonical cwd fixture is readable, another project and a symlink escape are
rejected. Injecting an obsolete nonexistent `installation.allowed` entry does not
trigger validation, resave that entry or restart an unchanged enrolled Node.
Changed setup remains deferred while enrolled.

Two genuine native sessions exchange a task through MCP and automatic native
wake, return **899**, and are listed through authenticated saved management.
An outside-project remote create fails; an inside-project create yields a new
actual native Thread ID and matching cwd. The test explicitly leaves that child.
After the original sessions leave, a former-project read is rejected and the
Hub has no joined fixture members. Permission/pending-installation doctor repair
and the unchanged Hub version also pass. Both isolated daemons, fixture Nodes
and Hub are cleaned up with no cleanup warnings.

Limits: all new integration checks ran locally on two isolated test Nodes, not
on separate physical machines or ld. Legacy joined-record restoration after
Node restart and archive/unarchive scope transitions were not separately run
end to end; the missing-ID selection and membership filter have unit coverage.
The historical two-machine capability assertion is updated to the new descriptor
but that older multi-machine probe was not rerun. Native policy regression does
not establish every upstream sandbox semantic. The exact published 0.7.0 archive
was preserved/restored with SHA-256
`881996a0c6dc663fd7c37cb0a96182053e8f17d551d1721dc70e68184aa9d2fb`;
this candidate was not published or installed into daily/production services.

## 2026-12-06 — exact 0.7.1 npm publication candidate

The user authorized npm publication and selected 0.7.1. This release contains
the session-derived project scope from `1382be5`, matching package/binary/Skill
versions and updated setup guidance. Hub logic, protocol and Hub schema are
unchanged; no production Hub update is included. GitHub publication/push is not
part of this npm release task.

| Check | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed |
| `cargo test --locked --workspace` | **67 passed, 1 opt-in ignored** |
| `cargo build --release --locked` | Passed, `codex-mesh 0.7.1` |
| `npm test` | **28 passed** |
| JavaScript/Python probe syntax and `git diff --check` | Passed |
| Manifest, binary and Skill | All 0.7.1, protocol 1; SHA-256 matches; 14 release files |
| Public/latest `npm publish --dry-run --json` | Passed; not an actual publication |
| Exact 0.7.1 tarball against original Hub 0.7.0 with real browser/model | **72/72 passed**, `mock_model=false` |

Candidate archive: `artifacts/npm/balababa-codex-mesh-0.7.1.tgz`, **6,003,921
bytes**; SHA-256
`8500350e5ac3c73723e476323f9840c179aa9bd1db9041b49d9e2624d15b0acc`;
SHA-1 `2911e2228b1fad0e3901b2aa4be43dc5a0b9ebb9`. Binary SHA-256 is
`cf43cf595ce0576927fd17b7fce636b288ba6023c812bcac200ffd8c250eee8d`.

The compatibility run uses the executable extracted from the exact published
0.7.0 archive, verified against its manifest. Hub executable SHA-256:
`3293c30528418fbede3074fe0ecae2beb0ac5e68b192c69991268426eefc0c90`.
It runs only a new isolated loopback Hub, not the production ld service.
Private evidence/logs remain under `.mesh/release-071/`.

The successful compatibility run is recorded at
`.mesh/release-071/npm-071-hub-070-browser.json` and reproduces with:

```sh
CODEX_MESH_PLAYWRIGHT_MODULE=/home/chh/.npm/_npx/31e32ef8478fbf80/node_modules/playwright \
  .mesh/venv/bin/python scripts/probe-npm-install.py \
  --tarball artifacts/npm/balababa-codex-mesh-0.7.1.tgz \
  --hub-binary .mesh/release-071/hub-0.7.0 \
  --evidence .mesh/release-071/npm-071-hub-070-browser-repeat.json \
  --systemd --browser-enrollment
```

All **72** checks pass with `mock_model=false`: real global/npx installation,
both service backends, actual native interface probes, real browser approval and
reauthorization, no manual directory prompt/configuration, unchanged setup while
joined, absent legacy directory handling, rejected changed setup while joined,
real MCP join/query/send/automatic wake/reply (**899**)/inbox/leave, bounded
native file access and remote create, symlink escape rejection, last-member
project revocation, and permission/pending-state doctor repair. Hub live version
remains 0.7.0 before and after client setup. Fixture cleanup has no warnings.

This new evidence remains a local test with two isolated Nodes, not a production
or physical multi-machine rollout. Migration/restart and archive/unarchive scope
gaps from the preceding source snapshot still apply. No daily Codex/Mesh Node,
ld Hub, authentication state or private native history is changed by this test.
Actual npm publication and fresh registry verification are recorded separately
below.

The actual publish was initiated from this verified tarball. npm requested web
authentication for publication despite the existing account's read-write package
permission. Automatic browser opening failed on the headless host; the retry
with `--browser=false --progress=false` printed the official authentication link
and waited for human authentication. That link is not committed.

Browser authentication then completed and the publish command exited **0**,
printing `+ @balababa/codex-mesh@0.7.1` and npm's processing notice. The first
public registry lookup returned HTTP 404 while processing; this was not claimed
as public availability. Public registry integrity/download and fresh global/npx
installation verification subsequently completed as recorded below.

## Publication verification — npm 0.7.1 (2026-12-06)

The authenticated npm publish exited **0**. Public metadata first returned 404
while npm processed the archive, then confirmed **0.7.1**, with the public
`latest` tag pointing to **0.7.1**. The successful visibility poll was recorded
at **12:41:00 UTC**. No version was republished or replaced during processing.

| Registry / consumer check | Measured result |
| --- | --- |
| Public version metadata and `latest` | **0.7.1 / 0.7.1** |
| Registry SHA-1 and SHA-512 integrity | Both match the exact tested archive |
| Public tarball download | **6,003,921 bytes**, exact candidate SHA-256 match |
| Downloaded binary, manifest and Skill | Binary SHA-256 matches; versions 0.7.1 / protocol 1 |
| Fresh isolated global npm install | Reports `codex-mesh 0.7.1`; verified binary; new directory-free setup help |
| Fresh isolated registry npx | Reports `codex-mesh 0.7.1`; verified cached binary; new setup help |
| Registry verification suite | **15/15 passed** |

Archive SHA-256:
`8500350e5ac3c73723e476323f9840c179aa9bd1db9041b49d9e2624d15b0acc`.
Binary SHA-256:
`cf43cf595ce0576927fd17b7fce636b288ba6023c812bcac200ffd8c250eee8d`.
Registry SHA-512 integrity:
`sha512-zPkJ9vZJ+5AAxQJC36kH/ITyj/p5WVGweVy0+0eyv4t0LxiyLlqxPeKSnMS3R3c4ekwUFSJ66IVt9KtA9Wgr1Q==`.

Private evidence: `.mesh/release-071/publish-accepted.json`,
`registry-publication-poll.json`, `registry-visible.json`,
`registry-direct-download.json`, and `registry-verification.json`.

Registry verification uses its own temporary npm cache/global prefix, checks the
public tarball against the candidate, then removes those temporary installations.
The daily CLI/Mesh Node, ordinary daemon and production Hub are unchanged.
No new GitHub Release or Git push was performed. The prepublication **67 passed,
1 ignored** Rust tests, **28 passed** npm tests and **72/72** real native/browser
checks against original Hub 0.7.0 remain the exact release validation; publication
does not imply additional platform or physical multi-machine coverage.

## Unreleased local Node membership recovery (2026-12-06)

This repairs the setup deferral reported after website Node deletion and machine
reauthorization. It is a source change; the published npm 0.7.1 archive is unchanged
and does not contain `setup --reset-node`. No npm/GitHub publication, push, ld
deployment or daily Node/daemon mutation is part of these checks.

| Check | Measured result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed |
| `cargo test --locked --workspace` | **69 passed, 1 opt-in ignored** |
| `cargo build --release --locked` | Passed |
| `npm test` | **33 passed** |
| Node syntax, Python probe compilation, `git diff --check` | Passed |
| Original published npm 0.7.1 → source candidate, original Hub 0.7.0 | **23/23 passed**, real native daemon **0.174.0**, two real model turns |
| Same final candidate, real Chromium/systemd/process/MCP/model regression, original Hub 0.7.0 | **72/72 passed**, `mock_model=false` |

`scripts/probe-node-recovery.py` uses separate temporary npm prefixes, a private
ordinary daemon and a process-backed managed Node. One real model turn persists
the new native fixture; another waits on a harmless test-only dynamic tool so
active work can be held while checking reset admission. Native history reads are
**zero**; only already enrolled IDs receive metadata checks. The original Hub
executable is used throughout, and its version stays 0.7.0. No private original
sessions are listed, restored or copied.

The original archive reproduces a positive health enrollment count after its last
member has left; an unjoined new thread cannot leave the original membership;
after Hub revocation, its original member cannot leave locally. The candidate
upgrades past left records but still refuses a changed setup with true enrollment.
Its error identifies original native IDs and the explicit recovery command.

Idle explicit reset with a replacement grant creates fresh state and preserves
the original database, including its original joined row and successful SQLite
integrity result. The ordinary daemon PID identity and native Thread ID remain
unchanged. Doctor reports empty local membership; repeating setup retains both
the recovered state directory and process. No thread is advertised until explicit
rejoin, which binds the same native ID to the replacement Node UUID. Active native
work still blocks explicit reset and does not restart the Node. Offline leave
then succeeds locally, reports `hub_synced:false` and is safely repeatable.

The saved-credential branch initially exposed a further real failure: the old
Node reconnects using the already replaced token and republishes its membership
under the new identity. The final probe explicitly waits for that republication
before reset, rather than depending on timing. Source setup now stages approved
browser credentials until admission and recovers an already replaced credential
by reconciling only exact prior local IDs owned by the replacement Node. The
cleanup uses the existing per-node authenticated WebSocket; the operator-only
HTTP RPC endpoint remains unchanged. The old Node is stopped and its state lock
held during cleanup. The 23-check run confirms the republished Hub record is gone
while the original local state and native thread remain intact.

A new browser authorization unit check proves approved credentials leave the
running Node token unchanged, survive deferred setup in the private authorization
record, and resume the same approval without reopening the browser.

Evidence: `.mesh/node-recovery/forced-republication-recovery.json` and log,
`final-browser-systemd.json` and log,
`complete-candidate.tgz`, `complete-package-build.json`, formatter/Clippy/workspace/npm
logs. The candidate retains the working source version 0.7.1 and is **not** a new
published 0.7.1 archive. Its SHA-256 is
`fac7d0c1eb16bc45fc351d7f52346187bb82e699f8332a96fa386b1fb5321904`.
The preserved public archive still has SHA-256
`8500350e5ac3c73723e476323f9840c179aa9bd1db9041b49d9e2624d15b0acc`.

Scope limits: this is an isolated one-host process-service test, not LEGION
inspection, a physical multi-machine run or a production fix already deployed.
The enrolled-session reset itself uses the process backend and a replacement
credential issued through the real Hub credential mechanism and saved before
setup, matching the post-authorization state in the user's report. Native
active and invalid/mismatched metadata rejection are covered by targeted tests;
daemon-unreachable failure remains fail-closed through the real transport.
The independent final 72-check run covers both service backends, real Chromium
approval/reauthorization, unchanged/changed setup, actual daemon interface probes,
project bounds, remote create, actual MCP wake/reply **899**, inbox/leave and
pending-state/permission doctor repair on that same final candidate. Both fixture
runs finish without cleanup warnings. They do not combine an enrolled-session
reset, systemd and browser approval into one end-to-end case. This is no new
platform, physical multi-machine or production acceptance claim.

## 2026-12-06 — npm 0.7.2 release validation

The recovery implementation is rebuilt as version 0.7.2. `cargo fmt --all
--check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo test --locked --workspace` (69 passed, 1 opt-in ignored),
`cargo build --release --locked`, all 33 npm tests and `git diff --check` pass.

The final npm archive has 14 allowlisted files and passes checks for exact npm,
Rust, Skill, manifest and binary versions, executable binary permissions,
embedded binary SHA-256, pack SHA-1/SHA-512, and absence of install hooks or
dependencies. Archive SHA-256 is
`5e7c1a19d446faf795850baafe8f146774728e2056f654242c055c9bf5003e4b`; release
binary SHA-256 is
`47e75fd266a0c07a0dbdc1012fd082db46252a581152281a2ce4b1ee4fc21b17`.
`npm publish --dry-run` reports the same package, version, file count, shasum
and integrity as the independently inspected archive.

The real isolated legacy recovery test passes 23/23 checks using the actual
published 0.7.1 archive, an ordinary isolated Codex daemon 0.174.0 (two real
model turns) and the original Hub 0.7.0. It verifies the revoked/replaced-token
case, forced legacy republication, local state preservation, reset, explicit
rejoin, active-session refusal and idempotent/offline leave. Native history reads:
0. The independent real browser/systemd/process/MCP/model suite passes 72/72
checks, including Chromium approval, compatibility with Hub 0.7.0, the actual
daemon interface probes, normal/changed setup, project bounds, remote native
thread creation, real-model MCP wake/reply, leave and doctor repair. Both test
runs finish without cleanup warnings. Exact evidence and command logs are in
ignored `.mesh/release-072/`.

These isolated one-host fixtures do not establish a physical multi-machine or
production deployment, and LEGION has not been inspected or repaired by these
tests. The original 0.7.1 archive is unchanged. Registry publication and fresh
public installation/hash verification are recorded in the following entry.

## 2026-12-07 — npm 0.7.2 public registry acceptance

The user completed npm login and publication authorization. Publication exited
with code 0 and `+ @balababa/codex-mesh@0.7.2`. Initial anonymous version lookups
returned 404 during npm processing, then returned version 0.7.2. No availability
claim was made before this public lookup succeeded.

The fresh-cache registry verifier passes **17/17** checks:

- Registry version 0.7.2 and `latest` tag 0.7.2.
- Registry SHA-1/shasum and SHA-512 integrity match the tested candidate.
- Public archive download SHA-256 and SHA-512 match the tested candidate.
- Downloaded binary, manifest checksum, protocol 1 and Skill version match.
- Fresh isolated global installation reports 0.7.2, exposes `--reset-node`,
  retains session-derived scope without `--allow-dir`, and has the tested binary.
- Fresh isolated npx installation passes the same version, help and binary checks.

Public archive SHA-256:
`5e7c1a19d446faf795850baafe8f146774728e2056f654242c055c9bf5003e4b`.
Public binary SHA-256:
`47e75fd266a0c07a0dbdc1012fd082db46252a581152281a2ce4b1ee4fc21b17`.
Public archive SHA-1: `252d7427d6b19d42fdb9dda9b7620fdcedd8160c`.

Evidence is ignored under `.mesh/release-072/registry-verification.json` and
`registry-verification.log`. Verification uses temporary npm cache/prefix paths,
which are removed afterward; it does not change installed daily Codex, enroll
the development session, or restart any production service. The earlier exact
archive validation, 69 Rust tests (one ignored), 33 npm tests and 95 real isolated
integration checks remain applicable: no binary or packaged source changed for
publication. Hub 0.7.0 remains compatible and unchanged. LEGION recovery,
physical multi-machine acceptance, Git push and a GitHub Release are not claimed.
