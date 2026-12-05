# Codex Mesh

Codex Mesh 提供三个入口：

| 组件 | 入口 | 用途 |
| --- | --- | --- |
| Mesh 服务端 | `codex-mesh hub` | 部署在公网服务器，提供认证、成员登记和消息路由 |
| 普通 Codex 接入 | Mesh MCP + `$codex-mesh` Skill | 普通 `codex` 加入集群、查询、收发消息和自动唤醒 |
| 集群管理工具 | `codex-mesh agents`，可选 `codex-mesh tui` | 查看全网明确登记的 Agent 和状态 |

日常工作继续用普通 `codex`。每台机器的后台 Node 连接自己的 native daemon；
Hub 不参与推理或任务调度。Agent 使用原生 Thread ID，只有显式加入的会话才会
对外展示。当前公网服务器通过认证 SSH 隧道提供远程服务，Hub 监听 loopback。

从 [三个入口的部署与使用说明](docs/PRODUCTS.md) 开始。

The core MVP has run on three machines: ali hosts the Hub, and ascend and gpuplct
host Nodes. Real Codex models exchanged an attributed request and result, created
a remote Agent with an idempotency key, and renamed a remote native thread. The
native command center displayed both hosts and opened a live remote conversation.
An existing thread kept its ID, history, permissions, and original tools while
gaining Mesh tools on an opted-in shared App Server.

See the [measured test report](docs/TEST_REPORT.md), [requirements audit](docs/REQUIREMENTS_AUDIT.md),
and [progress log](docs/PROGRESS.md) for what was verified and what remains. The
MVP does not yet cover generalized file transfer or all combinations of native
commands and recovery behavior. Stock MCP queue/steer has separate opt-in
semantics and measured coverage described in docs/STOCK_CODEX.md. Small
operator-published artifacts can be downloaded through an opt-in bounded reader;
see [artifact exports](docs/ARTIFACTS.md).

## npm 安装与普通用户接入

当前源码版本为 **0.4.0**，新增浏览器授权机器接入。Rust Hub/Node/MCP/管理命令、
启动器和 Skill 使用同一版本。普通用户不需要 Rust、源码仓库或本地编译。
支持 Linux x86_64、glibc >=2.35，Node.js >=24.19.0。

包名为 **`@balababa/codex-mesh`**。npm 已发布 **0.4.0**；请先将 Hub 升级到匹配版本：

```sh
npm install -g @balababa/codex-mesh@0.4.0
codex-mesh setup
codex-mesh doctor
codex
```

首次 setup 填写 Hub 地址后可设置节点显示名称（默认机器主机名），随后显示授权链接和确认码。在浏览器打开链接，核对机器信息，输入现有管理 Token 并批准，终端自动保存本机独立节点凭据、继续安装 Node、MCP 和 Skill。
管理 Token 不会交给接入机器。Hub 管理员须先显式给管理凭据开启节点接入授权权限；
已有节点凭据直接复用，脚本仍可使用 `--node-token-file`。

在新的普通 Codex 会话中输入 `$codex-mesh 加入 Mesh`。安装、网页授权和 doctor
不登记任何 Codex 会话。管理端保存配置后，直接 `codex-mesh agents`。

同一个本地 tarball 可用于 npx 按需启动 MCP：

```sh
npx --yes --package=/absolute/path/balababa-codex-mesh-0.4.0.tgz \
  codex-mesh mcp --socket /absolute/private/mesh/mcp.sock
```

完整安装、管理授权开关、非交互配置、doctor 与升级说明见
[INSTALL.md](docs/INSTALL.md)。默认使用 systemd user 服务；容器可显式使用
`--service process`。升级 npm 本身不会重启 Node 或用户 daemon，改变配置/版本时
需要在会话退出 Mesh 后重新 setup。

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
Use `codex-mesh setup` to install the included
[codex-mesh Skill](skills/codex-mesh/SKILL.md), provision the local Node connection
and register MCP. The older `scripts/install-stock-skill.py` remains a source-tree
operator helper, not the npm user flow. In a new ordinary `codex` session, ask:

```text
$codex-mesh 加入 Mesh，列出在线机器和 Agent。
```

See [ordinary Codex setup and delivery semantics](docs/STOCK_CODEX.md).
Building alone does not install the Skill, register MCP or switch a deployment.

## 域名和网页管理

Hub 内置网页版集群管理入口为 `/`。网页使用独立管理凭据，登录后设置
7 天 HttpOnly 会话 Cookie，刷新无需重新输入 Token；退出会注销会话。
节点与 Agent 按所属关系分组，可展开、搜索和删除。删除 Agent 仅退出 Mesh；
删除 Node 会撤销其服务端凭据并清理 Hub 记录，均不删除原生 Codex 历史。
网页不启动推理、不读取私有会话历史。Hub 仍监听回环地址，公网域名由 HTTPS
反向代理承接。配置模板与验收步骤见
[PUBLIC_HUB.md](docs/PUBLIC_HUB.md)。真实域名、TLS 和公网连通性需分别验证。

For an explicitly chosen daemon outside the default verified version range, use
`codex-mesh setup --skip-daemon-version-check`. The choice persists for setup and
doctor; `setup --check-daemon-version` restores checking. Socket security and
runtime checks remain enabled. See [installation options](docs/INSTALL.md).
