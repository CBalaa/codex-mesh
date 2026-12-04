#!/usr/bin/env python3
"""Install/status/stop only project-owned user services on the authorized test fleet.

All control traffic travels through authenticated SSH; Hub binds loopback only.
Generated Mesh credentials are private runtime state and are never printed.
"""

import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import shlex
import shutil
import subprocess
import sys
import tarfile
import time
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[1]
CLUSTER = ROOT / ".mesh" / "cluster"
MARKER = "# Managed by Codex Mesh project test deployment."
SSH = ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10"]
HUB_UNIT = "codex-mesh-test-hub.service"
NODE_UNIT = "codex-mesh-test-node.service"
ALI_TUNNEL = "codex-mesh-test-tunnel-ali.service"
GPU_TUNNEL = "codex-mesh-test-tunnel-gpuplct.service"


def run(command, *, data=None, capture=True, check=True):
    result = subprocess.run(
        [str(part) for part in command], input=data, text=True,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.PIPE if capture else None,
        check=False,
    )
    if check and result.returncode:
        # Command lines never contain credentials. Do not dump provision input.
        raise RuntimeError(
            f"command failed ({result.returncode}): {shlex.join([str(p) for p in command])}\n"
            + (result.stderr or "").strip()
        )
    return result


def remote(host, command, **kwargs):
    return run(SSH + [host, shlex.join([str(part) for part in command])], **kwargs)


def private_json(path, value):
    private_write(path, json.dumps(value, indent=2, sort_keys=True) + "\n")


def private_write(path, content, mode=0o600):
    path = Path(path)
    path.parent.mkdir(parents=True, mode=0o700, exist_ok=True)
    temporary = path.with_name(path.name + ".new-" + uuid.uuid4().hex)
    descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, mode)
    with os.fdopen(descriptor, "w") as stream:
        stream.write(content)
    os.replace(temporary, path)
    os.chmod(path, mode)


def systemd_argument(value):
    return '"' + str(value).replace("\\", "\\\\").replace('"', '\\"').replace("%", "%%") + '"'


def render(template, values):
    text = (ROOT / "deploy" / template).read_text()
    for name, value in values.items():
        text = text.replace("@" + name + "@", value)
    if re.search(r"@[A-Z_]+@", text):
        raise RuntimeError("unsubstituted systemd unit template")
    return text


REMOTE_INSTALL = r'''
import base64,json,os,pathlib,sys,uuid
p=json.load(sys.stdin)
for unit in p['units']:
    path=pathlib.Path(unit['path'])
    if path.exists() and not path.read_text().startswith(p['marker']):
        raise RuntimeError('refusing to overwrite an unmanaged service unit: '+str(path))
for directory in p['directories']:
    path=pathlib.Path(directory)
    path.mkdir(parents=True,mode=0o700,exist_ok=True)
    path.chmod(0o700)
for entry in p['files']+p['units']:
    path=pathlib.Path(entry['path'])
    path.parent.mkdir(parents=True,mode=0o700,exist_ok=True)
    temporary=path.with_name(path.name+'.new-'+uuid.uuid4().hex)
    descriptor=os.open(temporary,os.O_WRONLY|os.O_CREAT|os.O_EXCL,entry['mode'])
    with os.fdopen(descriptor,'wb') as f:
        f.write(base64.b64decode(entry['content']))
    os.replace(temporary,path)
    path.chmod(entry['mode'])
for filename in p['logs']:
    descriptor=os.open(filename,os.O_WRONLY|os.O_CREAT|os.O_APPEND,0o600)
    os.close(descriptor)
    os.chmod(filename,0o600)
'''


def entry(path, content, mode=0o600):
    return {"path": str(path), "content": base64.b64encode(content.encode()).decode(), "mode": mode}


def host_info(host):
    code = "import json,os,platform; print(json.dumps({'home':os.path.expanduser('~'),'arch':platform.machine(),'path':os.environ.get('PATH','')}))"
    return json.loads(remote(host, ["python3", "-c", code]).stdout)


def credentials():
    CLUSTER.mkdir(parents=True, mode=0o700, exist_ok=True)
    CLUSTER.chmod(0o700)
    identity_file = CLUSTER / "identity.json"
    if identity_file.exists():
        if identity_file.stat().st_mode & 0o077:
            raise RuntimeError("existing identity.json must be private; refusing to expose credentials")
        identity = json.loads(identity_file.read_text())
        for name in ("ascend", "gpuplct"):
            uuid.UUID(identity[name]["node_id"])
            if len(identity[name]["token"]) < 32:
                raise RuntimeError("invalid persisted node token")
        if len(identity["client_token"]) < 32:
            raise RuntimeError("invalid persisted operator token")
    else:
        identity = {
            name: {"node_id": str(uuid.uuid4()), "token": secrets.token_urlsafe(48)}
            for name in ("ascend", "gpuplct")
        }
        identity["client_token"] = secrets.token_urlsafe(48)
        private_json(identity_file, identity)
    private_write(CLUSTER / "client.token", identity["client_token"] + "\n")
    return identity


def install_remote(host, directories, files, units, logs):
    payload = {"marker": MARKER, "directories": [str(p) for p in directories], "files": files, "units": units, "logs": [str(p) for p in logs]}
    remote(host, ["python3", "-c", REMOTE_INSTALL], data=json.dumps(payload))


def install_binary(binary, host, destination):
    temporary = str(destination) + ".new-" + uuid.uuid4().hex
    run(["scp", "-q", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", binary, host + ":" + temporary])
    remote(host, ["chmod", "700", temporary])
    # Rename replaces only this project's artifact; existing process mappings remain intact.
    remote(host, ["mv", "-f", temporary, destination])
    version = remote(host, [destination, "--version"]).stdout.strip()
    dependencies = remote(host, ["ldd", destination], check=False)
    if "not found" in dependencies.stdout + dependencies.stderr:
        raise RuntimeError(f"missing runtime dependency on {host}")
    if dependencies.returncode and "not a dynamic executable" not in dependencies.stdout + dependencies.stderr:
        raise RuntimeError(f"could not inspect binary dependencies on {host}")
    return {"version": version, "dynamicDependencies": dependencies.stdout.strip()}


def control(host, action, *units):
    command = ["systemctl", "--user", action, *units]
    return run(command) if host is None else remote(host, command)


def ensure_port_available(host, port, unit):
    code = (
        "import socket,sys; s=socket.socket(); "
        "s.bind(('127.0.0.1',int(sys.argv[1]))); s.close()"
    )
    if host is None:
        result = run([sys.executable, "-c", code, str(port)], check=False)
        active = run(["systemctl", "--user", "is-active", unit], check=False)
    else:
        result = remote(host, ["python3", "-c", code, str(port)], check=False)
        active = remote(host, ["systemctl", "--user", "is-active", unit], check=False)
    if result.returncode and active.returncode:
        raise RuntimeError(f"loopback TCP {port} is occupied on {host or 'ascend'} by an unmanaged listener")


def verify_loopback_listener(host, port):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        result = run(["ss", "-ltnH"]) if host is None else remote(host, ["ss", "-ltnH"])
        addresses = [
            fields[3]
            for line in result.stdout.splitlines()
            if len(fields := line.split()) >= 4 and fields[3].endswith(":" + str(port))
        ]
        if addresses:
            if any(address not in (f"127.0.0.1:{port}", f"[::1]:{port}") for address in addresses):
                raise RuntimeError(f"TCP {port} on {host or 'ascend'} is not restricted to loopback")
            return addresses
        time.sleep(1)
    raise RuntimeError(f"expected loopback TCP {port} listener missing on {host or 'ascend'}")


def node_unit(binary, config, workspace, log, name, executable_path):
    return render("codex-mesh-test-node.service.in", {
        "BINARY": systemd_argument(binary), "CONFIG": systemd_argument(config),
        "WORKSPACE": str(workspace).replace("%", "%%"), "LOG": str(log), "NODE_NAME": name,
        "PATH_ENV": systemd_argument("PATH=" + executable_path),
    })


def rpc(method, params=None):
    token = (CLUSTER / "client.token").read_text().strip()
    request = urllib.request.Request(
        "http://127.0.0.1:19010/v1/rpc",
        data=json.dumps({"id": "deployment-check", "method": method, "params": params or {}}).encode(),
        headers={"Authorization": "Bearer " + token, "Content-Type": "application/json"},
    )
    # This endpoint is an explicit loopback SSH tunnel. Never send credentials
    # to an ambient HTTP proxy selected from the developer's environment.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(request, timeout=10) as response:
        value = json.load(response)
    if "error" in value:
        raise RuntimeError("Hub rejected deployment RPC: " + str(value["error"].get("message")))
    return value["result"]


def wait_nodes(expected, timeout=60):
    deadline = time.monotonic() + timeout
    last_error = None
    while time.monotonic() < deadline:
        try:
            nodes = rpc("mesh.list_nodes")
            if isinstance(nodes, dict):
                nodes = nodes.get("nodes", [])
            seen = {node["node_id"] for node in nodes if node.get("connection_status") == "online"}
            if expected <= seen:
                return nodes
            last_error = "not all expected nodes are online"
        except (OSError, ValueError, RuntimeError) as error:
            last_error = str(error)
        time.sleep(2)
    raise RuntimeError("cluster readiness deadline expired: " + str(last_error))


def native_package(source, local_parent, remote_parent):
    source = Path(source).resolve(strict=True)
    expected = source / "bin/codex-mesh-native"
    if not expected.is_file() or not (source / "bin/codex-code-mode-host").is_file():
        raise RuntimeError("native package must contain the CLI and its code-mode host helper")
    digest = hashlib.sha256()
    for path in sorted(source.rglob("*")):
        relative = path.relative_to(source)
        if path.is_symlink():
            resolved = path.resolve(strict=True)
            if source not in resolved.parents:
                raise RuntimeError("native package symlink escapes package")
            digest.update(str(relative).encode() + b"\0link\0" + os.readlink(path).encode())
        elif path.is_file():
            digest.update(str(relative).encode() + b"\0file\0")
            with path.open("rb") as stream:
                for block in iter(lambda: stream.read(1024 * 1024), b""):
                    digest.update(block)
    identity = digest.hexdigest()
    local_destination = local_parent / ("native-" + identity)
    if not local_destination.exists():
        temporary = local_destination.with_name(local_destination.name + ".new-" + uuid.uuid4().hex)
        shutil.copytree(source, temporary, symlinks=True)
        temporary.replace(local_destination)
    archive = ROOT / ".mesh/deployment-builds" / ("native-package-" + identity + ".tar.gz")
    if not archive.exists():
        temporary = archive.with_name(archive.name + ".new")
        with tarfile.open(temporary, "w:gz", compresslevel=1) as bundle:
            bundle.add(source, arcname="package", recursive=True)
        temporary.replace(archive)
    remote_archive = remote_parent / ("native-package-" + identity + ".tar.gz")
    remote_destination = remote_parent / ("native-" + identity)
    remote("gpuplct", ["mkdir", "-p", remote_parent])
    exists = remote("gpuplct", ["test", "-x", remote_destination / "bin/codex-mesh-native"], check=False)
    if exists.returncode:
        run(["scp", "-q", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", archive, "gpuplct:" + str(remote_archive)])
        temporary = remote_destination.with_name(remote_destination.name + ".new-" + uuid.uuid4().hex)
        remote("gpuplct", ["mkdir", "-m", "700", temporary])
        remote("gpuplct", ["tar", "--no-same-owner", "--strip-components=1", "-xzf", remote_archive, "-C", temporary])
        remote("gpuplct", ["mv", temporary, remote_destination])
    local_cli = local_destination / "bin/codex-mesh-native"
    remote_cli = remote_destination / "bin/codex-mesh-native"
    remote_check = {"version": remote("gpuplct", [remote_cli, "--version"]).stdout.strip()}
    remote_check["dynamicDependencies"] = remote("gpuplct", ["ldd", remote_cli]).stdout.strip()
    if "not found" in remote_check["dynamicDependencies"]:
        raise RuntimeError("native package has missing target dependencies")
    return str(local_cli), remote_cli, {"package_sha256": identity, "ascend": str(local_cli), "gpuplct": str(remote_cli),
                                     "sha256": hashlib.sha256(expected.read_bytes()).hexdigest(),
                                     "version": run([local_cli, "--version"]).stdout.strip(), "gpuplct_checks": remote_check}


def apply(binary, native_codex=None, native_package_path=None, artifact_exports=False):
    source = Path(binary).resolve(strict=True)
    binary_bytes = source.read_bytes()
    binary_digest = hashlib.sha256(binary_bytes).hexdigest()
    # Pin this deployment to one immutable artifact even if a developer starts
    # another Cargo build while remote copies are in progress.
    staging = ROOT / ".mesh/deployment-builds"
    staging.mkdir(parents=True, mode=0o700, exist_ok=True)
    staging.chmod(0o700)
    binary = staging / ("codex-mesh-" + binary_digest)
    if not binary.exists():
        descriptor = os.open(binary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o700)
        with os.fdopen(descriptor, "wb") as stream:
            stream.write(binary_bytes)
    elif hashlib.sha256(binary.read_bytes()).hexdigest() != binary_digest:
        raise RuntimeError("staged deployment artifact hash mismatch")
    local_version = run([binary, "--version"]).stdout.strip()
    local_arch = os.uname().machine
    ali, gpu = host_info("ali"), host_info("gpuplct")
    for name, info in (("ali", ali), ("gpuplct", gpu)):
        if info["arch"] != local_arch:
            raise RuntimeError(f"{name} architecture differs; supply a matching target build")
    ensure_port_available("ali", 9010, HUB_UNIT)
    ensure_port_available(None, 19010, ALI_TUNNEL)
    # The reverse listener belongs to the local SSH process, so remote service
    # ownership is checked using the corresponding local tunnel unit.
    remote_port = remote("gpuplct", ["python3", "-c", "import socket; s=socket.socket(); s.bind(('127.0.0.1',19010)); s.close()"], check=False)
    if remote_port.returncode and run(["systemctl", "--user", "is-active", GPU_TUNNEL], check=False).returncode:
        raise RuntimeError("gpuplct loopback19010 is already occupied by an unmanaged listener")

    identity = credentials()
    local_home = Path.home()
    local_binary = local_home / ".local/lib/codex-mesh-test/codex-mesh"
    local_units = local_home / ".config/systemd/user"
    local_workspace = ROOT / ".mesh/workspace"
    local_state = CLUSTER / "ascend"
    for directory in (local_binary.parent, local_state, local_workspace):
        directory.mkdir(parents=True, mode=0o700, exist_ok=True)
        directory.chmod(0o700)
    local_units.mkdir(parents=True, exist_ok=True)
    ali_base = Path(ali["home"]) / ".local/share/codex-mesh-test"
    ali_state = ali_base / "hub"
    ali_binary = Path(ali["home"]) / ".local/lib/codex-mesh-test/codex-mesh"
    gpu_base = Path(gpu["home"]) / ".local/share/codex-mesh-test"
    gpu_state = gpu_base / "node"
    gpu_binary = Path(gpu["home"]) / ".local/lib/codex-mesh-test/codex-mesh"
    gpu_workspace = Path(gpu["home"]) / "gitproject/codex-mesh-test/workspace"
    gpu_codex = Path(gpu["home"]) / "opt/node-v24.8.0-linux-x64/bin/codex"
    local_codex = shutil.which("codex")
    if not local_codex:
        raise RuntimeError("native local codex executable not found")
    remote("gpuplct", ["test", "-x", gpu_codex])
    native_metadata = None
    gpu_runtime_path = str(gpu_codex.parent) + ":" + gpu["path"]
    if native_codex:
        # A separately named artifact never replaces either machine's codex install.
        native_source = Path(native_codex).resolve(strict=True)
        native_bytes = native_source.read_bytes()
        native_digest = hashlib.sha256(native_bytes).hexdigest()
        native_staged = staging / ("codex-mesh-native-" + native_digest)
        if not native_staged.exists():
            descriptor = os.open(native_staged, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o700)
            with os.fdopen(descriptor, "wb") as stream:
                stream.write(native_bytes)
        if hashlib.sha256(native_staged.read_bytes()).hexdigest() != native_digest:
            raise RuntimeError("staged native Codex artifact hash mismatch")
        local_native = local_binary.with_name("codex-mesh-native")
        native_temporary = local_native.with_name("codex-mesh-native.new-" + uuid.uuid4().hex)
        shutil.copyfile(native_staged, native_temporary)
        native_temporary.chmod(0o700)
        native_temporary.replace(local_native)
        gpu_native = gpu_binary.with_name("codex-mesh-native")
        # Destination directory is project-owned and may not exist on a first deployment.
        remote("gpuplct", ["mkdir", "-p", gpu_native.parent])
        native_check = install_binary(native_staged, "gpuplct", gpu_native)
        for license_name, source_name in (("LICENSE-CODEX", "LICENSE"), ("NOTICE-CODEX", "NOTICE")):
            shutil.copyfile(ROOT / source_name, local_native.parent / license_name)
            install_remote("gpuplct", [gpu_native.parent],
                           [entry(gpu_native.parent / license_name, (ROOT / source_name).read_text(), 0o644)], [], [])
        local_codex, gpu_codex = str(local_native), gpu_native
        native_metadata = {"sha256": native_digest, "ascend": str(local_native),
                           "gpuplct": str(gpu_native), "gpuplct_checks": native_check,
                           "version": run([local_native, "--version"]).stdout.strip()}
    elif native_package_path:
        local_codex, gpu_codex, native_metadata = native_package(native_package_path, local_binary.parent, gpu_binary.parent)
    hub_credentials = {"credentials": [
        {"name": name, "role": "node", "node_id": identity[name]["node_id"], "token_sha256": hashlib.sha256(identity[name]["token"].encode()).hexdigest()}
        for name in ("ascend", "gpuplct")
    ] + [{"name": "test-operator", "role": "client", "token_sha256": hashlib.sha256(identity["client_token"].encode()).hexdigest()}]}
    local_config = {
        "node_id": identity["ascend"]["node_id"], "node_name": "ascend",
        "hub_url": "ws://127.0.0.1:19010", "token_file": str(CLUSTER / "ascend.token"),
        "state_dir": str(local_state), "codex": local_codex,
        "allowed_directories": [str(local_workspace)], "max_agents": 16,
        "auto_wake": True, "max_auto_wakes": 4,
    }
    gpu_config = {
        "node_id": identity["gpuplct"]["node_id"], "node_name": "gpuplct",
        "hub_url": "ws://127.0.0.1:19010", "token_file": str(gpu_state / "node.token"),
        "state_dir": str(gpu_state), "codex": str(gpu_codex),
        "allowed_directories": [str(gpu_workspace)], "max_agents": 16,
        "auto_wake": True, "max_auto_wakes": 4,
    }
    gpu_directories = [gpu_base, gpu_state, gpu_binary.parent, gpu_workspace]
    if artifact_exports:
        local_exports = local_state / "published-artifacts"
        local_exports.mkdir(mode=0o700, exist_ok=True)
        local_config["artifact_export_dir"] = str(local_exports)
        gpu_exports = gpu_state / "published-artifacts"
        gpu_directories.append(gpu_exports)
        gpu_config["artifact_export_dir"] = str(gpu_exports)
    private_write(CLUSTER / "ascend.token", identity["ascend"]["token"] + "\n")
    private_json(CLUSTER / "ascend.json", local_config)
    hub_unit = render("codex-mesh-test-hub.service.in", {
        "BINARY": systemd_argument(ali_binary), "STATE_DIR": str(ali_state).replace("%", "%%"),
        "DATABASE": systemd_argument(ali_state / "hub.sqlite"),
        "CREDENTIALS": systemd_argument(ali_state / "credentials.json"),
        "LOG": str(ali_state / "service.log"),
    })
    gpu_unit = node_unit(gpu_binary, gpu_state / "config.json", gpu_workspace, gpu_state / "service.log", "gpuplct", gpu_runtime_path)
    install_remote("ali", [ali_base, ali_state, ali_binary.parent],
        [entry(ali_state / "credentials.json", json.dumps(hub_credentials))],
        [entry(Path(ali["home"]) / ".config/systemd/user" / HUB_UNIT, hub_unit, 0o644)],
        [ali_state / "service.log"])
    install_remote("gpuplct", gpu_directories,
        [entry(gpu_state / "config.json", json.dumps(gpu_config)), entry(gpu_state / "node.token", identity["gpuplct"]["token"] + "\n")],
        [entry(Path(gpu["home"]) / ".config/systemd/user" / NODE_UNIT, gpu_unit, 0o644)],
        [gpu_state / "service.log"])
    local_unit_contents = {NODE_UNIT: node_unit(local_binary, CLUSTER / "ascend.json", local_workspace, local_state / "service.log", "ascend", os.environ.get("PATH", "/usr/bin:/bin"))}
    for unit, host, forward in (
        (ALI_TUNNEL, "ali", "-L 127.0.0.1:19010:127.0.0.1:9010"),
        (GPU_TUNNEL, "gpuplct", "-R 127.0.0.1:19010:127.0.0.1:19010"),
    ):
        local_unit_contents[unit] = render("codex-mesh-test-tunnel.service.in", {
            "TUNNEL_NAME": host, "FORWARD": forward, "SSH_HOST": host,
            "LOG": str(CLUSTER / (host + "-tunnel.log")),
        })
    for name, content in local_unit_contents.items():
        path = local_units / name
        if path.exists() and not path.read_text().startswith(MARKER):
            raise RuntimeError("refusing to overwrite unmanaged service unit: " + str(path))
        private_write(path, content, 0o644)
    for log in (local_state / "service.log", CLUSTER / "ali-tunnel.log", CLUSTER / "gpuplct-tunnel.log"):
        descriptor = os.open(log, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
        os.close(descriptor)
        log.chmod(0o600)
    temporary = local_binary.with_name("codex-mesh.new-" + uuid.uuid4().hex)
    shutil.copyfile(binary, temporary)
    temporary.chmod(0o700)
    temporary.replace(local_binary)
    verified = {
        "ali": install_binary(binary, "ali", ali_binary),
        "gpuplct": install_binary(binary, "gpuplct", gpu_binary),
    }
    manifest = {
        "binary_version": local_version, "binary_sha256": binary_digest,
        "architecture": local_arch, "hub_url": "http://127.0.0.1:19010",
        "client_token_file": str(CLUSTER / "client.token"),
        "hub": {"ssh_host": "ali", "bind": "127.0.0.1:9010", "state_dir": str(ali_state), "binary": str(ali_binary), "unit": HUB_UNIT},
        "nodes": {
            "ascend": {"node_id": identity["ascend"]["node_id"], "workspace": str(local_workspace), "config": str(CLUSTER / "ascend.json"), "state_dir": str(local_state), "binary": str(local_binary), "unit": NODE_UNIT},
            "gpuplct": {"node_id": identity["gpuplct"]["node_id"], "workspace": str(gpu_workspace), "config": str(gpu_state / "config.json"), "state_dir": str(gpu_state), "binary": str(gpu_binary), "unit": NODE_UNIT},
        },
        "remote_binary_checks": verified,
        "native_codex": native_metadata,
        "artifact_exports_enabled": artifact_exports,
    }
    private_json(CLUSTER / "manifest.json", manifest)
    for host in ("ali", "gpuplct", None):
        control(host, "daemon-reload")
    control("ali", "enable", HUB_UNIT)
    control("ali", "restart", HUB_UNIT)
    control(None, "enable", ALI_TUNNEL, GPU_TUNNEL, NODE_UNIT)
    control(None, "restart", ALI_TUNNEL, GPU_TUNNEL)
    try:
        manifest["listener_checks"] = {
            "hub": verify_loopback_listener("ali", 9010),
            "ascend_tunnel": verify_loopback_listener(None, 19010),
            "gpuplct_tunnel": verify_loopback_listener("gpuplct", 19010),
        }
    except RuntimeError:
        control(None, "stop", GPU_TUNNEL, ALI_TUNNEL)
        raise
    private_json(CLUSTER / "manifest.json", manifest)
    control(None, "restart", NODE_UNIT)
    control("gpuplct", "enable", NODE_UNIT)
    control("gpuplct", "restart", NODE_UNIT)
    discovered = wait_nodes({identity[name]["node_id"] for name in ("ascend", "gpuplct")})
    private_json(CLUSTER / "node-discovery.json", {"measured_at_unix": int(time.time()), "nodes": discovered})
    print(json.dumps({"manifest": str(CLUSTER / "manifest.json"), "binary_version": local_version, "nodes": discovered}, indent=2))


def stop():
    # Retain histories, identities and databases for safe restart/reconciliation.
    control("gpuplct", "stop", NODE_UNIT)
    control(None, "stop", NODE_UNIT)
    control("ali", "stop", HUB_UNIT)
    control(None, "stop", GPU_TUNNEL, ALI_TUNNEL)
    print("Stopped only Codex Mesh test units; runtime state retained.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--apply", action="store_true", help="install/update and restart only managed test units")
    action.add_argument("--status", action="store_true", help="read real cluster node metadata")
    action.add_argument("--stop", action="store_true", help="stop managed project test units; keep all state")
    parser.add_argument("--binary", default=str(ROOT / "target/release/codex-mesh"))
    native = parser.add_mutually_exclusive_group()
    native.add_argument("--native-codex", help="single native CLI artifact (requires its dependencies already available)")
    native.add_argument("--native-package", help="complete separate native package with helpers/resources for both Nodes")
    parser.add_argument("--enable-test-artifact-exports", action="store_true",
                        help="opt in to empty project-controlled export directories on the test Nodes")
    args = parser.parse_args()
    try:
        if args.apply:
            apply(args.binary, args.native_codex, args.native_package, args.enable_test_artifact_exports)
        elif args.status:
            print(json.dumps(rpc("mesh.list_nodes"), indent=2))
        else:
            stop()
    except (OSError, RuntimeError, ValueError, KeyError) as exc:
        print("Deployment failed: " + str(exc), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
