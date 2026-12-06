# 三个使用入口

Codex Mesh 的日常入口是服务端、普通 Codex 接入、集群管理工具。
已发布入口绑定到 **0.5.1**；当前源码是包含多用户隔离的 **0.6.0 候选版本**。
候选实现包含预编译 Rust 二进制、启动器和 Skill。普通用户从 [INSTALL.md](INSTALL.md) 的 npm/setup/doctor
流程开始；下文底层命令也供运维使用。

仓库构建一个独立的 `codex-mesh` 可执行文件，按子命令提供服务；Skill
独立放在 `skills/codex-mesh/`。日常工作继续运行普通 `codex`。

| 入口 | 仓库提供 | 使用者 |
| --- | --- | --- |
| Mesh 服务端 | `codex-mesh hub` | 公网服务器上的集群维护者 |
| 普通 Codex 接入 | `codex-mesh node` 本机桥接、`codex-mesh mcp`、`codex-mesh` Skill | 每台工作机器上的普通 Codex |
| 集群管理工具 | `codex-mesh agents` | 查看自己账户内 Agent 的用户 |

## 1. 部署服务端

编译 `cargo build --release --locked`，将 `target/release/codex-mesh` 放到服务器。
Hub 不需要安装或登录 Codex，不运行推理。它负责每节点认证、显式成员登记、
状态同步、持久收件箱和消息路由。

```sh
codex-mesh hub --bind 127.0.0.1:9010 \
  --database /private/mesh-hub/hub.sqlite \
  --credentials /private/mesh-hub/credentials.json
```

运行前准备私有运行目录及凭据文件。凭据结构如下；`node_id` 是持久节点 UUID，
`token_sha256` 是各自随机 token 的 SHA-256 十六进制摘要，不是 token 本身：

```json
{
  "credentials": [
    {"account_id": "legacy", "name": "my-workstation", "role": "node", "node_id": "<node UUID>", "token_sha256": "<64 hex characters>"},
    {"account_id": "legacy", "name": "my-manager", "role": "client", "token_sha256": "<independent 64 hex characters>", "can_enroll_nodes": true}
  ]
}
```

每台机器分配独立的节点 token，管理工具使用独立的 client token。原始 token
仅保存在相应客户端的私有文件中。`credentials issue` 在 Hub 主机签发私有 token 文件并原子更新授权；
新连接读取更新后的凭据文件，无需重启 Hub。0.6.0 候选版本用 `--account-id UUID` 给其他账户签发凭据；省略只归入兼容的 `legacy/owner`。手工删除授权不会主动断开既有连接；网页“删除节点”操作只撤销当前账户的授权并断开其连接。

“公网服务器”指 Hub 的部署位置。目前验证的远程访问方式包括认证 SSH 隧道和已配置 HTTPS 反向代理；Hub 始终监听 loopback，不能直接以明文方式暴露到公网。客户端有直接 SSH
连接时可使用：

```sh
ssh -N -o ExitOnForwardFailure=yes \
  -L 127.0.0.1:19010:127.0.0.1:9010 your-hub-host
```

0.6.0 候选版本的 `/login` 使用 Pico 官方登录模板。管理员可继续使用现有管理 Token，也可使用账户密码；登录后创建/禁用/启用用户和重置密码。每个账户只能查看自己的节点与 Agent。任何已登录用户都能生成一次性邀请码，受邀人通过 `/register` 创建普通账户；第一个 `owner` 仍由服务器操作者手工初始化。会话仍为 7 天 HttpOnly Cookie。节点按所属关系包含各自 Agent，可展开查看或删除。删除 Agent 需要其 Node 在线，只改变 Mesh 成员状态；删除 Node 会删除该 Node 的服务端授权条目、断开连接并清理 Hub 元数据。原生 Codex 会话与历史始终保留。

跨机器测试部署细节见 [DEPLOYMENT.md](DEPLOYMENT.md)。其中的脚本面向已授权
测试机群；它不等同于任意主机的普通 Codex 安装器。当前域名的公网 TLS 由操作者配置；本次浏览器授权仅在隔离 Hub 上实测。

## 浏览器授权节点接入（0.4.0）

对现有管理凭据显式执行 `credentials allow-node-enrollment --credentials PATH --name web-manager`，无需创建或轮换管理 Token。Hub 使用 `--public-url https://你的域名` 配置确认链接。普通机器首次交互 setup 可输入节点显示名称（默认主机名），随后打印链接和确认码。0.6.0 候选版本中，用户在登录页使用账户密码或兼容管理 Token，再返回激活页核对机器信息、确认码并批准；申请及签发的 Node 凭据绑定当前账户，其他账户不可见。Hub 仅保存客户端生成的节点 Token 哈希；CLI 私下保存独立 Token。全程不登记 Codex 会话。

## 2. 给普通 Codex 安装 MCP 和 Skill

每台机器上的 Node 负责连接自己的 native daemon，并把新消息交给原生输入
队列。MCP 的一次工具调用不会维持一个永久接收循环，因此收到消息自动唤醒
依赖这个后台桥接进程。它不是另一个 Agent，不调度推理，也不改变会话身份。

1. 通过 `codex app-server daemon version` 获取当前机器 owning daemon 的 socket。
2. 配置一个独立的 Node 身份、token 和私有状态目录。下面是完整的最小配置
   结构，所有占位路径/UUID 必须换成本机真实值：

```json
{
  "node_id": "<node UUID matching Hub credential>",
  "node_name": "my-workstation",
  "hub_url": "ws://127.0.0.1:19010",
  "token_file": "/private/mesh-node/node.token",
  "state_dir": "/private/mesh-node/state",
  "codex": "/absolute/path/to/codex",
  "app_server_endpoint": "unix:///absolute/owning-daemon.sock",
  "stock_message_input": true,
  "local_mcp_socket": "/private/mesh-node/mcp.sock",
  "allowed_directories": ["/absolute/project/directory"],
  "auto_wake": true,
  "max_auto_wakes": 20
}
```

3. 创建 mode 0700 的本机运行目录，将原始节点 token 写入 mode 0600 文件，
   运行 Node。可交给机器现有服务管理器维护；不要重启用户 daemon。

```sh
codex-mesh node --config /private/mesh-node/config.json
```

4. Node 在线后，在本仓库执行安装器。它安装可发现的 Skill，并注册本机 MCP：

```sh
python3 scripts/install-stock-skill.py \
  --binary /absolute/path/to/codex-mesh \
  --socket /private/mesh-node/mcp.sock
codex mcp list
```

随后在允许的工作目录运行普通 `codex`：

```text
$codex-mesh 加入 Mesh，列出机器和 Agent。
给 <名字或原生 session_id> 发消息：帮我检查这个问题……
查看 Mesh 收件箱。
退出 Mesh。
```

Skill 解释流程，MCP 实际执行。安装不会自动加入任何会话。原生 Thread ID 是
唯一 Agent 身份；只有明确加入的会话才会被展示。默认请求使用 enqueue，
忙时排队；明确要求立即补充才使用 steer；notify 仅进入收件箱。收到请求可
唤醒原会话，reply/result 默认使用 notify 避免自动回信循环。定时任务不在范围内。

详细行为和限制见 [STOCK_CODEX.md](STOCK_CODEX.md)。

## 3. 查看全网 Agent

管理工具直接读取 Hub 元数据，不启动 Codex、不加入新 Agent，也不读取未登记
会话的历史：

```sh
codex-mesh agents --hub http://127.0.0.1:19010 \
  --token-file /private/mesh-manager/client.token

codex-mesh agents --hub http://127.0.0.1:19010 \
  --token-file /private/mesh-manager/client.token --json
```

默认显示节点、名称、原生 Thread ID、任务状态、连接状态和 native 工作目录。
它遍历 Hub 分页并按原生 ID 去重，覆盖所有已登记成员，包含离线节点的成员。
分页间成员可能发生变化；这是实时视图，不是原子快照。退出和归档会话不会
出现在默认成员列表中。管理列表不会自动替用户读取每个 Agent 的聊天历史。
