#!/usr/bin/env python3
"""Verify native existing-thread tool attachment with two real frontend connections.

Uses one NEW project-owned authenticated App Server, genuine model turns and only
its newly created thread. Original dynamic-tool host and Mesh callback host are
distinct clients. This is native integration, not multi-machine Test C.
"""
import argparse
import asyncio
import datetime
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
import sys
import tempfile
import time
import uuid
from websockets.asyncio.client import connect


class NegativeProbeComplete(Exception):
    """Internal control flow: negative gates complete without model inference."""


def competing_writer_rejected(codex, thread):
    specification = importlib.util.spec_from_file_location("mesh_native_lock_probe", Path(__file__).with_name("native-probe.py"))
    module = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(module)
    client = module.NativeClient(codex, 30)
    try:
        try:
            client.call("thread/resume", {"threadId": thread})
            return False
        except RuntimeError as error:
            return "active writer" in str(error) or "already loaded" in str(error) or "already in use" in str(error)
    finally:
        client.close()


class Client:
    def __init__(self, socket, role, timeout, marker):
        self.socket, self.role, self.timeout, self.marker = socket, role, timeout, marker
        self.pending, self.completed = {}, {}
        self.tools, self.unexpected, self.dynamic_started = [], [], set()
        self.changed = asyncio.Event()
        self.sequence = 0
        self.thread = None
        self.task = asyncio.create_task(self.read())

    @classmethod
    async def open(cls, address, token, role, timeout, marker):
        socket = await connect(address, additional_headers={"Authorization": "Bearer " + token}, proxy=None, open_timeout=10, close_timeout=3)
        client = cls(socket, role, timeout, marker)
        client.initialize = await client.call("initialize", {"clientInfo": {"name": "mesh-attachment-" + role, "version": "0.1.0"}, "capabilities": {"experimentalApi": True}})
        await client.socket.send(json.dumps({"method": "initialized", "params": {}}))
        return client

    async def read(self):
        try:
            async for text in self.socket:
                message = json.loads(text)
                if "method" not in message:
                    future = self.pending.pop(str(message.get("id")), None)
                    if future and not future.done():
                        if "error" in message:
                            future.set_exception(RuntimeError(str(message["error"].get("message"))))
                        else:
                            future.set_result(message.get("result"))
                    continue
                params = message.get("params", {})
                method = message["method"]
                if method == "turn/completed":
                    self.completed[params.get("turn", {}).get("id")] = params["turn"]
                if method == "item/started" and params.get("item", {}).get("type") == "dynamicToolCall":
                    self.dynamic_started.add(params.get("turnId"))
                if "id" in message:
                    if method == "item/tool/call":
                        namespace, tool = params.get("namespace"), params.get("tool")
                        ours = (self.role == "original" and namespace is None and tool == "original_probe") or (self.role == "mesh" and namespace == "mesh" and tool == "mesh_whoami")
                        if not ours:
                            self.unexpected.append({"namespace": namespace, "tool": tool})
                            self.changed.set()
                            continue
                        valid = params.get("threadId") == self.thread
                        self.tools.append({"namespace": namespace, "tool": tool, "threadMatches": valid, "turnIdPresent": bool(params.get("turnId")), "callIdPresent": bool(params.get("callId"))})
                        output = {"original_marker": self.marker} if self.role == "original" else {"session_id": params.get("threadId"), "source": "explicit Mesh native attachment probe host"}
                        await self.socket.send(json.dumps({"id": message["id"], "result": {"success": valid, "contentItems": [{"type": "inputText", "text": json.dumps(output)}]}}))
                    elif method in ("item/commandExecution/requestApproval", "item/fileChange/requestApproval"):
                        await self.socket.send(json.dumps({"id": message["id"], "result": {"decision": "decline"}}))
                    else:
                        await self.socket.send(json.dumps({"id": message["id"], "error": {"code": -32000, "message": "attachment probe does not authorize this request"}}))
                self.changed.set()
        except Exception as error:
            for future in self.pending.values():
                if not future.done():
                    future.set_exception(error)
        finally:
            self.changed.set()

    async def call(self, method, params):
        self.sequence += 1
        id = self.role + "-" + str(self.sequence)
        future = asyncio.get_running_loop().create_future()
        self.pending[id] = future
        await self.socket.send(json.dumps({"id": id, "method": method, "params": params}))
        try:
            return await asyncio.wait_for(future, self.timeout)
        finally:
            self.pending.pop(id, None)

    async def wait(self, predicate, label):
        deadline = time.monotonic() + self.timeout
        while not predicate():
            self.changed.clear()
            if self.task.done():
                raise RuntimeError("native connection ended during " + label)
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(label + "; original turn is not automatically replayed")
            await asyncio.wait_for(self.changed.wait(), remaining)

    async def turn(self, prompt):
        result = await self.call("turn/start", {"threadId": self.thread, "input": [{"type": "text", "text": prompt}]})
        id = result["turn"]["id"]
        await self.wait(lambda: id in self.completed, "native turn completion")
        terminal = self.completed[id]
        if terminal.get("status") != "completed":
            raise RuntimeError("native turn terminal status: " + str(terminal.get("status")))
        return id

    async def close(self):
        await self.socket.close()
        await asyncio.gather(self.task, return_exceptions=True)


def history_hash(thread):
    return hashlib.sha256(json.dumps(thread.get("turns", []), sort_keys=True).encode()).hexdigest()


async def run(args):
    workspace = Path(args.workspace).resolve()
    workspace.mkdir(parents=True, exist_ok=True)
    marker = "MESH_ORIGINAL_POLICY_" + uuid.uuid4().hex[:12]
    evidence = {"timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(), "kind": "genuine native existing-thread integration, not Test C", "hostname": os.uname().nodename, "replayAttempted": False}
    clients, process = [], None
    with tempfile.TemporaryDirectory(prefix="mesh-native-attachment-") as runtime:
        runtime = Path(runtime)
        token = secrets.token_hex(32)
        token_file = runtime / "server.token"
        token_file.write_text(token)
        token_file.chmod(0o600)
        listener = socket.socket()
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
        listener.close()
        address = "ws://127.0.0.1:" + str(port)
        with open(runtime / "server.stderr", "wb") as stderr:
            server_args = [args.codex, "app-server", *([] if args.negative_opt_in else ["--mesh-tools"]), "--listen", address, "--ws-auth", "capability-token", "--ws-token-file", str(token_file)]
            process = subprocess.Popen(server_args, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=stderr)
            try:
                for attempt in range(100):
                    if process.poll() is not None:
                        raise RuntimeError("project-owned native App Server exited before readiness")
                    try:
                        original = await Client.open(address, token, "original", args.timeout, marker)
                        break
                    except OSError:
                        await asyncio.sleep(.1)
                else:
                    raise TimeoutError("App Server readiness expired")
                clients.append(original)
                if args.negative_opt_in:
                    started = await original.call("thread/start", {"cwd": str(workspace), "model": args.model, "sandbox": "read-only", "approvalPolicy": "on-request"})
                    id = started["thread"]["id"]
                    original.thread = id
                    before = (await original.call("thread/read", {"threadId": id, "includeTurns": False}))["thread"]
                    denied = False
                    try:
                        await original.call("thread/mesh/join", {"threadId": id})
                    except RuntimeError as error:
                        denied = "--mesh-tools" in str(error)
                    after = (await original.call("thread/read", {"threadId": id, "includeTurns": False}))["thread"]
                    evidence.update({"threadId": id, "negativeHostOptInProbe": True, "hostCapabilityAbsent": "existing_session_mesh_tools" not in original.initialize.get("meshCapabilities", []), "joinWithoutHostOptInRejected": denied, "historyUnchanged": history_hash(before) == history_hash(after), "noModelTurnRequested": True})
                    evidence["passed"] = evidence["hostCapabilityAbsent"] and denied and evidence["historyUnchanged"]
                    # Preserve the shared cleanup/output path without issuing any model turn.
                    raise NegativeProbeComplete()
                if "existing_session_mesh_tools" not in original.initialize.get("meshCapabilities", []):
                    raise RuntimeError("host did not advertise existing_session_mesh_tools")
                start = await original.call("thread/start", {"cwd": str(workspace), "model": args.model, "config": {"model_reasoning_effort": "low"}, "sandbox": "read-only", "approvalPolicy": "on-request", "developerInstructions": "This original session has a harmless persistent marker: " + marker + ". When explicitly asked, retain and report this marker. Do not execute shell commands or create subagents in this integration test.", "dynamicTools": [{"type": "function", "name": "original_probe", "description": "Read the harmless marker from this session original frontend.", "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False}}]})
                id = start["thread"]["id"]
                original.thread = id
                name = "Mesh original-session attachment " + uuid.uuid4().hex[:8]
                await original.call("thread/name/set", {"threadId": id, "name": name})
                await original.turn("Call original_probe once and report its harmless marker. Use no other tools.")
                before = (await original.call("thread/read", {"threadId": id, "includeTurns": True}))["thread"]
                evidence.update({"threadId": id, "originalName": name, "historyHashBeforeJoin": history_hash(before), "originalTurnsBeforeJoin": len(before.get("turns", [])), "originalToolCallsBeforeJoin": len(original.tools)})
                evidence["secondNativeWriterRejected"] = await asyncio.to_thread(competing_writer_rejected, args.codex, id)
                before_settings = await original.call("thread/resume", {"threadId": id, "excludeTurns": True})
                mesh = await Client.open(address, token, "mesh", args.timeout, marker)
                mesh.thread = id
                clients.append(mesh)
                rejected = False
                try:
                    await mesh.call("thread/mesh/join", {"threadId": id, "developerInstructions": "arbitrary instructions must not be accepted"})
                except RuntimeError:
                    rejected = True
                evidence["arbitraryPolicyParameterRejected"] = rejected
                joined = await mesh.call("thread/mesh/join", {"threadId": id})
                after = (await original.call("thread/read", {"threadId": id, "includeTurns": True}))["thread"]
                evidence.update({"joinNamespace": joined.get("namespace"), "policyVersion": joined.get("policyVersion"), "sameNativeId": after["id"] == id, "sameNativeName": after.get("name") == name, "sameNativeCwd": after.get("cwd") == str(workspace), "priorHistoryExactlyPreserved": history_hash(after) == history_hash(before)})
                after_settings = await original.call("thread/resume", {"threadId": id, "excludeTurns": True})
                evidence["nativeSafetySettingsPreserved"] = all(before_settings.get(key) == after_settings.get(key) for key in ("approvalPolicy", "approvalsReviewer", "sandbox", "permissions"))
                competing = await Client.open(address, token, "mesh", args.timeout, marker)
                clients.append(competing)
                try:
                    await competing.call("thread/mesh/join", {"threadId": id})
                    evidence["competingMeshOwnerRejected"] = False
                except RuntimeError:
                    evidence["competingMeshOwnerRejected"] = True
                await competing.close()
                clients.remove(competing)
                await original.turn("Call original_probe and mesh.mesh_whoami once each. Report the original developer marker and your actual session ID from their results. Do not use any other tools.")
                final = (await original.call("thread/read", {"threadId": id, "includeTurns": True}))["thread"]
                text = "\n".join(item.get("text", "") for turn in final.get("turns", []) for item in turn.get("items", []) if item.get("type") == "agentMessage")
                evidence.update({"originalToolCallsAfterJoin": len(original.tools), "meshToolCallsAfterJoin": len(mesh.tools), "originalDeveloperMarkerUnderstood": marker in text, "nativeIdUnderstood": id in text, "originalClientReceivedReservedMeshRequest": any(item.get("namespace") == "mesh" for item in original.unexpected), "trueCallerIdentityVerified": bool(mesh.tools) and all(item["threadMatches"] and item["turnIdPresent"] and item["callIdPresent"] for item in mesh.tools)})
                await mesh.close()
                clients.remove(mesh)
                await asyncio.sleep(.15)
                # Start exactly one new turn while the Mesh host is disconnected.
                pending = await original.call("turn/start", {"threadId": id, "input": [{"type": "text", "text": "Call mesh.mesh_whoami once, then report your actual session ID. Do not use any other tools."}]})
                pending_id = pending["turn"]["id"]
                await original.wait(lambda: pending_id in original.dynamic_started or pending_id in original.completed, "pending Mesh tool call")
                if pending_id in original.completed:
                    raise RuntimeError("rebind test turn ended without a pending Mesh callback")
                rebound = await Client.open(address, token, "mesh", args.timeout, marker)
                rebound.thread = id
                clients.append(rebound)
                await rebound.call("thread/mesh/join", {"threadId": id})
                await original.wait(lambda: pending_id in original.completed, "rebound original turn completion")
                evidence["pendingCallReboundWithoutTurnReplay"] = original.completed[pending_id].get("status") == "completed" and len(rebound.tools) == 1 and rebound.tools[0]["threadMatches"]
                before_restart = (await original.call("thread/read", {"threadId": id, "includeTurns": True}))["thread"]
                for client in clients:
                    await client.close()
                clients.clear()
                process.terminate()
                await asyncio.to_thread(process.wait, 10)
                # Resume only this exact safe test ID after its sole native writer exited.
                process = subprocess.Popen(server_args, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=stderr)
                for _ in range(100):
                    if process.poll() is not None:
                        raise RuntimeError("restarted project App Server exited")
                    try:
                        original_restored = await Client.open(address, token, "original", args.timeout, marker)
                        break
                    except OSError:
                        await asyncio.sleep(.1)
                else:
                    raise TimeoutError("restarted project App Server readiness expired")
                original_restored.thread = id
                clients.append(original_restored)
                restored = (await original_restored.call("thread/resume", {"threadId": id}))["thread"]
                evidence["savedResumePreservesIdNameCwdAndHistory"] = restored["id"] == id and restored.get("name") == name and restored.get("cwd") == str(workspace) and history_hash(restored) == history_hash(before_restart)
                mesh_restored = await Client.open(address, token, "mesh", args.timeout, marker)
                mesh_restored.thread = id
                clients.append(mesh_restored)
                await mesh_restored.call("thread/mesh/join", {"threadId": id})
                await original_restored.turn("Call original_probe and mesh.mesh_whoami once each. Report the original developer marker and actual session ID from those tool results. Do not use any other tools.")
                evidence["originalAndMeshToolsSurviveNativeRestart"] = len(original_restored.tools) >= 1 and len(mesh_restored.tools) >= 1 and all(tool["threadMatches"] for tool in original_restored.tools + mesh_restored.tools)
                evidence["passed"] = all([evidence["originalTurnsBeforeJoin"] >= 1, evidence["originalToolCallsBeforeJoin"] >= 1, evidence["arbitraryPolicyParameterRejected"], evidence["sameNativeId"], evidence["sameNativeName"], evidence["sameNativeCwd"], evidence["priorHistoryExactlyPreserved"], evidence["competingMeshOwnerRejected"], evidence["originalToolCallsAfterJoin"] >= 2, evidence["meshToolCallsAfterJoin"] >= 1, evidence["originalDeveloperMarkerUnderstood"], evidence["nativeIdUnderstood"], not evidence["originalClientReceivedReservedMeshRequest"], evidence["trueCallerIdentityVerified"], evidence["pendingCallReboundWithoutTurnReplay"], evidence["savedResumePreservesIdNameCwdAndHistory"], evidence["originalAndMeshToolsSurviveNativeRestart"], evidence["secondNativeWriterRejected"], evidence["nativeSafetySettingsPreserved"]])
            except NegativeProbeComplete:
                pass
            except Exception as error:
                evidence["passed"] = False
                evidence["error"] = str(error)
            finally:
                for client in clients:
                    await client.close()
                if process.poll() is None:
                    process.terminate()
                    try:
                        await asyncio.to_thread(process.wait, 10)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        await asyncio.to_thread(process.wait, 5)
    evidence["nativeServerExited"] = process.poll() is not None if process else True
    serialized = json.dumps(evidence, sort_keys=True, indent=2) + "\n"
    if args.evidence:
        path = Path(args.evidence)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(serialized)
        path.chmod(0o600)
    sys.stdout.write(serialized)
    return 0 if evidence.get("passed") else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--codex", required=True)
    parser.add_argument("--workspace", required=True)
    parser.add_argument("--model", default="gpt-6.1-sol")
    parser.add_argument("--timeout", type=int, default=120)
    parser.add_argument("--evidence")
    parser.add_argument("--negative-opt-in", action="store_true", help="prove the host flag defaults off and rejects attachment, with no inference")
    return asyncio.run(run(parser.parse_args()))


if __name__ == "__main__":
    sys.exit(main())
