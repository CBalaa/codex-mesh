# Codex Mesh

A masterless, session-native, self-hosted collaboration network for Codex agents.
This project extends the native Codex experience using an authenticated Rust Hub,
outbound Nodes, and an App Server compatible router. Codex owns native thread
identities, histories, names, model execution and approvals.

**Development in progress.** This is not yet the completed MVP. See
[progress](docs/PROGRESS.md), [upstream analysis](docs/UPSTREAM_ANALYSIS.md), and
[implementation plan](docs/IMPLEMENTATION_PLAN.md). Real acceptance results will
be recorded separately from unit tests.

The Rust Hub/Node are running on the authorized three-machine test fleet. Native
thread enrollment preserves IDs/history, and remote create retries return the
same native ID. Real native remote execution, streaming, approval denial,
interruption and frontend reconnect have been measured. Fresh-session peer wake
currently needs an HTTP-compatible native protocol fix; full Agent-to-Agent and
rendered global TUI acceptance are not yet passed. See [test report](docs/TEST_REPORT.md).

## Build

```sh
cargo build --locked
cargo test --workspace --locked
cargo run -- --help
```

Mesh services require Rust 1.95 or newer. Building the separate native TUI patch
uses the upstream pinned Rust 1.99.1 toolchain without changing your default:

```sh
./scripts/prepare-upstream.sh
./scripts/build-native.sh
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

The authorized test-fleet deployment and status commands are:

```sh
cargo build --release --locked
python3 scripts/deploy-test-cluster.py --apply
python3 scripts/deploy-test-cluster.py --status
target/release/codex-mesh rpc --hub http://127.0.0.1:19010 \
  --token-file .mesh/cluster/client.token mesh.list_nodes
```

The script provisions only project-owned user services, credentials and allowlisted
test workspaces on `ali`, `gpuplct`, and the local machine. Read
[deployment instructions](docs/DEPLOYMENT.md) before running it on another setup.
The native UI launcher is:

```sh
target/release/codex-mesh tui --hub http://127.0.0.1:19010 \
  --token-file .mesh/cluster/client.token --node ascend \
  --codex artifacts/native/codex-mesh-native -- agents
```

This command is under active integration testing; its existence is not a claim
that full TUI acceptance has passed. With Mesh disabled, `codex-mesh local --`
launches ordinary local Codex without contacting the Hub. Read
[AGENTS.md](AGENTS.md) before contributing.
