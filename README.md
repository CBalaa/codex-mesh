# Codex Mesh

**让分散在不同机器上的原生 Codex 会话互相发现、通信与协作。**

Codex Mesh 不是一种新的 Agent，而是给原本独立的 Codex Agent 加上网络能力：
你继续用普通的 `codex`，只是它现在能看见并调用其他机器上的同伴。

![Codex Mesh 架构总览](docs/assets/architecture.svg)

## 这是什么

| 组件 | 入口 | 作用 |
| --- | --- | --- |
| **Mesh Hub**（服务端） | `codex-mesh hub` | 认证、成员登记、消息路由、持久收件箱。**不做推理、不调度任务** |
| **Mesh Node**（每台机器） | 后台常驻进程 | 连接本机 Codex daemon，向 Hub 发起出站连接 |
| **Mesh MCP + Skill** | `$codex-mesh` | 让普通 `codex` 会话加入集群、发现同伴、收发消息 |
| **集群管理** | `codex-mesh agents` / 网页面板 | 查看全网已登记的 Agent 与状态 |

### 三条设计原则

- **无主（Masterless）**：所有 Agent 地位平等，Hub 只是认证过的基础设施。
- **会话原生（Session-native）**：Codex 原生 Thread ID 就是 Agent 的唯一身份。重命名不改变它，Fork 后的新会话有独立身份。
- **本地优先（Local-first）**：Mesh 是可选能力。Hub 不可用时，本地 Codex 照常工作。

### 边界（重要）

- **只有显式加入的会话才会对外展示。** 安装、setup、doctor、打开网页都不会登记任何会话，也不会读取私有历史。
- **各机器使用自己的 Codex 认证、模型、沙箱与审批策略。** Codex 登录凭据从不上传到 Hub。
- **Hub 强制只监听 loopback。** 公网访问必须经 SSH 隧道或已验证的 HTTPS 反向代理。

### 多用户登录与邀请注册

0.6.0 版本包含多用户隔离和邀请注册：

- 第一个 `owner` 账户由我们手工初始化。管理员可直接创建用户；任何已登录用户也可生成 24 小时有效的一次性邀请码，受邀人通过 `/register` 注册，不是无限制开放注册。
- 每个用户拥有独立 Mesh，Node、Agent、消息、事件和原生路由按账户隔离，管理员也没有跨用户 Mesh 视图。
- 登录页复用 Pico 官方 `v1-sign-in` 模板，本地静态 CSS，无 React、CDN、统计或第三方请求。
- 支持创建、禁用/启用、管理员重置密码和用户自行改密；现有数据与 Token 保留到 `owner` 账户。
- 多用户与邀请功能需要 0.6.0 或更高版本的 Hub；客户端升级遵循下文兼容策略，安装包不会自动重启或升级线上服务。

## 快速开始

> 客户端 `0.7.3` 增加旧 stock Node/MCP 的安全迁移（`setup --migrate-stock`），支持子会话独立加入 Mesh，查询自身状态无需先加入。保留 `0.7.2` 的成员恢复和 `setup --reset-node`；从 `0.7.1` 起，setup 不再手工配置目录，改为从显式加入会话的 cwd 确定访问范围。客户端仍兼容 Hub `0.7.0`；隐藏网页上从未连接的授权占位机器、修复 1970 年时间显示，则需将 Hub 更新到 `0.7.3`。

```sh
# 服务端（详见下文"部署服务端"）
docker compose up -d --build

# 客户端：每台已装 Codex 的机器
npm install -g @balababa/codex-mesh@0.7.3
codex-mesh setup
codex-mesh doctor
codex
```

---

## 客户端：安装与使用

![客户端接入流程](docs/assets/client-onboarding.svg)

### 前提

- Linux x86_64，glibc ≥ 2.35，Node.js ≥ 24.19.0
- 机器已安装 Codex 并正常登录，**Codex daemon 正在运行**；setup/doctor 检查实际所需接口，版本号仅供诊断
- 不需要 Rust、编译器或本仓库源码

### 1. 安装

```sh
npm install -g @balababa/codex-mesh@0.7.3
```

包内含预编译 Rust 二进制、启动器和 Skill。npm 包名是 `@balababa/codex-mesh`，命令是 `codex-mesh`。

> 无关的同名未限定包 `codex-mesh` 不是本项目。从客户端 `0.7.0` 起，Hub 与客户端的**大版本号相同**且 Mesh 协议兼容（当前为 1）即可，包括 `0.x`：例如客户端 `0.7.0` 可以连接 Hub `0.5.1`，无需跟随每次 npm 更新升级 Hub。setup/doctor 检查实际 daemon 接口，不再用 daemon 版本白名单代替能力检测；本机安装包、二进制、Skill 和托管 Node 仍须版本一致。

### 2. 运行 setup，浏览器授权本机

```sh
codex-mesh setup
```

交互式 setup 会依次：

1. 询问 Hub 地址和本机显示名称（默认主机名）
2. 打印一个短时效授权链接和确认码
3. 你在**任意设备**的浏览器打开链接，核对机器信息与确认码，输入管理 Token 并批准
4. 终端自动保存本机独立节点凭据，继续安装后台 Node、MCP 和 Skill

管理 Token **不会**保存到本机，浏览器授权只是签发本机自己的节点凭据。授权链接 10 分钟有效；中断后重跑 setup 可续接。

如果已有节点 Token 被当前 Hub 返回 401，setup 会询问是否重新授权；输入 `y` 或 `yes` 才继续，直接回车会保留旧 Token。显式指定 Token 文件、非交互模式、网络错误和版本不匹配不会触发该提示。

### 3. 自检

```sh
codex-mesh doctor
```

检查版本、凭据、Hub 连通、Codex daemon、Node 服务、MCP 注册与 Skill。**不登记会话、不触发推理。**

### 4. 在普通 codex 里显式加入

在希望共享的项目目录打开普通 `codex`，输入：

```text
$codex-mesh 加入 Mesh
```

只有这一步才会登记当前会话。日常对话仍然是原生 Codex 体验。

### 5. 使用

```text
$codex-mesh 列出在线机器和 Agent。
给 <名字或原生 session_id> 发消息：帮我检查这个问题……
查看 Mesh 收件箱。
退出 Mesh。
```

底层是 8 个 Mesh MCP 工具：

| 工具 | 用途 |
| --- | --- |
| `mesh_join` / `mesh_leave` | 显式加入 / 退出（退出保留原生会话） |
| `mesh_whoami` | 读取本会话的原生身份 |
| `mesh_list_nodes` / `mesh_list_agents` / `mesh_get_status` | 发现机器、同伴与集群状态 |
| `mesh_send_message` | 发消息给同伴 |
| `mesh_get_messages` | 读取本会话的持久收件箱 |

消息投递语义：

- `request` + `enqueue`（默认）：空闲同伴会被唤醒，忙的排队等当前轮次结束
- `request` + `steer`：立即补充到正在进行的轮次（需要接收方已选择加入）
- `notify`：只进收件箱，不唤醒
- 回复用 `reply` / `result` + `notify`，避免自动回信循环

### 脚本化与非交互安装

```sh
codex-mesh setup --non-interactive \
  --hub https://mesh.example.com \
  --node-token-file /private/received/laptop.token \
  --node-name laptop
```

Token 走私有文件，**不要**把 Token 值作为命令行参数。setup 不再询问或校验项目目录。
在原生 Codex 会话中显式加入 Mesh 后，该会话的真实 cwd 成为项目访问范围；
没有已加入会话时不开放远程目录访问。远程新建会话也必须位于已加入的项目范围内。

### 容器或无 systemd 环境

```sh
codex-mesh setup --service process
```

默认使用 systemd user 服务。`--service process` 是显式的脱离进程后端，重启后需要重新 setup。

### 集群管理（不需要 Codex）

只做管理、不跑 Agent 的机器：

```sh
codex-mesh setup --manager --non-interactive \
  --hub https://mesh.example.com --admin-token-file /private/manager.token
codex-mesh agents
codex-mesh agents --json
```

---

## 部署服务端（Hub）

![服务端容器部署](docs/assets/server-docker.svg)

Hub 是**纯基础设施**：不需要安装 Codex、不需要登录模型、不做推理。

### 方式一：Docker Compose（推荐）

Docker 配置随 GitHub 源码 Release 分发，不包含在 npm 运行包内。先获取要部署的 Hub Release 对应的源码标签（以下以 `v0.7.0` 为例），再执行以下命令；它不必与客户端的小版本完全相同。

Hub 强制只监听 loopback。容器方案让 Hub 监听容器内 `127.0.0.1:9010`，由共享网络命名空间的 Caddy 终止 TLS 并对外提供 80/443。**Hub 的 9010 端口不发布到宿主机。**

```sh
cd deploy/docker
cp .env.example .env
# 编辑 .env：填入真实域名和 ACME 邮箱
```

```sh
docker compose up -d --build
docker compose ps
```

首次启动时 entrypoint 会自动签发一个管理凭据（名为 `web-manager`），并开启它的节点接入授权权限。取出这个私有 Token 文件：

```sh
docker compose exec hub cat /var/lib/codex-mesh/manager.token > manager.token
chmod 600 manager.token
```

用它登录 `https://你的域名/` 的网页管理面板，或在浏览器授权新机器时输入。

域名与网络前置条件：

- 域名 A 记录指向本服务器公网 IP
- 云安全组与主机防火墙放行 TCP 80 / 443
- **保持 9010 端口私有**

### 已有宿主机反向代理（多网站服务器）

如果宿主机 Caddy 已经占用 80/443 并托管其他网站，不要停止或替换它。让现有 Mesh 站点继续 `reverse_proxy 127.0.0.1:9010`，然后只容器化 Hub：

```sh
cd deploy/docker
cp .env.example .env
# 在 .env 中设置 MESH_PUBLIC_URL=https://你的域名

docker compose -f docker-compose.host-caddy.yml up -d --build
docker compose -f docker-compose.host-caddy.yml exec hub \
  cat /var/lib/codex-mesh/manager.token > manager.token
chmod 600 manager.token
```

`docker-compose.host-caddy.yml` 不启动容器 Caddy，也不发布任何端口；Hub 通过 `network_mode: host` 与宿主机共享回环地址。它保留非 root 用户、文件系统隔离和数据卷，但网络命名空间隔离弱于默认方案。宿主机反代配置可参考 `deploy/public/Caddyfile.example`，其他站点无需修改或重载。

### 签发更多凭据

```sh
# 管理凭据（网页面板 / 集群管理用）
docker compose exec hub codex-mesh credentials issue \
  --credentials /var/lib/codex-mesh/credentials.json \
  --token-file /var/lib/codex-mesh/another-manager.token \
  --name another-manager --role client

# 节点凭据（脚本化接入用；浏览器授权流程不需要）
docker compose exec hub codex-mesh credentials issue \
  --credentials /var/lib/codex-mesh/credentials.json \
  --token-file /var/lib/codex-mesh/laptop.token \
  --name laptop --role node
```

Hub 每次认证都重新读取凭据文件，**新增授权无需重启**。Token 通过私有通道传到目标机器。

### 升级与备份

```sh
# 使用宿主机反代模式时，以下 docker compose 命令都要加上
# -f docker-compose.host-caddy.yml。
backup="$HOME/.local/share/codex-mesh-backups/$(date +%Y%m%d-%H%M%S)"
install -d -m 700 "$backup"

# SQLite 使用 WAL；停止 Hub 后再复制，不能依赖运行中直接 tar 数据目录。
docker compose stop hub
docker compose cp hub:/var/lib/codex-mesh/. "$backup/"
docker compose up -d --build
```

SQLite 与凭据都在 `hub-state` 卷里，重建镜像不会丢失，**升级不要运行 `down -v`**。重启 Hub 前确认没有进行中的任务；Node 会自动重连，网页内存会话需要重新登录。保留备份和旧镜像以便回滚。

### 方式二：裸机部署

```sh
codex-mesh hub --bind 127.0.0.1:9010 \
  --public-url https://mesh.example.com \
  --database /private/mesh-hub/hub.sqlite \
  --credentials /private/mesh-hub/credentials.json
```

`--public-url` 是浏览器授权链接使用的可信来源，必须是已验证的 HTTPS 源（本地可用 loopback HTTP）。私有目录 0700、凭据文件 0600。

全新 Hub 先签发管理凭据：

```sh
codex-mesh credentials issue --credentials /private/mesh-hub/credentials.json \
  --token-file /private/mesh-hub/manager.token --name web-manager --role client
codex-mesh credentials allow-node-enrollment \
  --credentials /private/mesh-hub/credentials.json --name web-manager
```

### 方式三：SSH 隧道（无公网 TLS 时）

```sh
ssh -N -o ExitOnForwardFailure=yes \
  -L 127.0.0.1:19010:127.0.0.1:9010 your-hub-host
```

客户端 `setup` 时 Hub 地址填 `http://127.0.0.1:19010`。此方式下浏览器授权不可用，需用 `--node-token-file`。

### 验证

```sh
# 应返回 Hub 健康信息
curl --fail --show-error https://mesh.example.com/health
# 应返回 401
curl -s -o /dev/null -w '%{http_code}\n' https://mesh.example.com/v1/node/check
```

不要用 `curl -k` 当作验收。健康检查通过不代表 WebSocket 路由或唤醒机制可用，完整验收见 [PUBLIC_HUB.md](docs/PUBLIC_HUB.md)。

---

## 网页管理面板

Hub 根路径 `/` 内置管理面板：

- 使用**管理凭据**登录（不是节点凭据），成功后设置 7 天 HttpOnly 会话 Cookie
- 节点与 Agent 按所属关系分组，可展开、搜索
- 删除 Agent 只是让它退出 Mesh；删除 Node 会撤销服务端凭据并断开连接
- **两者都不删除原生 Codex 会话与历史**
- 网页不启动推理、不读取私有会话历史

---

## 已验证状态与限制

核心 MVP 已在三台机器上真实运行：ali 部署 Hub，ascend 与 gpuplct 运行 Node。真实 Codex 模型完成过带来源标注的请求与结果交换、带幂等键的远程 Agent 创建、远程原生线程重命名。已有线程在加入后保留原有 ID、历史、权限与工具。

**尚未覆盖**：通用文件传输、原生命令与恢复行为的全部组合。Stock MCP 的 queue/steer 是独立的可选语义，覆盖范围见 [STOCK_CODEX.md](docs/STOCK_CODEX.md)。小型操作者发布产物可通过可选的受限读取器下载，见 [ARTIFACTS.md](docs/ARTIFACTS.md)。

容器部署方案（`deploy/docker/`）已实测：镜像构建、首启自动签发凭据、Hub 仅回环监听、Caddy TLS 反代、未认证请求返回 401、宿主机无法直连 9010、Node 经 TLS 的 WebSocket 握手。**尚未实测**：真实公网域名上的 ACME 证书签发、多日运行、生产流量。

详见 [测试报告](docs/TEST_REPORT.md)、[需求审计](docs/REQUIREMENTS_AUDIT.md)、[进度日志](docs/PROGRESS.md)。

## 从源码构建

```sh
cargo build --locked
cargo test --workspace --locked
cargo run -- --help
```

需要 Rust 1.95 或更新版本。保留的原生 App Server 补丁及其可复现构建见 [upstream analysis](docs/UPSTREAM_ANALYSIS.md)。

`codex-mesh` 是独立可执行文件，**从不替换已安装的 `codex`**。Node 需要本机正常认证的 Codex CLI；Hub 不需要。上游基线见 [UPSTREAM_BASELINE.json](docs/UPSTREAM_BASELINE.json)，Apache-2.0 LICENSE 与 NOTICE 已保留。

## 文档索引

| 文档 | 内容 |
| --- | --- |
| [INSTALL.md](docs/INSTALL.md) | npm 安装完整选项、doctor、升级与排错 |
| [PRODUCTS.md](docs/PRODUCTS.md) | 三个入口的底层命令与配置结构 |
| [PUBLIC_HUB.md](docs/PUBLIC_HUB.md) | 公网域名、Caddy、浏览器授权与验收 |
| [DEPLOYMENT.md](docs/DEPLOYMENT.md) | 已授权的三机测试集群部署脚本 |
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | 系统架构与安全边界 |
| [PROTOCOL.md](docs/PROTOCOL.md) | 网络与消息协议 |
| [SECURITY.md](docs/SECURITY.md) | 安全模型 |
| [STOCK_CODEX.md](docs/STOCK_CODEX.md) | 普通 Codex MCP 接入与投递语义 |
| [TEST_REPORT.md](docs/TEST_REPORT.md) | 真实测试结果与未覆盖范围 |

## 开发安全

使用独立运行目录、白名单测试工作区和每节点独立凭据。Hub 绑定 loopback，经 SSH 隧道或证书验证的 TLS 访问。Codex 登录凭据从不上传。不要为测试开启无限制执行，也不要登记私有线程。

贡献前请阅读 [AGENTS.md](AGENTS.md)。
