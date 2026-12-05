# Implementation and acceptance plan

Scope update, 2026-12-05: the standalone management TUI launcher has been removed.
The original sequence below is historical; future work retains Hub/web, Node,
ordinary Codex MCP/Skill, onboarding and native App Server routing. Native UI
acceptance is no longer a completion requirement for the current product.

1. Environment inventory, pinned upstream source, native protocol runtime probe.
2. Early native TUI routing prototype, before claiming any complete backend.
3. Authenticated Hub/Node transport, SQLite metadata/messages, fencing, reconnect.
4. Native thread create/resume/join/name synchronization and model-callable tools.
5. Global native command center, remote turn/approval/event/file-operation routing.
6. Real ascend/ali/gpuplct acceptance A–H, fault recovery and security tests.
7. Reproducible services/scripts, documentation, resource discovery and artifact API.

The original objective, as amended by the user's current scope, remains the
completion criterion. Passing a small transport test does not prove real inference,
approval, ownership or recovery requirements. Record each acceptance item with
authoritative evidence and gaps.
