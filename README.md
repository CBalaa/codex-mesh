# Codex Mesh

A masterless, session-native, self-hosted collaboration network for Codex agents.
This project extends the native Codex experience using an authenticated Rust Hub,
outbound Nodes, and an App Server compatible router. Codex owns native thread
identities, histories, names, model execution and approvals.

**Development in progress.** This is not yet the completed MVP. See
[progress](docs/PROGRESS.md), [upstream analysis](docs/UPSTREAM_ANALYSIS.md), and
[implementation plan](docs/IMPLEMENTATION_PLAN.md). Real acceptance results will
be recorded separately from unit tests.

## Build

```sh
cargo build --locked
cargo test --workspace --locked
cargo run -- --help
```

Mesh uses an independent `codex-mesh` executable and never replaces installed
`codex`. A Node needs its machine's normally authenticated Codex CLI; the Hub does
not. The pinned official source is described in docs/UPSTREAM_BASELINE.json.
Upstream Apache-2.0 LICENSE and NOTICE are retained.

## Development safety

Use independent runtime directories, allowlisted test workspaces and per-Node
credentials. The initial Hub binds to loopback and must be reached via an SSH
tunnel or certificate-verified TLS. Codex login credentials are never uploaded to
the Hub. Do not enable unrestricted execution for tests or enroll private threads.

Deployment and full native TUI integration instructions will be added alongside
verified implementations. Read [AGENTS.md](AGENTS.md) before contributing.
