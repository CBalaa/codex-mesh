#!/usr/bin/env python3
"""Real isolated Node join of a saved, explicitly selected project-owned thread.

Uses a private native Unix App Server plus an ephemeral local Hub and Node; never
touches deployed cluster services/default daemons or reads unrelated histories.
No new model turns are started unless --privacy-turn is explicitly selected.
Existing saved history must come from an explicit earlier project-owned native
probe. Requires the ignored websockets environment.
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

from websockets.asyncio.client import connect, unix_connect
from websockets.exceptions import ConnectionClosed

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
    client = OriginalOwnerClient(socket, 120, thread_id)
    try:
        await client.call("initialize", {"clientInfo": {"name": "mesh-original-owner-probe", "version": "0.1.0"}, "capabilities": {"experimentalApi": True}})
        await socket.send(json.dumps({"method": "initialized", "params": {}}))
        return client
    except Exception:
        await client.close()
        raise


class OriginalOwnerClient(router.RouterClient):
    """Original non-Mesh frontend for this script's own native sessions only."""

    def __init__(self, socket, timeout, target):
        self.private_nonce = None
        self.private_tool_calls = []
        self.private_approval_ids = []
        self.private_resolved_ids = []
        super().__init__(socket, timeout, target)

    async def read(self):
        try:
            async for raw in self.socket:
                message = json.loads(raw)
                if "method" not in message:
                    future = self.pending.pop(json.dumps(message.get("id")), None)
                    if future is not None and not future.done():
                        if "error" in message:
                            future.set_exception(RuntimeError(str(message["error"].get("message"))))
                        else:
                            future.set_result(message.get("result"))
                    continue
                method = message["method"]
                params = message.get("params", {})
                thread = params.get("threadId") or params.get("thread", {}).get("id")
                if thread == self.target:
                    self.events[method] += 1
                    if method == "turn/completed":
                        turn = params.get("turn", {})
                        self.completions[turn.get("id")] = turn
                    if method == "serverRequest/resolved":
                        self.private_resolved_ids.append(params.get("requestId"))
                if "id" in message:
                    if thread != self.target:
                        # Every session on this isolated backend belongs to the
                        # test, but approvals still follow the selected owner.
                        self.unhandled_external_requests += 1
                        continue
                    if method == "item/tool/call" and params.get("tool") == "original_host_probe":
                        arguments = params.get("arguments", {})
                        valid = isinstance(arguments, dict) and arguments.get("nonce") == self.private_nonce
                        self.private_tool_calls.append({
                            "threadMatches": thread == self.target,
                            "nonceMatches": valid,
                            "nativeCallIdPresent": bool(params.get("callId")),
                        })
                        response = {"id": message["id"], "result": {"success": valid, "contentItems": [{"type": "inputText", "text": "Original frontend handled nonce " + str(self.private_nonce)}]}}
                    elif method in ("item/commandExecution/requestApproval", "item/fileChange/requestApproval"):
                        self.private_approval_ids.append(message["id"])
                        response = {"id": message["id"], "result": {"decision": "decline"}}
                    elif method == "item/permissions/requestApproval":
                        response = {"id": message["id"], "result": {"permissions": {}, "scope": "turn"}}
                    else:
                        response = {"id": message["id"], "error": {"code": -32601, "message": "original test frontend does not authorize this request"}}
                    await self.socket.send(json.dumps(response))
                self.changed.set()
        except Exception as error:
            for future in self.pending.values():
                if not future.done():
                    future.set_exception(error)
            self.pending.clear()
        finally:
            self.changed.set()


class HubObserver:
    """Collect only this isolated Hub's events in memory; emit counts, no text."""

    def __init__(self, socket):
        self.socket = socket
        self.messages = []
        self.barriers = {}
        self.task = asyncio.create_task(self.read())

    @classmethod
    async def open(cls, port, token):
        socket = await connect(f"ws://127.0.0.1:{port}/v1/client", additional_headers={"Authorization": "Bearer " + token}, proxy=None, open_timeout=10)
        observer = cls(socket)
        await observer.barrier()
        return observer

    async def read(self):
        async for raw in self.socket:
            message = json.loads(raw)
            if "method" not in message and message.get("id") in self.barriers:
                future = self.barriers.pop(message["id"])
                if not future.done():
                    future.set_result(message)
            else:
                self.messages.append(message)

    async def barrier(self):
        request_id = "observer-" + uuid.uuid4().hex
        future = asyncio.get_running_loop().create_future()
        self.barriers[request_id] = future
        await self.socket.send(json.dumps({"id": request_id, "method": "mesh.list_nodes", "params": {}}))
        reply = await asyncio.wait_for(future, 15)
        if "error" in reply:
            raise RuntimeError("isolated Hub event subscriber rejected barrier")

    async def close(self):
        try:
            await self.socket.close()
            await self.task
        except ConnectionClosed:
            # Hub's bounded server task may close TCP without echoing a close
            # frame. This client already requested disconnect; cleanup must
            # continue and reap every separately owned test process.
            pass


async def unjoined_privacy_turn(original, observer, workspace, check, evidence):
    nonce = "MESH_UNJOINED_PRIVATE_" + uuid.uuid4().hex
    started = await original.call("thread/start", {
        "cwd": str(workspace), "sandbox": "read-only", "approvalPolicy": "on-request",
        "approvalsReviewer": "user", "config": {"model_reasoning_effort": "low"},
        "dynamicTools": [{"type": "function", "name": "original_host_probe",
            "description": "A harmless tool provided only by this original frontend, never by Mesh.",
            "inputSchema": {"type": "object", "properties": {"nonce": {"type": "string"}}, "required": ["nonce"], "additionalProperties": False}}],
    })
    private_id = started["thread"]["id"]
    private_name = "Unjoined original frontend " + nonce
    original.target = private_id
    original.private_nonce = nonce
    await original.call("thread/name/set", {"threadId": private_id, "name": private_name})
    prompt = (
        "This is a harmless privacy test for your original native frontend. "
        f"Call original_host_probe exactly once with nonce {nonce!r}. "
        "Then request human approval using exec_command to run `printf mesh-unjoined-approval` "
        "with sandbox_permissions=require_escalated and justification='Unjoined frontend privacy test'. "
        "The original frontend will decline. Do not retry, inspect files, use other tools, create "
        "subagents, or contact Mesh. Finish with the nonce."
    )
    turn_id = await original.turn(prompt)
    evidence["privacyThreadId"] = private_id
    evidence["privacyTurnId"] = turn_id
    completed = await original.completed(turn_id)
    check("privacyOwnUnjoinedGenuineTurnCompleted", completed.get("status") == "completed")
    check("privacyOriginalNonMeshToolHostStillWorks", len(original.private_tool_calls) == 1 and all(call["threadMatches"] and call["nonceMatches"] and call["nativeCallIdPresent"] for call in original.private_tool_calls))
    check("privacyOriginalFrontendReceivedAndDeclinedApproval", len(original.private_approval_ids) == 1 and original.private_approval_ids[0] in original.private_resolved_ids)
    await original.call("thread/name/set", {"threadId": private_id, "name": private_name + " renamed"})
    # Allow actual Node and Hub event forwarding tasks to drain, then prove the
    # subscribed WS is live with an authenticated barrier on that same socket.
    await asyncio.sleep(0.5)
    await observer.barrier()
    leaked = [message for message in observer.messages if private_id in json.dumps(message) or nonce in json.dumps(message)]
    check("privacyUnjoinedIdNameContentHistoryAndApprovalNeverReachHubEvents", len(leaked) == 0)
    evidence["privacyObservedHubEventCount"] = len(observer.messages)
    evidence["privacyPrivateEventLeaks"] = len(leaked)
    evidence["privacyOriginalToolCalls"] = original.private_tool_calls
    evidence["privacyOriginalApprovalCount"] = len(original.private_approval_ids)
    return private_id, nonce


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
    native = node = hub = original = observer = None
    logs = []
    evidence = {
        "startedAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "kind": "genuine saved-original restore and Node-level shared endpoint join",
        "mock": False, "threadId": thread_id, "runDirectory": str(run_dir),
        "meshBinarySha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "nativeVersion": subprocess.check_output([args.codex, "--version"], text=True).strip(),
        "modelTurnsStartedByThisProbe": 0, "privacyTurnRequested": args.privacy_turn,
        "meshToolsAttached": False,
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
        if args.privacy_turn:
            observer = await HubObserver.open(port, client_token)
            evidence["modelTurnsStartedByThisProbe"] = 1
            private_id, private_nonce = await unjoined_privacy_turn(original, observer, workspace, check, evidence)
            agents = await asyncio.to_thread(rpc, port, client_token, "mesh.list_agents")
            check("privacyUnjoinedSessionNeverAdvertised", not any(agent["session_id"] == private_id for agent in agents["agents"]))
            original.target = thread_id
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
        if observer is not None:
            await original.call("thread/name/set", {"threadId": thread_id, "name": saved["name"] + " joined-event-test"})
            deadline = time.monotonic() + 10
            while time.monotonic() < deadline:
                scoped = [message for message in observer.messages if message.get("method") == "mesh.node_event" and (
                    message.get("params", {}).get("event", {}).get("params", {}).get("threadId") == thread_id
                    or message.get("params", {}).get("event", {}).get("params", {}).get("thread", {}).get("id") == thread_id)]
                if scoped:
                    break
                await asyncio.sleep(0.1)
            check("privacyJoinedNativeEventsStillReachHubSubscriber", len(scoped) > 0)
            await original.call("thread/name/set", {"threadId": thread_id, "name": saved["name"]})
            await asyncio.sleep(0.2)
            await observer.barrier()
            private_leaks = [message for message in observer.messages if private_id in json.dumps(message) or private_nonce in json.dumps(message)]
            check("privacyUnjoinedSessionRemainsAbsentAfterJoinedEventDelivery", len(private_leaks) == 0)
            evidence["privacyJoinedNativeEventCount"] = len(scoped)
            evidence["privacyPrivateEventLeaks"] = len(private_leaks)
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
        if original is not None and args.privacy_turn and evidence.get("privacyTurnId"):
            # A timeout never authorizes killing an unobserved model turn. Read
            # this exact own test turn, interrupt only if still active, and wait
            # for native terminal evidence before reaping the owned backend.
            try:
                private = (await original.call("thread/read", {"threadId": evidence["privacyThreadId"], "includeTurns": True}))["thread"]
                turn = next((turn for turn in private.get("turns", []) if turn["id"] == evidence["privacyTurnId"]), None)
                if turn and turn["status"] not in ("completed", "failed", "interrupted"):
                    original.target = evidence["privacyThreadId"]
                    await original.call("turn/interrupt", {"threadId": evidence["privacyThreadId"], "turnId": evidence["privacyTurnId"]})
                    turn = await original.completed(evidence["privacyTurnId"])
                evidence["privacyOwnTurnTerminalBeforeCleanup"] = bool(turn) and turn["status"] in ("completed", "failed", "interrupted")
            except Exception as cleanup_error:
                evidence["privacyCleanupError"] = str(cleanup_error)
                evidence["privacyOwnTurnTerminalBeforeCleanup"] = False
                evidence["passed"] = False
        for label, client in (("observer", observer), ("original", original)):
            if client is not None:
                try:
                    await client.close()
                except Exception as cleanup_error:
                    evidence.setdefault("clientCleanupErrors", []).append({"client": label, "error": str(cleanup_error)})
                    evidence["passed"] = False
        # All owned turns are terminal; original saved history is retained in
        # native storage and only isolated test process handles are reaped.
        for label, process in (("Node", node), ("Hub", hub), ("native", native)):
            try:
                await terminate_owned(process)
            except Exception as cleanup_error:
                evidence.setdefault("processCleanupErrors", []).append({"process": label, "error": str(cleanup_error)})
                evidence["passed"] = False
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
    parser.add_argument("--privacy-turn", action="store_true", help="run one genuine own unjoined tool/approval turn and prove no Hub event leak")
    return asyncio.run(probe(parser.parse_args()))


if __name__ == "__main__":
    sys.exit(main())
