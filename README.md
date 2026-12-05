# Codex Mesh

A masterless, session-native, self-hosted collaboration network for Codex agents.
This project extends the native Codex experience using an authenticated Rust Hub,
outbound Nodes, and an App Server compatible router. Codex owns native thread
identities, histories, names, model execution and approvals.

The core MVP has run on three machines: ali hosts the Hub, and ascend and gpuplct
host Nodes. Real Codex models exchanged an attributed request and result, created
a remote Agent with an idempotency key, and renamed a remote native thread. The
native command center displayed both hosts and opened a live remote conversation.
An existing thread kept its ID, history, permissions, and original tools while
gaining Mesh tools on an opted-in shared App Server.

See the [measured test report](docs/TEST_REPORT.md), [requirements audit](docs/REQUIREMENTS_AUDIT.md),
and [progress log](docs/PROGRESS.md) for what was verified and what remains. The
MVP does not yet cover authorized active-turn peer steering, generalized file
transfer, or all combinations of native commands and recovery behavior. Small
operator-published artifacts can be downloaded through an opt-in bounded reader;
see [artifact exports](docs/ARTIFACTS.md).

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
python3 scripts/deploy-test-cluster.py --apply --native-package artifacts/native/package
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
  --codex artifacts/native/package/bin/codex-mesh-native -- agents
```

Press F6 to switch between the global and local roster. Select a session and
press Enter to use its ordinary Codex conversation. Within a connected session,
`/mesh nodes`, `/mesh agents`, `/mesh inbox` and `/status` show cluster state.
`/send <session-id-or-name> <message>` sends an ordinary message;
`/spawn <node> <absolute-directory> <name> [initial task]` creates a real native
Agent in an allowed destination directory. Quote names or directories with spaces.
Existing sessions are published only after explicit enrollment; the
[protocol guide](docs/PROTOCOL.md)
explains shared App Server attachment and the opt-in for attaching model tools.
`codex-mesh local` launches ordinary local Codex without contacting the Hub.
Read [AGENTS.md](AGENTS.md) before contributing.

## Ordinary Codex through MCP

An additional opt-in path lets an unmodified Codex session use Mesh through a
private local MCP adapter while its Node attaches to the same native daemon.
Explicit joins preserve the native thread ID; request messages can wake the
original thread through the native queue, with generated source headers.
See [ordinary Codex setup and delivery semantics](docs/STOCK_CODEX.md).
This build does not automatically switch the existing test deployment.
