#!/usr/bin/env python3
"""Real isolated Node join of a saved, explicitly selected project-owned thread.

Uses a private native Unix App Server plus an ephemeral local Hub and Node; never
touches deployed cluster services/default daemons or reads unrelated histories.
No new model turns are started. Existing saved history must come from an explicit
earlier project-owned native probe. Requires the ignored websockets environment.
"""

import argparse
import asyncio
import datetime
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import stat
import subprocess
import sys
import time
import urllib.error
import urllib.request
import uuid

from websockets.asyncio.client import unix_connect

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("mesh_native_router_probe", ROOT / "scripts/native-router-probe.py")
router = importlib.util.module_from_spec(spec)
spec.loader.exec_module(router)


def private_write(path, content):
    descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(descriptor, "w") as stream:
        stream.write(content)
    Path(path).chmod(0o600)


def private_json(path, value):
    private_write(path, json.dumps(value, indent=2, sort_keys=True) + "\n")


def history_hash(thread):
    data = json.dumps(thread.get("turns", []), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(data.encode()).hexdigest()


async def ready_native(process, path):
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError("owned native server exited before endpoint readiness")
        if path.exists() and stat.S_ISSOCK(path.stat().st_mode):
            return
        await asyncio.sleep(0.1)
    raise TimeoutError("owned native Unix endpoint not ready; process was not treated as terminal")


async def native_client(socket_path, thread_id):
    socket = await unix_connect(str(socket_path), max_size=8 * 1024 * 1024, open_timeout=10)
    client = router.RouterClient(socket, 60, thread_id)
    try:
        await client.call("initialize", {"clientInfo": {"name": "mesh-original-owner-probe", "version": "0.1.0"}, "capabilities": {"experimentalApi": True}})
        await socket.send(json.dumps({"method": "initialized", "params": {}}))
        return client
    except Exception:
        await client.close()
        raise


def owned_hub_port(process):
    """Find only socket inodes held by this just-spawned Linux child.

    Hub binds port zero, avoiding a free-port race and credentials sent to an
    unrelated loopback listener. No other process's files are inspected.
    """
    if process.poll() is not None:
        raise RuntimeError("owned ephemeral Hub exited")
    inodes = set()
    for path in Path(f"/proc/{process.pid}/fd").iterdir():
        try:
            target = os.readlink(path)
        except FileNotFoundError:
            continue
        if target.startswith("socket:["):
            inodes.add(target[8:-1])
    with open(f"/proc/{process.pid}/net/tcp", encoding="ascii") as stream:
        for line in stream:
            fields = line.split()
            if len(fields) > 9 and fields[3] == "0A" and fields[9] in inodes:
                address, port = fields[1].split(":")
                if address != "0100007F":
                    raise RuntimeError("owned Hub has a non-loopback TCP listener")
                return int(port, 16)
    return None


def rpc(port, token, method, params=None):
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}/v1/rpc",
        data=json.dumps({"id": "existing-join-probe", "method": method, "params": params or {}}).encode(),
        headers={"Authorization": "Bearer " + token, "Content-Type": "application/json"},
    )
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(request, timeout=65) as response:
        value = json.load(response)
    if "error" in value:
        raise RuntimeError(str(value["error"].get("message")))
    return value["result"]


def restore_own_workspace(path):
    """Recreate only the known UUID workspace removed by the earlier native test."""
    path = Path(path)
    if not re.fullmatch(r"/tmp/codex-mesh-transport-[0-9a-f-]{36}/workspace", str(path)):
        raise RuntimeError("saved probe cwd is outside this script's exact authorized test pattern")
    for directory in (path.parent, path):
        directory.mkdir(mode=0o700, exist_ok=True)
        metadata = directory.lstat()
        if not stat.S_ISDIR(metadata.st_mode) or metadata.st_uid != os.getuid() or metadata.st_mode & 0o077:
            raise RuntimeError("saved project workspace must be a private directory owned by this user")
    return path


def child_pids(process):
    path = Path(f"/proc/{process.pid}/task/{process.pid}/children")
    return [int(value) for value in path.read_text().split()] if path.exists() else []


async def terminate_owned(process):
    if process is None or process.poll() is not None:
        return
    process.terminate()
    deadline = time.monotonic() + 5
    while process.poll() is None and time.monotonic() < deadline:
        await asyncio.sleep(0.1)
    if process.poll() is None:
        process.kill()
    process.wait(timeout=5)


async def probe(args):
    if args.original_output:
        records = []
        output = Path(args.original_output).read_text()
        if "test result: ok. 1 passed; 0 failed" not in output:
            raise RuntimeError("native test output does not record its required successful real test result")
        for line in output.splitlines():
            if line.startswith("{"):
                record = json.loads(line)
                if record.get("kind") == "genuine native existing shared endpoint":
                    records.append(record)
        if len(records) != 1:
            raise RuntimeError("expected exactly one genuine original native metadata record")
        previous = records[0]
    else:
        previous = json.loads(Path(args.original_evidence).read_text())
    if previous.get("mock") is not False or previous.get("completedOriginalModelTurn") is not True:
        raise RuntimeError("original evidence must identify a genuine completed project-owned native test")
    thread_id = previous["threadId"]
    uuid.UUID(thread_id)
    run_dir = ROOT / ".mesh/existing-join" / uuid.uuid4().hex
    run_dir.mkdir(parents=True, mode=0o700)
    run_dir.chmod(0o700)
    source_binary = Path(args.binary).resolve(strict=True)
    binary = run_dir / "codex-mesh"
    shutil.copyfile(source_binary, binary)
    binary.chmod(0o700)
    native = node = hub = original = None
    logs = []
    evidence = {
        "startedAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "kind": "genuine saved-original restore and Node-level shared endpoint join",
        "mock": False, "threadId": thread_id, "runDirectory": str(run_dir),
        "meshBinarySha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "nativeVersion": subprocess.check_output([args.codex, "--version"], text=True).strip(),
        "modelTurnsStartedByThisProbe": 0, "meshToolsAttached": False,
        "checks": {}, "passed": False,
    }

    def check(name, condition):
        evidence["checks"][name] = bool(condition)
        private_json(Path(args.evidence), evidence)
        if not condition:
            raise AssertionError(name)
        print("PASS " + name, file=sys.stderr, flush=True)

    def start(command, name):
        descriptor = os.open(run_dir / (name + ".log"), os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
        log = os.fdopen(descriptor, "wb")
        logs.append(log)
        return subprocess.Popen([str(arg) for arg in command], stdin=subprocess.DEVNULL, stdout=log, stderr=log)

    try:
        # The private path stays below the Unix socket length limit. Native may
        # use its own UID-verified rendezvous symlink for the physical socket.
        endpoint_dir = Path("/tmp") / ("codex-mesh-join-" + uuid.uuid4().hex)
        endpoint_dir.mkdir(mode=0o700)
        socket_path = endpoint_dir / "native.sock"
        endpoint = "unix://" + str(socket_path)
        native = start([args.codex, "app-server", "--listen", endpoint], "native")
        evidence["nativeRuntimePid"] = native.pid
        await ready_native(native, socket_path)
        original = await native_client(socket_path, thread_id)
        loaded = await original.call("thread/loaded/list", {})
        check("savedOriginalInitiallyUnloaded", thread_id not in loaded["data"])
        saved = (await original.call("thread/read", {"threadId": thread_id, "includeTurns": True}))["thread"]
        original_hash = history_hash(saved)
        evidence["originalHistorySha256"] = original_hash
        check("savedHistoryMatchesEarlierGenuineProbe", original_hash == previous["originalHistorySha256"])
        workspace = restore_own_workspace(saved["cwd"])
        evidence["originalCwd"] = str(workspace)
        node_id = str(uuid.uuid4())
        node_token, client_token = secrets.token_urlsafe(48), secrets.token_urlsafe(48)
        private_json(run_dir / "credentials.json", {"credentials": [
            {"name": "isolated-existing-join", "role": "node", "node_id": node_id, "token_sha256": hashlib.sha256(node_token.encode()).hexdigest()},
            {"name": "isolated-test-operator", "role": "client", "token_sha256": hashlib.sha256(client_token.encode()).hexdigest()},
        ]})
        private_write(run_dir / "node.token", node_token + "\n")
        hub = start([binary, "hub", "--bind", "127.0.0.1:0", "--database", run_dir / "hub.sqlite", "--credentials", run_dir / "credentials.json"], "hub")
        deadline = time.monotonic() + 15
        port = None
        while time.monotonic() < deadline and port is None:
            port = owned_hub_port(hub)
            if port is None:
                await asyncio.sleep(0.1)
        if port is None:
            raise TimeoutError("owned ephemeral Hub has no loopback listening socket")
        evidence["isolatedHubPid"] = hub.pid
        evidence["isolatedHubPort"] = port
        node_state = run_dir / "node-state"
        private_json(run_dir / "node.json", {
            "node_id": node_id, "node_name": "isolated-existing-join",
            "hub_url": f"ws://127.0.0.1:{port}", "token_file": str(run_dir / "node.token"),
            "state_dir": str(node_state), "codex": args.codex,
            "app_server_endpoint": endpoint, "allowed_directories": [str(workspace)],
            "max_agents": 4, "auto_wake": False, "max_auto_wakes": 0,
        })
        node = start([binary, "node", "--config", run_dir / "node.json"], "node")
        evidence["isolatedNodePid"] = node.pid
        evidence["isolatedNodeId"] = node_id
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            if node.poll() is not None:
                raise RuntimeError("isolated external-endpoint Node exited")
            nodes = await asyncio.to_thread(rpc, port, client_token, "mesh.list_nodes")
            if any(item["node_id"] == node_id and item["connection_status"] == "online" for item in nodes):
                break
            await asyncio.sleep(0.2)
        else:
            raise TimeoutError("isolated external-endpoint Node not online")
        before_join = await asyncio.to_thread(rpc, port, client_token, "mesh.list_agents")
        check("existingSessionNotAdvertisedBeforeExplicitJoin", not any(agent["session_id"] == thread_id for agent in before_join["agents"]))
        # Before the original operator restores this saved native ID, Node must
        # refuse to become an implicit second runtime owner. This always runs,
        # including fresh reproductions without another historical test file.
        unloaded_rejected = False
        try:
            await asyncio.to_thread(rpc, port, client_token, "mesh.join_agent", {"node_id": node_id, "session_id": thread_id})
        except RuntimeError as exc:
            unloaded_rejected = "not loaded" in str(exc)
        check("unloadedOwnSavedSessionRejectedBeforeOperatorRestore", unloaded_rejected)
        loaded = await original.call("thread/loaded/list", {})
        check("deniedSavedSessionWasNotImplicitlyResumed", thread_id not in loaded["data"])
        restored = await original.call("thread/resume", {"threadId": thread_id})
        check("originalFrontendRestoresExactSavedIdHistoryNameCwd",
              restored["thread"]["id"] == thread_id and history_hash(restored["thread"]) == original_hash
              and restored["thread"]["name"] == saved["name"] and restored["thread"]["cwd"] == saved["cwd"])
        check("originalSafetyPolicyRestrictive", restored["approvalPolicy"] == "on-request" and restored["sandbox"]["type"] == "readOnly")
        safety = {key: restored.get(key) for key in ("approvalPolicy", "sandbox", "approvalsReviewer")}
        evidence["originalSafetyPolicy"] = safety
        await asyncio.to_thread(rpc, port, client_token, "mesh.join_agent", {"node_id": node_id, "session_id": thread_id})
        after = (await original.call("thread/read", {"threadId": thread_id, "includeTurns": True}))["thread"]
        check("NodeJoinPreservesExactIdNameCwdAndHistory", after["id"] == thread_id and after["name"] == saved["name"] and after["cwd"] == saved["cwd"] and history_hash(after) == original_hash)
        listed = await asyncio.to_thread(rpc, port, client_token, "mesh.list_agents")
        agent = next((item for item in listed["agents"] if item["session_id"] == thread_id), None)
        check("HubDiscoversExactOriginalSessionOnAttachedNode", agent is not None and agent["node_id"] == node_id and agent["name"] == saved["name"] and agent["cwd"] == saved["cwd"])
        check("NodeDidNotSpawnAnotherNativeRuntime", node.poll() is None and not child_pids(node) and native.poll() is None)
        observed_policy = await asyncio.to_thread(rpc, port, client_token, "mesh.native", {"node_id": node_id, "request": {"method": "thread/resume", "params": {"threadId": thread_id}}})
        check("NodeNativeResumePreservesSafetyPolicy", all(observed_policy.get(key) == value for key, value in safety.items()))
        evidence["joinedAgentModelMetadata"] = {key: agent.get(key) for key in ("model", "reasoning_effort")}
        await terminate_owned(node)
        check("StoppingOnlyNodeLeavesOriginalNativeRuntimeAlive", native.poll() is None)
        after_stop = (await original.call("thread/read", {"threadId": thread_id, "includeTurns": True}))["thread"]
        check("OriginalFrontendStillReadsExactHistoryAfterNodeStops", history_hash(after_stop) == original_hash and after_stop["id"] == thread_id)
        evidence["passed"] = all(evidence["checks"].values())
    except Exception as exc:
        evidence["error"] = type(exc).__name__ + ": " + str(exc)
    finally:
        if original is not None:
            await original.close()
        # No new model turns were issued; the only loaded source thread was
        # already verified terminal in the preceding original probe.
        await terminate_owned(node)
        await terminate_owned(hub)
        await terminate_owned(native)
        for stream in logs:
            stream.close()
        evidence["ownedProcessesReaped"] = all(process is None or process.poll() is not None for process in (node, hub, native))
        evidence["finishedAt"] = datetime.datetime.now(datetime.timezone.utc).isoformat()
        private_json(Path(args.evidence), evidence)
    print(json.dumps(evidence, indent=2, sort_keys=True))
    return 0 if evidence["passed"] else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default=str(ROOT / "target/release/codex-mesh"))
    parser.add_argument("--codex", default="codex")
    original = parser.add_mutually_exclusive_group()
    original.add_argument("--original-evidence", default=str(ROOT / ".mesh/external-native-evidence.json"))
    original.add_argument("--original-output", help="captured successful real ignored-test stdout; preserves its exact emitted metadata")
    parser.add_argument("--evidence", default=str(ROOT / ".mesh/existing-join-evidence.json"))
    return asyncio.run(probe(parser.parse_args()))


if __name__ == "__main__":
    sys.exit(main())
