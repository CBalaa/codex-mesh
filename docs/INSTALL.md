# npm installation and ordinary Codex setup

This guide covers npm client release **0.7.3**.

The npm package name is **`@balababa/codex-mesh`**, using the maintainer's
personal scope. The operator selected this name after the prior organization
scope failed publication with `Scope not found`. The command remains `codex-mesh`.
This client release adds guarded legacy stock Node/MCP migration and independent
native subagent membership, while retaining local membership and browser
reauthorization recovery from 0.7.2.
Manual project-directory configuration was removed in client 0.7.1.
The matching Linux x86_64 GNU Hub binary is available in GitHub Release v0.7.3.
Client 0.7.3 also works with Hub 0.7.0; hiding never-connected authorization
placeholders and fixing unknown activity dates requires updating the Hub to 0.7.3.
The unrelated unscoped `codex-mesh` package is not this implementation.

Starting with client 0.7.0, setup/doctor use actual daemon interface probes and
accept Hub releases with the same major version and Mesh protocol. This rule
explicitly includes 0.x releases; a 0.7.0 client can use a 0.5.1 Hub without a
server upgrade. Published 0.6.0 retains its historical daemon-version allowlist
and exact Hub/package release check. New server features still require a Hub
that implements them.

## 0.6.0 multi-account and invitation registration

Version 0.6.0 is published to npm and the matching Linux x86_64 GNU Hub binary is
attached to GitHub Release v0.6.0. Open `/login` on the Hub. The existing `web-manager` Token signs into the compatible
`owner` account; ordinary users use the username/password created by an
administrator. The administrator can create accounts, disable/enable them and
reset passwords, but cannot browse another account's Mesh. Users can change their
own password. The first `owner` is initialized manually. Any registered user can
issue one-time 24-hour invitations, and invitees register at `/register`; this is
not unrestricted public registration. Invitation registration always creates a
non-admin account. There is no social/email flow or account self-deletion.

Every account sees only its own Nodes/Agents and can approve its own setup links.
Passwords use Argon2id; web sessions remain opaque seven-day HttpOnly cookies.
Disabling an account also closes its existing Mesh connections. Per-account limits
are 32 Nodes, 16 web sessions, 32 pending enrollments and 32 WebSockets, with at
most 64 accounts; existing global and per-object limits remain.

On first 0.6.0 startup, a transactional migration preserves all existing
records and credentials under `owner`. Existing Tokens remain valid. New client or
Node Tokens for another account can be issued only by the Hub operator:

```sh
codex-mesh credentials issue --credentials /private/mesh-hub/credentials.json \
  --token-file /private/account-node.token --name account-node --role node \
  --account-id <account-uuid-from-user-management>
```

The account and invitation web features require a Hub that implements them
(0.6.0 or later). Existing client operations can continue against an older Hub
of the same major version. Installing npm alone does not restart or upgrade any service.

## Supported runtime

This release packages only **Linux x86_64, glibc >=2.35**, with **Node.js >=24.19.0**.
The measured environment is Ubuntu 22.04, glibc 2.35, Node 24.19.0, npm 11.17.0.
No macOS, Windows, arm64 or musl artifact is shipped. The launcher rejects them
explicitly. Native dependencies are those of the shipped Rust artifact (glibc,
libgcc); consumers need no Rust/compiler/source tree. The ordinary Codex daemon
must already be running and normally authenticated. Setup and doctor check its
actual required interfaces; daemon version strings do not determine admission.
0.174.0 is the measured native daemon in the current packaged acceptance.

Install the published release:

```sh
npm install -g @balababa/codex-mesh@0.7.3
codex-mesh setup
codex-mesh doctor
```

The x86_64 Hub binary is available from GitHub Release `v0.7.0`; verify it with
the attached `.sha256` file before installing it on the server.

Installation itself has no lifecycle hook, never joins a session and never
starts/restarts a daemon. The package contains the original Rust executable,
stdio launcher, setup/doctor and Skill under one version/checksum manifest.

## Hub and credential provisioning

On the Hub host, install a release with the same major version and Mesh protocol
as the client. Reuse the existing management
Token; no second management Token is needed. Enable node-enrollment permission
explicitly for its credential name (the existing deployment uses `web-manager`):

```sh
codex-mesh credentials allow-node-enrollment \
  --credentials /home/chh/.local/share/codex-mesh/hub/credentials.json \
  --name web-manager
```

This preserves the management Token and unrelated grants. Repeated execution is
safe, and new authentication reads updates without a Hub restart. Existing
credentials do not gain enrollment rights merely by upgrading.

For a new Hub only, first issue its management credential:

```sh
codex-mesh credentials issue --credentials /private/mesh-hub/credentials.json \
  --token-file /private/mesh-hub/manager.token --name web-manager --role client
codex-mesh credentials allow-node-enrollment \
  --credentials /private/mesh-hub/credentials.json --name web-manager
codex-mesh hub --bind 127.0.0.1:9010 \
  --public-url https://codex-mesh.wcisman.cc \
  --database /private/mesh-hub/hub.sqlite \
  --credentials /private/mesh-hub/credentials.json
```

`--public-url` is the trusted origin used for browser authorization links. It must
be verified HTTPS, or loopback HTTP for local/tunnel use. Behind Caddy use the
external HTTPS origin while Hub continues listening on loopback. No forwarded
host header determines authorization links.

For automation, the existing `credentials issue --role node` and
`setup --node-token-file /private/node.token` remain supported. Transfer that
file only to its intended machine through an authenticated private channel.
Do not pass secret Token values as arguments. Hub remains infrastructure and
never schedules inference. Manually removing a grant blocks new authentication,
but an already authenticated connection retains its grant until disconnected.
The dashboard's **delete Node** action additionally closes that connection and
provides immediate revocation.

Keep Hub on loopback and provide an authenticated SSH tunnel:

```sh
ssh -N -o ExitOnForwardFailure=yes \
  -L 127.0.0.1:19010:127.0.0.1:9010 your-hub-host
```

Direct public TLS deployment remains outside measured support. Configure the
existing secure tunnel/service to survive your desired session lifecycle.

## Node setup

First-time interactive `codex-mesh setup` asks for the Hub URL and a node display
name (blank uses the machine hostname), then prints a short-lived authorization
URL and confirmation code. Open it on any device,
verify the self-reported machine name/hostname and matching code, enter the
existing authorized management Token, and approve. The CLI automatically saves
its independent Node Token and resumes configuration. The management Token is
never saved on the new machine. This works on headless servers and containers;
a browser is only needed on the device used for approval.

A request lasts 10 minutes. The CLI keeps a private pending record so rerunning
setup can resume after interruption. Approved credentials are retained if a later
local setup check fails. Timeout, denial or missing permission produces an error,
not a successful installation. Doctor points to incomplete onboarding. For a hard
process termination, follow the stale setup-lock instructions below before retry.

Existing saved node credentials are reused and checked against the selected Hub.
If the default saved credential receives HTTP 401, interactive setup asks before
starting browser reauthorization (`y`/`yes`; the default is no). Declining keeps
the old Token unchanged. Explicit token files and non-interactive setup still fail
without prompting; network errors, unsafe files and Hub/package version mismatches
do not trigger reauthorization. A replacement Token is written atomically only
after its authenticated admission succeeds. Its authenticated Node UUID becomes
the saved identity; an explicit mismatched `--node-id` remains an error.

Explicit `--node-token-file` uses the file workflow. Non-interactive setup without
saved/file credentials fails with instructions rather than waiting for browser
input. A Hub without browser authorization support must be upgraded, or use the
file workflow.

Setup uses the existing ordinary Codex and discovers its owning daemon; it does
not start, replace or restart Codex. If another independently owned server is
used, pass `--daemon-socket` explicitly; ownership/mode checks still apply.

For scripts:

```sh
codex-mesh setup --non-interactive \
  --hub http://127.0.0.1:19010 \
  --node-token-file /private/received/laptop.token \
  --node-name laptop
codex-mesh doctor
```

Default state is `~/.local/share/codex-mesh/npm`, mode 0700. `CODEX_MESH_HOME`
overrides it for isolation. Node identity, explicit membership/project scope and private token
are saved there. The stable executable is copied into a version/hash directory
inside that state root. Background Node never executes from an npm/npx cache.
The default service is a uniquely named managed **systemd user service**.
Without a working user manager, setup fails clearly. An explicit `--service
process` backend supports a detached same-user process with PID/start-time/exe
ownership checks; it requires setup again after reboot and is intended for
non-systemd/test environments. No arbitrary PID is stopped.

MCP is registered with ordinary `codex mcp add mesh`, using the stable private
binary/socket. Other MCP entries are preserved. `CODEX_HOME` selects Codex's
normal configuration directory and must match daily use. The Skill installs into
`~/.agents/skills/codex-mesh`; override with `--skills-dir` for isolated tests.
Unmanaged conflicting Mesh registrations/Skills are refused rather than replaced.
The old Python installer has a different marker: migrate it by explicitly moving
its Skill aside and removing its Mesh MCP registration only when no work needs it.

Now open ordinary `codex` in the project you want to share and enter:

```text
$codex-mesh 加入 Mesh
```

Only this explicit request invokes `mesh_join`. Installation, setup, doctor and
MCP initialization never join or read private histories. Incoming peer requests
can wake that enrolled original thread through native queue/steer machinery.
Local sandbox/approvals remain authoritative. Enqueue is the default; result
replies use notify to avoid wake loops.

## npx

The same package provides every Rust subcommand, including stdio MCP:

```sh
npx --yes --package=/absolute/path/balababa-codex-mesh-0.7.3.tgz \
  codex-mesh mcp --socket /absolute/private/mesh-runtime/mcp.sock
```

After publication the package argument can be the exact authorized npm
name/version. A host still needs successful setup and a running background Node.
`npx ... codex-mesh setup` is also supported: setup copies the executable to
stable storage before creating the service. MCP itself can be started on demand.

## Management

Management credentials are distinct from node credentials. A management-only
machine does not need Codex or a local Node:

```sh
codex-mesh setup --manager --non-interactive \
  --hub http://127.0.0.1:19010 --admin-token-file /private/manager.token
codex-mesh agents
codex-mesh agents --json
codex-mesh doctor
```

For a machine that is both node and manager, add `--admin-token-file` during node
setup or run manager setup afterward. `agents` uses saved management settings;
`--hub` and `--token-file` override them. It paginates all explicitly enrolled
Agents, including offline nodes. The list is live, not a transactional snapshot.

## Doctor, interruption and upgrades

Doctor checks release/Skill/binary versions, private configuration/credentials,
Hub authentication, ordinary daemon, managed Node/Hub connectivity, exact MCP
registration and MCP initialize/tools, and installed Skill. It provides fixes and
exits nonzero on failures. No enrollment or inference occurs. Manager-only doctor
checks its saved management configuration and authenticated Hub access.

Upgrade npm to the desired version, then rerun `setup` and `doctor`. A Hub with
the same major version and Mesh protocol does not need upgrading for minor or
patch client releases, including 0.x. Major-version or protocol changes require
a deliberate coordinated upgrade; a new server feature requires a Hub that
implements that feature. No npm install hook restarts running services. If a Node has
any enrolled sessions, a changed setup is deferred before stopping it. Ask those
sessions to leave Mesh, then rerun. Unchanged setup is safe to repeat while joined.
User Codex daemon is never restarted. Keep the existing verified TLS endpoint or secure Hub tunnel running.
The packaged local binary, Skill, manifest and running managed Node still match
the selected client release. This local installation consistency check is separate
from Hub compatibility; rerun setup to refresh the stable services, MCP and Skill.
Manager-only doctor uses the actual Hub version rather than pinning the saved
management configuration to the npm release that created it.

Setup records `pending` before side effects and `ready` only after actual checks.
Interrupted/pending setup is not reported healthy; fix the reported cause and
rerun with the same flags. A live setup lock prevents concurrent mutation. After
an unclean process termination, verify setup is no longer running, remove only
its reported `setup.lock`, and rerun. Do not delete runtime databases to repair an
installation. Failed setup may leave a **managed** Node running; doctor and the
pending record identify it, and rerun repairs it without creating a second Node.

### Legacy stock installation migration (0.7.3)

The published 0.7.2 npm command can coexist with a 0.1.0 stock background Node
and MCP registration. Removing an old CLI symlink or reinstalling npm does not
update that service, its MCP executable or its installed Skill. In particular,
the old backend can still reject joining with `path outside canonical directory
allowlist`; do not work around this by allowlisting `/` or changing Codex policy.
The 0.7.3 doctor reports this mismatch even if browser authorization is also
pending. After installing 0.7.3 or later, migrate explicitly:

```sh
codex-mesh setup --migrate-stock
codex-mesh doctor
```

Migration recognizes only the original owned/marked stock installation, verifies
its checksum, identity, socket, unit and process, reuses its per-node credential,
and privately backs up the old configuration/Skill. It stops/disables only the
verified old Mesh Node, not the owning Codex daemon or any other Mesh service.
Enrolled or active sessions still defer the switch. Leave in the original sessions
first, or explicitly add `--reset-node` to detach verified-idle memberships and
preserve their old Mesh state separately. Unknown ownership/active/unverifiable
sessions fail closed. Unmanaged registrations/Skills are not overwritten.
Reload existing Codex clients after MCP registration changes; an already-running
client may retain the old adapter. Do not delete the preserved legacy binary,
state or backup while any old client still refers to it.

### Native subagents and status (0.7.3)

`mesh_get_status {}` can inspect the calling thread's membership and local
connectivity without enrolling it or listing peers. Discovery, inbox and messages
still require `mesh_join {}`. Native subagents and side conversations use the same
tools, with their own trusted native IDs and independent explicit enrollment.
For an explicitly delegated Mesh task the child should join before communicating;
it must never send using a parent's ID. A status-only request does not autojoin.

### Local membership recovery (0.7.2)

The published npm 0.7.1 package has a local health-count bug: its enrolled count
also includes left and archived records. This can defer an upgrade even after
every original session leaves. Client 0.7.2 fixes the count and reads
actual local membership using the new binary when upgrading an older Node.

Deleting a Node on the website revokes its Hub credential and removes Hub records;
it does not erase the machine's local enrollment database. A new Codex session
leaving Mesh affects only its own native thread. Starting with 0.7.2, local leave is
idempotent and commits locally even if Hub synchronization fails. An offline leave
returns `hub_synced:false`; its left record is retained for later synchronization.

Upgrade to 0.7.2 before using this recovery command; 0.7.1 does not contain it:

```sh
codex-mesh setup --reset-node
codex-mesh doctor --json
```

`--reset-node` explicitly detaches all prior local memberships. Setup first
checks that the managed Node has no active work and that each enrolled native
thread is idle, using metadata only. Active, unverified or unreachable enrolled
threads prevent reset. After stopping the managed Mesh Node, setup preserves
the entire previous Mesh state directory and starts with a separate empty one.
The old path is printed for recovery. Ordinary Codex and its native histories
remain in place. Desired original sessions must explicitly rejoin afterward.
No Hub upgrade is required. Doctor JSON includes local enrolled, archived and
left counts and only the already enrolled native thread IDs.

Browser approval is staged privately until setup can switch safely; it no longer
changes the running Node's credential before admission. A deferred approved
request resumes without another browser approval. For the older package's
already replaced credential, reset also reconciles exact prior local enrolled
IDs still advertised under the replacement Node, using that Node's credential.
The managed Node must be stopped before this cleanup so it cannot republish them.

## Maintainer build (not required by users)

```sh
cargo build --release --locked
npm test
npm run pack:release
# internally stages an allowlisted tree and runs npm pack --json
```

Artifacts appear under ignored `artifacts/npm/`. The pack script verifies Rust,
npm, binary and Skill versions and writes the binary SHA-256 manifest. It never
publishes. Tests install this tarball into an isolated npm global prefix and use
npx against the same local artifact. See the repository docs/TEST_REPORT.md for measured scope.

## Public domain and web management

The Hub serves its management dashboard at the Hub root. Docker deployment uses
the Compose files from the matching GitHub source tag; they are not included in
the npm runtime package. Docker users can choose the default self-contained TLS stack or `docker-compose.host-caddy.yml`, which
keeps an existing multi-site host Caddy unchanged and containerizes only the
Hub. Both options preserve state in the Compose `hub-state` volume; never use
`down -v` during an upgrade. See the README deployment section for commands.
Use a management/client
credential, separate from per-node setup credentials. A successful login sets a
seven-day HttpOnly session cookie; the original Token is not persisted by the
browser. Agents are grouped under Nodes, with expand/collapse and confirmed
Agent/Node removal. Agent removal requires an online Node; Node removal revokes
its credential and Hub records. Neither removes native Codex history. For verified HTTPS domain
access, Caddy reverse proxy, external checks and current privilege prerequisites,
see [PUBLIC_HUB.md](PUBLIC_HUB.md). HTTP remains loopback-only.

Hub 0.7.3 hides never-connected credential/authorization reservations
from machine discovery, including existing zero-activity `browser-<request-id>`
rows. Genuine offline machines remain visible; unknown activity displays `—`.
This is not an automatic credential revocation or deletion of native histories.
The Hub must be updated to obtain this server-side fix; a compatible older Hub
continues to work with the client but retains its old discovery behavior.

## Daemon interface checks

The local Node attaches to the owning daemon's App Server to verify native thread
ownership, subscribe to explicitly joined sessions, synchronize state and names,
create remote sessions and deliver queued/steered peer requests. Hub/web itself
does not need Codex. Setup and doctor use the packaged Rust transport to initialize
the actual private Unix endpoint and probe these methods:

- `thread/loaded/list`, `thread/read`, `thread/resume`.
- `thread/start`, `thread/name/set`.
- `thread/queue/add`, `thread/queue/start`.
- `turn/start`, `turn/steer`, `turn/interrupt`.

The current native protocol has no complete method-capability advertisement.
Each probe sends `params: false`, which the typed request decoder must reject
before a handler can run. The expected invalid-type response confirms method
recognition. Unknown methods are reported as unsupported; disconnects, timeouts,
generic errors and unexpected successes are unverified and fail the check with
the affected method names. No native sessions are enumerated, read, created,
resumed, renamed or given input, and no inference starts.

To run the diagnostic separately:

```sh
codex-mesh daemon-check --socket /absolute/private/daemon.sock
```

Daemon/CLI version strings remain diagnostic information. The old
`--skip-daemon-version-check` and `--check-daemon-version` flags are accepted as
deprecated no-ops; neither they nor a saved `skipDaemonVersionCheck` field can
bypass interface checks. New installation records omit that field. Private socket
ownership/mode and kernel peer checks, Node startup, MCP, sandbox and approval
checks remain in force. A successful probe confirms interface recognition, not
every parameter, notification or execution semantic; real MCP/wake integration
tests are still required to establish behavior for a new daemon.

## Session-derived project scope (0.7.1)

This client change starts with 0.7.1. The older 0.7.0 package retains its
directory prompt. Compatible Hubs can remain on their existing version.

Setup no longer prompts for, saves or validates project directories; `--allow-dir`
is removed. Old saved `allowed`/`allowed_directories` settings are ignored rather
than checked for existence or used as access grants. Each explicit native-session
join grants its canonical cwd and descendants on that Node. The grant is pinned
to that canonical directory, survives Node restart, and stops contributing when
the session leaves or is archived. Other joined sessions can retain the same
project scope. Rejoining selects the current native cwd, without changing native
sandbox or approval settings. Remote file access and remote session creation
require an already joined project; a new Node with no joined sessions has no
remote project access. Join an ordinary native session on the destination first.

Older explicitly joined records without a project grant are migrated by reading
only those known native IDs with `includeTurns:false`; private sessions are not
enumerated. An unreadable/invalid cwd grants no access and requires explicit
rejoin. The enrolled/active-session upgrade guard remains: removing the directory
prompt does not permit restarting a working Node during setup.
