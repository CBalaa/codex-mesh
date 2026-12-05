# Deploy the authorized three-machine test cluster

For the three product entry points and ordinary Codex installation, start with
[PRODUCTS.md](PRODUCTS.md). This document describes the separate legacy patched
test fleet. Its `--apply` rewrites Hub credentials from its test identity file.
The current additional ascend-stock credential is provisioned separately; do not
run legacy `--apply` to update that mixed installation.

The deployment script installs independent **user** services and a separate
`codex-mesh` binary. It never replaces `codex`, changes system firewall/SSH policy,
requests root, copies Codex credentials, or attaches to an existing Codex daemon.
Only explicitly enrolled test threads are advertised. Existing unrelated services
and sessions are outside the script's scope.

## Prerequisites

- Existing SSH aliases `ali` and `gpuplct` authenticate noninteractively from
  ascend. SSH host key checking stays enabled.
- Python 3.10+, OpenSSH client, `ss`, and a working systemd user manager on each
  host. Rust is required only on the build host.
- Native Codex is installed and normally authenticated on ascend and gpuplct.
  No Codex installation or login is needed on ali.
- The configured native gpuplct executable is
  `/home/caohanghang/opt/node-v24.8.0-linux-x64/bin/codex`. The script prepends its
  Node installation to that service's PATH; ordinary SSH's default PATH misses it.
- The same build can be deployed only when architectures match. The initial
  survey found x86_64 on all three hosts, glibc 2.35 on ascend/gpuplct, and 2.39 on
  ali. Actual target execution and dynamic-library checks are still mandatory and
  performed by the script. Different architectures need separate builds.

## Network route

Hub listens only on `ali:127.0.0.1:9010`. Both Nodes initiate WebSocket connections
to a loopback SSH forwarding endpoint. No App Server or control service listens
on a public interface.

```text
ascend Node -> ascend 127.0.0.1:19010
             -> encrypted SSH -L to ali 127.0.0.1:9010 -> Hub

gpuplct Node -> gpuplct 127.0.0.1:19010
              -> encrypted SSH -R to ascend 127.0.0.1:19010
              -> encrypted SSH -L to ali 127.0.0.1:9010 -> Hub
```

The second tunnel originates on ascend and uses its existing `gpuplct` SSH alias;
gpuplct does not need an `ali` alias, SSH keys copied from ascend, or direct access
to ali. The script verifies actual listener addresses before starting Nodes. A
non-loopback forwarding listener aborts deployment and stops only the project's
tunnel units.

The initial direct gpuplct→`39.105.114.227:9010` test returned connection refused
because no listener existed. This private deployment intentionally does not open
that public port. Direct public connectivity remains a separate, unpassed check;
a future public transport must have verified TLS and independent credentials.

## Build and install

From `/home/chh/gitprojects/codex-mesh`:

```sh
cargo build --release --locked
./scripts/build-native.sh
./scripts/deploy-test-cluster.py --apply --native-package artifacts/native/package
./scripts/deploy-test-cluster.py --status
```

`--apply` installs or updates and restarts **only the managed test services**.
Run it when project-owned test turns may safely be interrupted. Re-running keeps
the same Node IDs, credentials and SQLite databases. Binaries are copied to a new
file and atomically renamed, avoiding writes into an executing binary. The script
executes `--version` and `ldd` on each installed remote artifact, then requires
both expected Nodes to appear online in the real authenticated `mesh.list_nodes`
response before declaring deployment ready.

Use `--binary /absolute/path/to/codex-mesh` to select a different same-architecture
build. Use `--native-package` for the full native runtime, including the matching
code mode helper and resource files. The standalone patched CLI is insufficient
where native code mode is enabled: real model tools depend on the helper. The
packager uses the official version-matched runtime files and records their hashes.
The optional fully source-built helper depends on upstream V8 artifacts; the
release asset fetch was unavailable in this test environment. Without the patched
package, the installed stock CLI can provide native sessions but does not advertise
the correlated peer input capability and cannot automatically wake on peer requests.

No credentials appear in command arguments or standard output. Generated
Mesh tokens travel to their destinations over the existing authenticated SSH
connection; Codex login credentials are never opened or transferred.

## Installed resources

| Host | Resource | Location/name |
| --- | --- | --- |
| ascend | Private deployment state | `<repository>/.mesh/cluster/` |
| ascend | Operator token | `.mesh/cluster/client.token` |
| ascend | Persistent generated identity/credentials | `.mesh/cluster/identity.json` |
| ascend | Nonsecret paths/IDs/build checks | `.mesh/cluster/manifest.json` |
| ascend | Real discovery evidence | `.mesh/cluster/node-discovery.json` |
| ascend | Node config / state | `.mesh/cluster/ascend.json` / `.mesh/cluster/ascend/` |
| ascend | Allowed test workspace | `<repository>/.mesh/workspace` |
| ascend | SSH tunnel services | `codex-mesh-test-tunnel-ali.service`, `codex-mesh-test-tunnel-gpuplct.service` |
| ali | Hub state and credential digests | `~/.local/share/codex-mesh-test/hub/` |
| ali | Hub service | `codex-mesh-test-hub.service` |
| gpuplct | Node config/token/state | `~/.local/share/codex-mesh-test/node/` |
| gpuplct | Allowed test workspace | `~/gitproject/codex-mesh-test/workspace` |
| ascend, gpuplct | Node service | `codex-mesh-test-node.service` |
| all three | Project executable | `~/.local/lib/codex-mesh-test/codex-mesh` |
| all three | Unit files | `~/.config/systemd/user/codex-mesh-test-*.service` |

Runtime directories use mode 0700; token/config/state files and service logs use
0600. Hub receives SHA-256 digests of independent Node/operator tokens, not raw
Node tokens. The private local identity file preserves generated test credentials
for reproducible redeployment. Do not commit or publish any runtime directory.
`--apply` refuses to overwrite unit files without the project's management marker.

Test Node configurations explicitly enable bounded automatic wake for request
messages, with at most four automatic wakes per configured limit and at most 16
enrolled Agents. Allowed working directories are dedicated test workspaces and
are canonicalized by the destination Node. Native Codex's sandbox and approval
handling remain authoritative. These test settings are not a production policy.

## Inspect and stop

```sh
systemctl --user show codex-mesh-test-node.service -p ActiveState -p MainPID
systemctl --user show codex-mesh-test-tunnel-ali.service -p ActiveState -p MainPID
ssh ali systemctl --user show codex-mesh-test-hub.service -p ActiveState -p MainPID
ssh gpuplct systemctl --user show codex-mesh-test-node.service -p ActiveState -p MainPID
./scripts/deploy-test-cluster.py --stop
```

Logs are `service.log` in each component's private runtime directory, plus
`.mesh/cluster/ali-tunnel.log` and `gpuplct-tunnel.log`. Inspect only project logs;
avoid publishing them without checking their contents. `--stop` stops only these
test units and retains data and enabled unit definitions. It interrupts any
project-owned test turns but leaves installed Codex and unrelated sessions alone.
To prevent future login startup, explicitly disable the named test units with
`systemctl --user disable` on their respective hosts. Do not remove the private
identity file while retaining Node databases and expecting the same identity.

User services are enabled for the user manager's `default.target`. Persistence
after all logins end depends on the machine's existing user-manager lifecycle;
the script does not change login/linger policy. Deployment readiness and wider
acceptance results are recorded separately in `TEST_REPORT.md`.

## Initial measured deployment

On 2026-12-04 at approximately **11:37 UTC**, `--apply` completed successfully
using the release binary SHA-256
`c5d8d79b5cf735dd21ae939ed6593e5de215dcbe0ac4982529e0261c8fa31723`.
Both installed remote binaries returned `codex-mesh 0.1.0`, with no missing dynamic
libraries. All five user services were running, and an authenticated direct
loopback `mesh.list_nodes` call returned both Nodes online at connection generation
3 with their actual host/home/CPU/allowed-directory metadata:

- ascend: `1175ab80-886a-45ec-ab8b-b063d5645901`.
- gpuplct: `aac5af9e-ec5a-4ddd-8e68-d4c38c846bba`.

`ss -ltnH` confirmed `127.0.0.1:9010` on ali and `127.0.0.1:19010` on ascend and
gpuplct. No test session had been created by this deployment. The real discovery
response and listener/build checks are retained in ignored
`.mesh/cluster/node-discovery.json` and `manifest.json`.

The initial readiness probe accidentally honored an ambient HTTP proxy and
returned HTTP 502. The helper now bypasses proxies for this explicit loopback
endpoint. The newly generated operator Mesh credential was rotated and its old
Hub digest revoked before the successful acceptance check; Node credentials and
Codex authentication were unaffected. Unit templates were validated with
`systemd-analyze --user verify` on systemd 249 before installation.
