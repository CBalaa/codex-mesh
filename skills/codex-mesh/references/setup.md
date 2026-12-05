# Host setup

A skill supplies instructions; it does not start a Node or configure credentials.
A host needs a Mesh Node attached to its owning ordinary Codex daemon, a private
local MCP socket, and registration of the stdio adapter:

```sh
codex mcp add mesh -- /absolute/path/codex-mesh mcp --socket /absolute/private/node.sock
codex mcp list
```

Use the repository's `docs/STOCK_CODEX.md` for operator provisioning. Do not
register a nonexistent endpoint or restart the user's daemon. A newly opened
Codex session can discover the installed Skill and MCP registration; already
loaded clients may need their supported MCP reload or a new session.

Install the Skill and register an already-running local Node together with:

```sh
python3 scripts/install-stock-skill.py --binary /absolute/path/codex-mesh --socket /absolute/private/node.sock
```

The installer validates MCP initialization/tools and the private socket before
registering. It does not enroll sessions, create credentials, or start services.
