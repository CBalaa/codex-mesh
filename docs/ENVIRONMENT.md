# Environment survey

Surveyed on **2026-12-04, 10:56–11:01 UTC** using read-only local commands and
`ssh -o BatchMode=yes -o ConnectTimeout=10 ali|gpuplct`. Values describe the
initial environment, before any Mesh deployment. No Codex credentials or private
session contents were read. No existing service, Codex installation, firewall,
SSH policy, or authentication configuration was changed.

## Hosts

The logical names below are display names supplied by the project objective;
they are not persistent Mesh Node IDs. Runtime hostnames differ.

| Property | ascend (development) | ali (Hub) | gpuplct (remote Agent) |
| --- | --- | --- | --- |
| Runtime hostname | `s306-gpu-p1-102` | `iZ2zeg9p6c0ucucl41ot63Z` | `plct-gpu` |
| User / home | `chh` / `/home/chh` | `chh` / `/home/chh` | `caohanghang` / `/home/caohanghang` |
| OS | Ubuntu 22.04.5 LTS | Ubuntu 24.04.2 LTS | Ubuntu 22.04.3 LTS |
| Kernel | `5.15.0-204-generic` | `6.8.0-63-generic` | `5.15.0-187-generic` |
| Architecture | `x86_64` | `x86_64` | `x86_64` |
| glibc | 2.35 | 2.39 | 2.35 |
| CPU model | Intel Xeon Platinum 8575C | Intel Xeon Platinum (KVM) | Intel Xeon Gold 5218R |
| Logical CPUs | 192 | 2 | 80 |
| RAM / available (MiB) | 257542 / 236733 | 1613 / 1057 | 192011 / 173705 |
| Swap | none | none | none |
| Home disk free | 275 GiB, 90% used | 29 GiB, 24% used | 41 GiB, rounds to 100% used |
| `/tmp` disk free | 765 GiB | 29 GiB | 57 GiB |
| Rust / Cargo | 1.95.0 / 1.95.0 | unavailable in PATH | unavailable in PATH |
| Rust installed targets | `x86_64-unknown-linux-gnu` | not inspected: no rustup | not inspected: no rustup |
| GCC | 11.4.0 | 13.3.0 | unavailable in PATH |
| pkg-config | 0.29.2 | unavailable in PATH | 0.29.2 |
| Python | 3.12.14 | 3.12.3 | 3.10.12 |
| Git | 2.34.1 | 2.43.0 | 2.34.1 |
| Node.js | 24.19.0 | unavailable in PATH | 24.8.0 at user install; default SSH PATH gives 12.22.9 |
| Codex CLI | **0.173.0** | not installed in checked locations; unnecessary for Hub | **0.172.0** at user install |
| User systemd | `running` | `running` | `running` |

`cargo fmt --version` reports `rustfmt 1.9.0-stable`; `cargo clippy --version`
reports `clippy 0.1.95` on ascend. The toolchain is
`1.95-x86_64-unknown-linux-gnu (default)`.

GPU/NPU inventory is **unverified**: `nvidia-smi` exists on gpuplct but reports
that it cannot communicate with the NVIDIA driver. `npu-smi` exists on ascend;
an initial query failed with `dcmi module initialize failed. ret is -8005`, and
the reproducible survey limits accelerator queries to five seconds. These errors
do not prevent remote Codex API execution and do not justify modifying drivers.

## Codex executable paths and transport capabilities

ascend:

```text
/home/chh/SOFTWARES/node-v24.19.0-linux-x64/bin/codex
codex-cli 0.173.0
```

gpuplct:

```sh
export PATH="/home/caohanghang/opt/node-v24.8.0-linux-x64/bin:$PATH"
codex --version
# codex-cli 0.172.0
```

The prepend is important: a noninteractive SSH shell does not find Codex, and
even `bash -lc` does not put this user Node installation in PATH. Discovery
checked only executable paths and standard software installation directories,
without opening Codex authentication or session files.

`codex --help` on both hosts advertises the native `agents` command, `--remote`
(`ws://`, `wss://`, `unix://`), and `--remote-auth-token-env`.
`codex app-server --help` advertises:

- `daemon`, `proxy`, `generate-ts`, `generate-json-schema`.
- `--listen stdio://|unix://|unix://PATH|ws://IP:PORT|off`.
- WebSocket `capability-token` and `signed-bearer-token` authentication.

The local daemon help advertises start/stop/restart/version/bootstrap and remote
control management. **Help output proves command availability, not runtime
protocol compatibility or ownership of any currently running daemon.** No
existing daemon was started, restarted, stopped, or attached during this survey.
Runtime creation/resume/rename/turn/approval tests and protocol schema comparison
must use project-owned test sessions and processes.

## Network observations

- Local SSH to `ali` and `gpuplct` succeeds with existing SSH authentication and
  `BatchMode=yes` (no authentication changes or key copying).
- A real socket connection from **gpuplct to `39.105.114.227:9010`** failed with
  `ConnectionRefusedError(111, 'Connection refused')` after **0.011 seconds** at
  approximately 10:57 UTC, and again after **0.012 seconds** in the 11:00 UTC
  reproducible run.
- `ss -ltnH` on ali showed **no listener on TCP 9010** at the time. Existing
  unrelated listeners were left untouched.
- The immediate refusal establishes a response to this attempted connection. It
  does **not** prove that an authenticated, encrypted Mesh connection can be
  established. Repeat the test after a project-owned TLS listener is installed,
  or use a loopback Hub plus SSH tunnels. Never expose an unauthenticated control
  listener just to make this check pass.
- gpuplct's UTC timestamps were approximately **33 seconds ahead** of the local
  and ali clocks in parallel probes. Bound TTL and clock-skew handling should
  account for this. System clocks were not changed.

## Deployment implications

- Compile small Rust Mesh services on ascend first; ali has little memory and no
  Rust toolchain. Its glibc is newer than ascend's. gpuplct shares ascend's glibc
  2.35 and architecture. These observations make a same-architecture release
  artifact plausible, but deployment must still inspect the actual binary's
  dynamic dependencies and execute a version/smoke check on each target.
- Do not infer support for other architectures from this fleet. Build artifacts
  must be labeled with their target triple.
- Keep heavyweight Codex builds and caches off gpuplct's nearly full home disk.
- No Codex install or login is needed on ali for Hub operations.
- The installed Codex versions differ by one release; choose an explicit upstream
  baseline and validate required RPCs on **both actual binaries** before claiming
  compatibility.

## Reproduce safely

```sh
./scripts/probe-environment.sh
ssh -o BatchMode=yes -o ConnectTimeout=10 ali bash -s < scripts/probe-environment.sh
ssh -o BatchMode=yes -o ConnectTimeout=10 gpuplct bash -s -- 39.105.114.227 9010 < scripts/probe-environment.sh
```

The optional TCP probe returns nonzero if connection establishment fails; the
host inventory itself tolerates missing optional tools. `MESH_PROBE_CODEX_BIN`
can select an explicit Codex executable. The script never starts a daemon, opens
authentication files, lists session histories, or modifies the host.
