# Codex Mesh development rules

Read docs/PROGRESS.md, docs/ARCHITECTURE.md and the original objective in
/home/chh/.codex/attachments/9ab6617d-1a5c-46fc-b0f8-86459d72b65a/goal-objective.md
before substantial changes. Do actual implementation and report measured results.

* Native Codex Thread ID is the sole Agent identity. Never copy histories to fake joins.
* All Agents are peers; Hub is authenticated infrastructure, never an inference scheduler.
* Only explicitly enrolled sessions may be advertised. Never read private sessions.
* Never replace installed codex, take over the development session, or stop unrelated services.
* Keep credentials, test histories, runtime databases and build outputs out of Git.
* Hub listens on loopback; use authenticated SSH tunnels until verified TLS is configured.
* Use per-node credentials; derive model tool identity from App Server tool-call threadId.
* Canonicalize allowlisted paths at the destination. Do not relax sandbox/approval policies.
* Keep native paths separate from host-prefixed display strings.
* Upstream source lives in ignored upstream/codex; record exact baseline and reproducible patches.
* Run cargo fmt --check, cargo clippy --workspace --all-targets -- -D warnings,
  cargo test --workspace and relevant real integration checks before claiming completion.
* Update docs/PROGRESS.md and docs/TEST_REPORT.md with exact scope and gaps.
* Commit stable units locally. Do not publish/push without user authorization.
