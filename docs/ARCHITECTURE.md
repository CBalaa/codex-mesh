# Architecture

Status: runnable tested core MVP; remaining requirements are tracked in REQUIREMENTS_AUDIT.md.

Codex Mesh adds a Rust transport and persistence layer around the official Codex
App Server. Native Codex owns thread IDs, histories, task names, models, approvals
and execution. The separate `codex-mesh` executable never replaces `codex`.

Hub runs without Codex. Nodes initiate authenticated WebSocket connections
over verified TLS or SSH. Hub stores cluster metadata, durable inboxes, routing,
deduplication and audit records in SQLite. Each Node has a persistent UUID distinct
from its display name. Each native thread is registered explicitly and bound to
its Node credential. Nodes use one project-owned shared App Server, not one per
thread. Independent live servers require explicit endpoint attachment or an idle,
operator-confirmed ownership handoff; never concurrent control.

Hub retains an App Server compatible router for native protocol clients and
operator integrations. Native request IDs
must be mapped per client and per destination, and server approval requests routed
back to the owning client. Events retain native thread IDs. Execution and file
operations stay on the destination. Host-prefixed display paths must never become
execution paths. The authenticated loopback bridge and upstream native patches
are retained; the CLI no longer launches a separate management TUI. The bridge
currently has no production caller and remains compiled with its security tests.

New Mesh threads receive native dynamic tools at creation. Existing loaded
threads can opt into the pinned additive Mesh namespace through
`thread/mesh/join`; the original native actor, ID, history and permissions remain
in place. Tool callbacks provide threadId from the trusted App Server channel.
Neither model arguments nor client-supplied sender IDs establish identity.
Independent running servers require explicit endpoint ownership; they cannot be
arbitrarily taken over. See UPSTREAM_ANALYSIS.md for the verified attachment scope.

Membership, transport connectivity and native task state are independent. Hub
receipt, Node receipt and Agent processing are distinct delivery stages. SQLite
inboxes use unique message IDs and per-recipient ordered handling. Only explicit
request messages with opt-in auto wake may start inference; acknowledgments,
results and notifications do not start loops. Busy/approval-blocked Agents queue
messages. Restart recovery must consult durable native state before replaying a
turn; uncertain outcomes require reconciliation rather than duplicate execution.

Local upgrade admission counts only `sessions.joined=1`; left and archived
records remain available for Hub reconciliation without counting as enrollment.
Setup reads this exact local state with the new packaged binary, so an older
running Node's historical aggregate health count cannot permanently block its
upgrade. Local leave revokes membership and project access before attempting Hub
synchronization, including when the old Node credential was revoked. Leaving an
unjoined native thread is an idempotent operation and never creates a record.

The 0.7.2 `setup --reset-node` recovery path deliberately detaches old Mesh
memberships. It checks native metadata for only known enrolled IDs with
`thread/read(includeTurns:false)`; active, unavailable, unknown and mismatched
responses prevent reset. Only the managed Node may be stopped. Setup then uses a
fresh private Node state directory and preserves the original directory in full;
no native thread is interrupted, copied, deleted or implicitly rejoined. A changed
Node UUID also gets fresh state after the enrollment guard passes, avoiding the
reuse of prior identity grants, messages and create journals. The public 0.7.1
package predates this recovery path; Hub protocol and schema are unchanged.

MVP security boundary: trusted operators and separately authenticated peer Nodes.
Remote creates are bounded and restricted to canonical destination directories
derived from explicitly joined native-session cwd grants, not setup allowlists;
no permission mutation or deletion by Agent tools. Credentials reside in mode-0600
runtime files and are never logged or copied from Codex authentication storage.

## Stock Codex MCP compatibility

A separately configured Node can attach to an ordinary native daemon and expose a
private same-user Unix socket to the stdio MCP adapter. Codex adds threadId to MCP
call metadata; the adapter passes this identity over the protected local socket,
and Node verifies native ownership and explicit enrollment. No Hub operator token
is exposed to model calls. This is a trusted-local-user boundary, not cryptographic
attestation against arbitrary processes running as that same user.

Host opt-in `stock_message_input` enables labelled peer requests through native
user-input queue/steer machinery. Header fields are generated from the authenticated
Hub envelope. This intentionally differs from patched correlated tool-output
injection: native user-input role remains visible, and the text header supplies
provenance rather than a new native authority level. Enqueue uses atomic idle-only
queue start; steer uses an expected active Turn ID. Default callbacks and result
notifications cannot trigger a wake loop. See STOCK_CODEX.md for scope and limits.

## Product entry points

The repository exposes three user surfaces: the authenticated Hub service, an
ordinary Codex MCP adapter plus discoverable `codex-mesh` Skill, and the standalone
`codex-mesh agents` read-only cluster overview.
The per-host Node is client infrastructure joining the owning native daemon to
the Hub; it is not a separate Agent identity or scheduler. Overview needs only a
client credential, follows list pagination, and does not launch Codex or inspect
private histories. See PRODUCTS.md for provisioning and daily commands.

## npm 0.2.0 packaging and admission

One npm package bundles the existing Rust binary and Skill, with a version and
SHA-256 platform manifest. JavaScript only launches that binary or performs local
setup/doctor; it does not implement a second Mesh protocol/transport. The release
currently contains Linux x64 GNU only. Setup installs a private immutable binary
copy and a uniquely managed systemd user Node service (explicit detached process
backend for non-systemd/test use). MCP remains on-demand stdio; Node persists to
receive/wake. Setup never enrolls; doctor uses authenticated admission plus local
health counts and MCP discovery, never native session enumeration or inference.

The Hub-host local credentials issuer atomically adds per-node/client grants. New
HTTP/WS authentication rereads the private grant file; existing connections retain
their grant, so this is hot admission, not immediate connection revocation.
`GET /v1/node/check` verifies node credential/identity/version without joining a
Mesh Agent; local private Node health exposes only counts/connectivity/version.
Setup validates the selected Node credential before service changes. Management
credentials live in a separate saved configuration, used only by operator tools.
Changed setup stops a managed Node only when its enrolled/active counts are zero;
unchanged setup retains the process. No npm install hook restarts anything.
Setup has no project-directory prompt or manual directory configuration. Node
persists canonical per-session project grants, uses only currently joined grants
for file/create requests, and restores legacy membership scopes from native
metadata for those explicit IDs only. No joined session means no remote project
access. Leaving/archiving revokes that session's contribution; native sandbox and
approval validation remains unchanged. A Node advertises the informational
`project_scope: enrolled_session_cwd` capability rather than a configured list.

Unreleased stock migration explicitly adopts only the verified original stock
installation: matching binary hash, MCP socket/Node identity, private configuration
and credential, marked Skill, and matching managed systemd unit/process. npm CLI
installation alone never switches an old Node/MCP. `setup --migrate-stock` reuses
the credential/state and privately backs up configuration/Skill before stopping
and disabling only that verified legacy Node. Existing enrollment/active-work
guards still apply; deliberate `--reset-node` additionally verifies native idle
metadata and isolates the old Mesh state. Codex itself is never restarted.
If the verified stock Node does not expose the health interface, migration checks
only its explicitly enrolled native IDs with `includeTurns:false` instead; active,
unverified or unreachable metadata still blocks the switch. It does not infer
interface support from a version string or ignore a general health failure.
A pending migration can repair the exact old MCP registration using its private
verified source backup, provided the old unit remains inactive. This does not
authorize overwriting an unrelated registration or taking over a revived Node.

Local `mesh_get_status` accepts a trusted native ID that is loaded by the owning
daemon without enrolling, resuming, remembering or publishing it. Unenrolled
status exposes only that thread's membership and local connectivity, not peers or
private histories. Discovery, inbox and messaging still require explicit join.
Native subagents, forks and side conversations use their own MCP `threadId`;
they can explicitly join independently and never inherit a parent's identity or
membership. A delegated Mesh task authorizes the child's own explicit join;
merely querying status or spawning a child does not.

## Hub web management

Unreleased discovery excludes credential-only Node reservations: a never-connected
browser approval or admission probe is not a machine. A successful hello supplies
the real display metadata/last-seen time; opening a WebSocket alone does not mark
an unused credential as a live machine. Previously connected offline Nodes, and
legacy Nodes that own Agents, remain visible. Reservations and their credentials
remain revocable and count toward admission limits. No schema migration or data
deletion is needed to hide old zero-activity placeholders. The dashboard renders
unknown/nonpositive/invalid activity as `—`, never the Unix epoch. These discovery
and dashboard changes require an updated Hub, independent of client compatibility.

Hub embeds HTML/CSS/JavaScript at `/`, `/dashboard.css`, `/dashboard.js`. Public
assets contain no metadata or credentials. `POST /v1/web/session` validates a
client bearer Token and returns an opaque random session in an HttpOnly,
SameSite=Strict cookie (Secure with an HTTPS public URL). Neither the browser nor
the session store contains the original Token. Sessions expire after seven days,
are bounded to 1024, live in Hub memory and therefore require login again after a
Hub restart. Each use reloads the underlying grant, so management revocation also
invalidates existing cookies. Logout removes both the server session and cookie.

The same-origin RPC methods are `mesh.list_agents`, `mesh.list_nodes`,
`mesh.delete_agent` and `mesh.delete_node`; node credentials are rejected. Exact
operation ACLs still apply. Agent pagination uses batches of 500 and native Thread
ID deduplication. The UI groups joined Agents under their owning Node, with
independent expand/collapse, search and confirmation before deletion.

Agent removal requires the owning Node to be online. Hub first calls `node.leave`
so the Node durably clears local membership and cannot re-advertise the Agent on
reconnect, then marks Hub membership `left`. Node removal atomically deletes only
that Node's grant from the shared credential document, closes its active
connection, and removes its enrollment, Mesh message, Agent and Node metadata.
Other credentials remain intact. Neither action deletes a native Codex session or
history, and neither is a peer-model operation. CSP, no-store, frame denial and
textContent rendering constrain browser exposure. A verified HTTPS proxy must
front the still-loopback-only Hub for public domain use.

## Browser-authorized node admission (0.4.0)

Interactive first setup asks for a display name (hostname by default), then
prints a short-lived `/activate/<request-id>` link and confirmation code. Node
hello carries that display name, so internal credential labels such as
`browser-<request-id>` are not used as the dashboard machine name. Legacy management credentials approve only after the
Hub operator explicitly enables `can_enroll_nodes`; existing `client`
role/default operation grants never imply this permission. Password-authenticated
accounts may enroll Nodes into their own account. The dashboard reads only that
account's metadata; the separate activation
page can approve/deny node admission, never enroll a Codex thread or run inference.

CLI generates a random per-machine Node Token and independent claim secret,
fsyncs private resumable state, and sends only their SHA-256 hashes. Hub persists
the request, fixed Node UUID and code in SQLite. Approvals transition through
`approving` before an idempotent credential-file update using the issuer's lock
and atomic replacement. Restart recovery and authenticated polling repair an
interrupted update; one failed credential provisioning leaves its request for
repair without preventing the Hub from serving other traffic. Hub never stores
or returns plaintext Node Tokens. The approved CLI validates admission, atomically
saves its token and confirms completion before continuing setup.

Links use explicit validated Hub `--public-url`, not forwarded Host headers.
Only HTTPS origins or loopback HTTP are allowed. Requests expire after 10 minutes;
approved credentials remain recoverable. URLs expose neither manager credentials
nor claim secrets. Public metadata contains only self-reported machine information,
code, expiry and status. Claim-bearing polls/completion are separate from
manager-authorized approval, have bounded bodies and rate limits, and use no-store.
The activation page shares the dashboard's opaque management cookie; a new Token
login establishes that session before approval, and an existing session needs no
second Token entry. CLI revalidates activation URLs against its configured origin
and exact request path before opening them.

Pending client records survive clean interruption; unclean termination retains
the existing explicit stale-lock repair. File-based and saved-node credentials
remain supported. If the default saved Node Token receives HTTP 401, interactive
setup offers browser reauthorization with a default-negative confirmation. The
old Token remains until a replacement has authenticated and been atomically
saved. Explicit token files, non-interactive setup, transport failures and version
mismatches never enter this prompt. The authenticated grant determines the Node
UUID after reauthorization and recovery; an explicit `--node-id` is still checked.
Non-interactive setup never waits for human browser approval. Hub/package
compatibility requires the same major version and Mesh protocol version 1,
explicitly including 0.x releases. Minor/patch client upgrades do not require a
matching Hub upgrade. New server features still require a Hub implementing them.
Setup and doctor probe required methods on the actual owning daemon instead of
using its version as a compatibility gate. They reuse the Rust App Server
transport and send invalid typed parameters, never accessing session state or
starting inference. Unknown methods are unsupported; ambiguous probe results
fail as unverified. Local package/binary/Skill/Node consistency remains exact.
These compatibility changes start with client 0.7.0; the older 0.6.0 client
retains its previous checks. No public deployment, publication or
ordinary daemon restart is an implicit part of upgrading packages.

Starting with 0.7.2, setup stages an approved browser credential in the existing private
authorization record instead of replacing the live Node token before admission.
Deferred setup resumes that approval without reopening the browser, revalidates
the grant and activates the credential only after the managed Node can switch.
For an older setup that already replaced the live token, explicit reset also
reconciles stale Hub memberships after stopping the old Node. It queries only
known local enrolled native IDs and leaves only exact matches owned by the
currently authenticated Node, using that Node credential over the existing
authenticated WebSocket and protocol 1 methods. This prevents a fresh local
state directory from leaving older republished members advertised on the Hub.


## Multi-account isolation (0.6.0)

A single Hub and SQLite database serve multiple independent accounts. Every
credential and Mesh record has an internal `account_id`; the native Thread ID
remains the Agent identity within that account. Node/Agent foreign keys and
message/create idempotency keys include the account, so identical UUIDs or display
names in different accounts cannot overwrite or block one another. Account IDs are
authorization metadata, not credentials.

The `legacy`/`owner` account is created by the transactional schema migration. All
pre-0.6 credentials and records map to it, preserving existing Tokens and data.
New accounts use random UUIDs. A server operator can issue account-bound client or
Node Tokens with `credentials issue --account-id`; browser-approved Node grants
carry the approving account automatically.

Passwords use Argon2id with random salts and the encoded PHC string in SQLite.
Password work runs on at most two blocking tasks, with login rate limits. Opaque
seven-day web sessions remain in Hub memory and are checked against account status
and authentication version on every use. No JWT or browser credential storage is
used. Administrators can create, disable/enable and reset users, but administer
accounts only: their own Mesh queries and native routes remain tenant-scoped.
Disabling an account revokes its web sessions and closes its existing Node/client/
native connections; other accounts remain connected.

All Node/Agent/message queries, routing calls, native controller leases and pending
responses carry account scope. Internal broadcast events are filtered by account
before delivery and the internal account tag is removed. Maintenance may scan all
accounts for liveness/delivery, but routing uses composite account/Node keys.
Browser activation requires login and binds the request on first approval; other
accounts receive the same unknown-enrollment response. Existing confirmation,
claim, recovery and no-automatic-join rules are unchanged.

The separate `/login` page adapts Pico's official v1-sign-in template using a fixed,
locally embedded CSS file and no frontend runtime. The dashboard and activation
pages retain their existing structure. Unrestricted public registration, social
login, email recovery and cross-account administration views are intentionally
absent. Registration is instead possible with a one-time invitation issued by any
enabled account.


## Invitation-only registration

Every enabled account can issue one-time invitations without gaining user-admin
privileges. An invitation is a random 64-hex code shown once; SQLite stores only
its digest, inviter, timestamps, revocation and invitee. At most eight active
invites per account and 256 globally are kept. Codes expire after 24 hours and can
be revoked only by their inviter.

Registration hashes the proposed password, then performs an immediate transaction
that revalidates the invitation, creates a non-admin account and marks the code
used. Duplicate or concurrent redemption cannot create multiple accounts, and a
username failure does not consume the code. The manually initialized `owner`
remains the bootstrap account; invitation registration cannot assign admin roles.
The `/register` page reuses the same local Pico template and never stores the code
in browser storage.
