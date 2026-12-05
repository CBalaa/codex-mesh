# Host setup for packaged Mesh 0.3.0

The Skill supplies instructions; MCP performs actions; a persistent local Node
receives messages and wakes explicitly enrolled native sessions. Installing or
loading this Skill does not enroll anything.

A host operator installs the authorized npm package (or its local release tarball),
then runs `codex-mesh setup` and `codex-mesh doctor`. Setup needs a running owning
ordinary Codex daemon, a reachable authenticated Hub, a per-node token **file**
issued by the Hub operator, and explicit allowed project directories.

```sh
codex-mesh setup --non-interactive --hub http://127.0.0.1:19010 \
  --node-token-file /private/node.token --allow-dir /absolute/project
codex-mesh doctor
```

Use `codex-mesh setup --help` for interactive, managed service and isolation
options. Default setup uses a systemd user service and installs a stable binary;
no daemon restart or replacement is needed. Never pass token values as arguments.
Hub access uses authenticated SSH loopback forwarding until verified TLS exists.

MCP registration and Skill installation are per host/client. A newly opened
ordinary Codex session can discover them; an already loaded client may need its
supported reload or a new session. Do not call mesh_join merely to diagnose an
installation. Doctor checks readiness without inference or enrollment.

For an npm/npx MCP entry, first complete host setup, then use the exact authorized
package version with `npx --yes --package=<package>@0.3.0 codex-mesh mcp --socket
/private/mesh/mcp.sock`. The Node remains in stable managed storage. The package
name is `@balababa/codex-mesh` under the maintainer personal scope; registry
installation requires publication of that version. Do not install the unrelated unscoped `codex-mesh` package.

An existing unmanaged Mesh Skill/MCP registration must be migrated explicitly;
setup refuses to overwrite it. A changed setup is deferred while sessions are
enrolled; ask them to leave before upgrading. Preserve local approvals/sandbox.
