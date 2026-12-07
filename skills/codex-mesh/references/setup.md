# Host setup for packaged Mesh 0.7.2

The Skill supplies instructions; MCP performs actions; a persistent local Node
receives messages and wakes explicitly enrolled native sessions. Installing or
loading this Skill does not enroll anything.

Unreleased source changes also let `mesh_get_status {}` report this thread's local
membership/connectivity without joining. Native subagents and side conversations
can use Mesh with their own explicit `mesh_join {}`; parent membership is never
inherited. Discovery, inbox and sending still require joining. Do not autojoin
for a status-only request.

A host operator installs the authorized npm package (or its local release tarball),
then runs `codex-mesh setup` and `codex-mesh doctor`. Setup needs a running owning
ordinary Codex daemon and a reachable authenticated Hub. Setup does not configure
project directories starting with client 0.7.1. An explicit session join grants that
session's canonical working directory for remote project access; native sandbox
and approval policies remain unchanged. A destination needs a joined session
before a peer can create another session in its project. The older 0.7.0 package
still has the directory prompt; this client update requires no Hub upgrade.
The CLI prints a link and confirmation code. On the trusted browser, the user logs
into their own account (or an explicitly authorized compatible management Token),
returns to the activation link, verifies the code and approves. This binds the new
Node credential to that account. Scripts can instead use an explicitly provided
per-node token file. Never ask
for a management Token through model tools or store it in a project.
If you do not have an account, ask a registered user for a one-time invitation
code and register at `/register`; the first `owner` is initialized manually.
Machine authorization does not enroll this Codex session. If an existing saved
Node Token receives HTTP 401, interactive setup asks before browser reauthorization;
declining preserves it. Explicit/non-interactive credential failures never prompt.

```sh
codex-mesh setup --non-interactive --hub http://127.0.0.1:19010 \
  --node-token-file /private/node.token
codex-mesh doctor
```

Use `codex-mesh setup --help` for interactive, managed service and isolation
options. Default setup uses a systemd user service and installs a stable binary;
no daemon restart or replacement is needed. Never pass token values as arguments.
Hub access uses authenticated SSH loopback forwarding until verified TLS exists.
Starting with client 0.7.0, setup/doctor probe the daemon's required native interfaces rather than
gating on its version. Legacy version-skip flags cannot bypass interface checks.
Hub compatibility uses the same major version and Mesh protocol, including 0.x;
minor/patch client upgrades do not require a Hub upgrade. New Hub features still
require server support. The older 0.6.0 client retains the previous checks.

MCP registration and Skill installation are per host/client. A newly opened
ordinary Codex session can discover them; an already loaded client may need its
supported reload or a new session. Do not call mesh_join merely to diagnose an
installation. Doctor checks readiness without inference or enrollment.

For an npm/npx MCP entry, first complete host setup, then use the exact authorized
package version with `npx --yes --package=<package>@0.7.2 codex-mesh mcp --socket
/private/mesh/mcp.sock`. The Node remains in stable managed storage. The package
name is `@balababa/codex-mesh` under the maintainer personal scope; registry
installation requires publication of that version. Do not install the unrelated unscoped `codex-mesh` package.

An existing unmanaged Mesh Skill/MCP registration must be migrated explicitly;
setup refuses to overwrite it. A changed setup is deferred while sessions are
enrolled; ask them to leave before upgrading. Preserve local approvals/sandbox.

Recovery in 0.7.2: website Node deletion does not clear local memberships, and
leaving a new session does not leave other original sessions. Published 0.7.1 also
counts left/archived records incorrectly during upgrade. Client 0.7.2 fixes this
and supports `setup --reset-node` after verifying only enrolled native threads are
idle. It preserves the old Mesh state directory and creates empty state without
stopping ordinary Codex or automatically rejoining any thread. The published
0.7.1 package does not contain this flag. Do not join a session just to make
leave available; unjoined leave is idempotent in 0.7.2.

For an old stock installation, updating the npm command alone may leave a 0.1.0
Node/MCP and its manual allowlist running. The unreleased doctor diagnoses this
separately and `setup --migrate-stock` performs a verified, guarded migration with
private configuration/Skill backups and the original credential. This flag is
not in the published 0.7.2 package. Never broaden a legacy allowlist to `/`.
Reload the native client after switching MCP registrations. Enrolled/active
sessions still block migration unless a deliberate verified-idle reset is used.
The separate Hub fix hiding never-connected browser authorization placeholders
requires updating the Hub; same-major compatibility does not backport features.
