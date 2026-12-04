#!/usr/bin/env bash
# Read-only host inventory. Does not inspect Codex authentication or session data.
set -u

if [[ $# -gt 0 && $# -ne 2 ]]; then
  printf 'Usage: %s [TCP_HOST TCP_PORT]\n' "$0" >&2
  exit 2
fi

printf 'Timestamp: %s\n' "$(date -u +%FT%TZ)"
printf 'Hostname: %s\n' "$(hostname)"
printf 'User: %s\n' "$(id -un)"
printf 'Home: %s\n' "$HOME"
uname -srmo
if [[ -r /etc/os-release ]]; then
  sed -n '/^PRETTY_NAME=/p' /etc/os-release
fi
getconf GNU_LIBC_VERSION 2>/dev/null || true
getconf _NPROCESSORS_ONLN 2>/dev/null || true
if command -v lscpu >/dev/null 2>&1; then
  lscpu | sed -n '/^Model name:/p; /^Architecture:/p'
fi
free -m 2>/dev/null || true
df -h "$HOME" /tmp

# Noninteractive SSH often omits the user's Node installation from PATH.
codex_path=${MESH_PROBE_CODEX_BIN:-}
if [[ -z "$codex_path" ]]; then
  codex_path=$(command -v codex || true)
fi
if [[ -z "$codex_path" ]]; then
  for candidate in \
    "$HOME"/.local/bin/codex \
    "$HOME"/opt/node-*/bin/codex \
    "$HOME"/SOFTWARES/node-*/bin/codex; do
    if [[ -x "$candidate" ]]; then
      codex_path=$candidate
      break
    fi
  done
fi
if [[ -n "$codex_path" ]]; then
  PATH="$(dirname "$codex_path"):$PATH"
  export PATH
fi

for tool in rustc cargo rustup node npm python3 git gcc pkg-config systemctl openssl curl; do
  if tool_path=$(command -v "$tool"); then
    printf '%s: %s\n' "$tool" "$tool_path"
  else
    printf '%s: unavailable in PATH\n' "$tool"
  fi
done
for tool in rustc cargo node python3 git gcc pkg-config; do
  if command -v "$tool" >/dev/null 2>&1; then
    "$tool" --version 2>/dev/null | head -n 1
  fi
done
if command -v rustup >/dev/null 2>&1; then
  rustup show active-toolchain
  rustup target list --installed
fi
if [[ -n "$codex_path" ]]; then
  printf 'Codex executable: %s\n' "$codex_path"
  "$codex_path" --version
  "$codex_path" app-server --help
else
  printf 'Codex: unavailable in PATH and known user install locations\n'
fi
if command -v systemctl >/dev/null 2>&1; then
  printf 'User systemd state: '
  systemctl --user is-system-running 2>/dev/null || true
fi
if command -v timeout >/dev/null 2>&1; then
  if command -v nvidia-smi >/dev/null 2>&1; then
    timeout 5 nvidia-smi --query-gpu=name,memory.total --format=csv,noheader || true
  fi
  if command -v npu-smi >/dev/null 2>&1; then
    timeout 5 npu-smi info -l || true
  fi
fi

if [[ $# -eq 2 ]]; then
  python3 - "$1" "$2" <<'PY'
import socket
import sys
import time

host, port = sys.argv[1], int(sys.argv[2])
start = time.monotonic()
try:
    with socket.create_connection((host, port), timeout=5):
        print(f"TCP {host}:{port}: connected in {time.monotonic() - start:.3f}s")
except OSError as exc:
    print(f"TCP {host}:{port}: {exc!r} after {time.monotonic() - start:.3f}s")
    sys.exit(1)
PY
fi
