#!/usr/bin/env python3
"""Real native WebSocket routing probe; creates only an explicitly requested test.

Requires websockets==15.0.1 in the ignored project virtual environment. All Mesh
HTTP/WebSocket connections bypass ambient proxies. Evidence contains metadata and
history hashes, never credentials, full conversation text, or private sessions.
"""

import argparse
import asyncio
import collections
import datetime
import hashlib
import json
import os
from pathlib import Path
import sys
import time
import urllib.parse
import urllib.request
import uuid

from websockets.asyncio.client import connect
from websockets.exceptions import InvalidStatus

ROOT = Path(__file__).resolve().parents[1]


def operator_rpc(manifest, token, method, params):
    request = urllib.request.Request(
        manifest["hub_url"].rstrip("/") + "/v1/rpc",
        data=json.dumps({"id": "router-operator", "method": method, "params": params}).encode(),
        headers={"Authorization": "Bearer " + token, "Content-Type": "application/json"},
    )
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(request, timeout=65) as response:
        reply = json.load(response)
    if "error" in reply:
        raise RuntimeError("operator RPC rejected: " + str(reply["error"].get("message")))
    return reply["result"]


def websocket_url(manifest, node_name, global_view=True):
    base = urllib.parse.urlsplit(manifest["hub_url"])
    scheme = {"http": "ws", "https": "wss"}[base.scheme]
    query = urllib.parse.urlencode(
        {"node_id": manifest["nodes"][node_name]["node_id"], "global": str(global_view).lower()}
    )
    return urllib.parse.urlunsplit((scheme, base.netloc, "/v1/app", query, ""))


class RouterClient:
    def __init__(self, socket, timeout, target):
        self.socket = socket
        self.timeout = timeout
        self.target = target
        self.next_id = 100
        self.pending = {}
        self.events = collections.Counter()
        self.commands = []
        self.completions = {}
        self.command_started = {}
        self.changed = asyncio.Event()
        self.approvals = []
        self.approval_acks = set()
        self.resolved_approval_ids = set()
        self.unhandled_external_requests = 0
        self.responses = []
        self.task = asyncio.create_task(self.read())

    @classmethod
    async def open(cls, url, token, timeout, target):
        socket = await connect(
            url, additional_headers={"Authorization": "Bearer " + token}, proxy=None,
            open_timeout=10, close_timeout=5, max_size=512 * 1024,
        )
        client = cls(socket, timeout, target)
        try:
            initialized = await client.call(
                "initialize",
                {"clientInfo": {"name": "codex-mesh-router-probe", "version": "0.1.0"},
                 "capabilities": {"experimentalApi": True}},
            )
            client.platform = initialized.get("platformFamily")
            await client.socket.send(json.dumps({"method": "initialized", "params": {}}))
            return client
        except Exception:
            await client.close()
            raise

    async def read(self):
        try:
            async for raw in self.socket:
                message = json.loads(raw)
                if "method" not in message:
                    key = json.dumps(message.get("id"))
                    future = self.pending.pop(key, None)
                    if future and not future.done():
                        self.responses.append(type(message.get("id")).__name__)
                        if "error" in message:
                            future.set_exception(RuntimeError(str(message["error"].get("message"))))
                        else:
                            future.set_result(message.get("result"))
                    elif any(message.get("id") == approval["id"] for approval in self.approvals):
                        if "error" not in message:
                            self.approval_acks.add(message.get("id"))
                    continue
                method = message["method"]
                params = message.get("params", {})
                thread = params.get("threadId")
                if thread is None and isinstance(params.get("thread"), dict):
                    thread = params["thread"].get("id")
                if thread == self.target:
                    self.events[method] += 1
                    if method == "serverRequest/resolved":
                        self.resolved_approval_ids.add(params.get("requestId"))
                    if method == "turn/completed":
                        turn = params.get("turn", {})
                        self.completions[turn.get("id")] = turn
                    item = params.get("item", {})
                    if item.get("type") == "commandExecution":
                        if method == "item/started":
                            self.command_started[params.get("turnId")] = True
                        if method == "item/completed":
                            # Kept only in process memory to verify hostname/cwd;
                            # never serialized as transcript/log evidence.
                            self.commands.append(item)
                if "id" in message:
                    if thread != self.target:
                        # A global event stream can include other explicitly
                        # enrolled tests. Never answer approvals for their turns.
                        self.unhandled_external_requests += 1
                        self.changed.set()
                        continue
                    approval = {
                        "id": message["id"], "method": method,
                        "threadMatches": thread == self.target,
                        "mappedId": str(message["id"]).startswith("mesh-approval:"),
                    }
                    self.approvals.append(approval)
                    if method in ("item/commandExecution/requestApproval", "item/fileChange/requestApproval"):
                        response = {"id": message["id"], "result": {"decision": "decline"}}
                    elif method == "item/permissions/requestApproval":
                        response = {"id": message["id"], "result": {"permissions": {}, "scope": "turn"}}
                    else:
                        response = {"id": message["id"], "error": {"code": -32601, "message": "router probe does not authorize this server request"}}
                    await self.socket.send(json.dumps(response))
                self.changed.set()
        except Exception as error:
            for future in self.pending.values():
                if not future.done():
                    future.set_exception(error)
            self.pending.clear()
        finally:
            self.changed.set()

    async def call(self, method, params, request_id=None):
        if request_id is None:
            request_id = self.next_id
            self.next_id += 1
        key = json.dumps(request_id)
        if key in self.pending:
            raise RuntimeError("probe attempted to reuse an outstanding request ID")
        future = asyncio.get_running_loop().create_future()
        self.pending[key] = future
        try:
            await self.socket.send(json.dumps({"id": request_id, "method": method, "params": params}))
            try:
                return await asyncio.wait_for(future, self.timeout)
            except asyncio.TimeoutError:
                raise TimeoutError(method + " observation deadline expired; native outcome unknown") from None
        finally:
            self.pending.pop(key, None)

    async def wait_for(self, predicate, label):
        deadline = time.monotonic() + self.timeout
        while not predicate():
            self.changed.clear()
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(label + "; native outcome requires reconciliation")
            if self.task.done():
                raise RuntimeError("native frontend disconnected while waiting for " + label)
            try:
                await asyncio.wait_for(self.changed.wait(), remaining)
            except asyncio.TimeoutError:
                raise TimeoutError(label + "; native outcome requires reconciliation") from None

    async def turn(self, prompt):
        result = await self.call("turn/start", {"threadId": self.target, "input": [{"type": "text", "text": prompt}]})
        return result["turn"]["id"]

    async def completed(self, turn_id):
        await self.wait_for(lambda: turn_id in self.completions, "turn completion")
        return self.completions[turn_id]

    async def command_begins(self, turn_id, label):
        await self.wait_for(
            lambda: self.command_started.get(turn_id) or turn_id in self.completions,
            label,
        )
        if not self.command_started.get(turn_id):
            raise RuntimeError(label + ": model turn ended without a native command")

    async def close(self):
        await self.socket.close()
        try:
            await asyncio.wait_for(self.task, 5)
        except asyncio.TimeoutError:
            self.task.cancel()


async def rejected_connection(url, token=None):
    headers = {} if token is None else {"Authorization": "Bearer " + token}
    try:
        socket = await connect(url, additional_headers=headers, proxy=None, open_timeout=10)
    except InvalidStatus as exc:
        return exc.response.status_code
    else:
        await socket.close()
        return None


def history_hash(thread):
    return hashlib.sha256(json.dumps(thread.get("turns", []), sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def save(path, evidence):
    path.parent.mkdir(parents=True, mode=0o700, exist_ok=True)
    temporary = path.with_name(path.name + ".new-" + uuid.uuid4().hex)
    descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(descriptor, "w") as stream:
        json.dump(evidence, stream, indent=2, sort_keys=True)
        stream.write("\n")
    temporary.replace(path)


def full_checks(evidence):
    return {
        "unauthenticatedRejected": evidence.get("unauthenticatedWebSocketStatus") == 401,
        "secondControllerRejected": evidence.get("secondControllerStatus") == 409,
        "globalTargetListed": evidence.get("globalListContainsTarget") is True,
        "remoteMetadataCorrect": evidence.get("remoteMetadataMatches") is True,
        "requestIdsCorrelated": evidence.get("mixedRequestIdTypesCorrelated") is True,
        "resumePreservedHistory": evidence.get("resumePreservesIdAndHistory") is True,
        "realRemoteExecution": evidence.get("executionTurnStatus") == "completed"
        and evidence.get("executionOnTargetHost") is True
        and evidence.get("executionInTargetWorkspace") is True,
        "nativeStreaming": evidence.get("streamedAgentDeltas", 0) > 0,
        "approvalDeclinedAndResolved": evidence.get("approvalsDeclined", 0) > 0
        and evidence.get("approvalThreadAndMappedIdsMatch") is True
        and evidence.get("nativeApprovalResolvedEvents", 0) > 0,
        # A JSON-RPC response is not a new request and must not receive a reply.
        "noResponseToApprovalResponse": evidence.get("approvalResponseAcknowledgments") == 0,
        "nativeInterrupt": evidence.get("interruptTurnStatus") == "interrupted",
        "frontendDetachPreservedTask": evidence.get("frontendDisconnectPreservesTask") is True,
    }


async def approval_only(args):
    manifest = json.loads(Path(args.manifest).read_text())
    token_path = Path(manifest["client_token_file"])
    if token_path.stat().st_mode & 0o077:
        raise RuntimeError("operator token file is not private")
    token = token_path.read_text().strip()
    evidence = {
        "timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "kind": "genuine native approval-only retest", "mock": False,
        "binary_sha256": manifest.get("binary_sha256"), "threadId": args.session_id,
        "passed": False,
    }
    client = None
    try:
        client = await RouterClient.open(websocket_url(manifest, args.local_node), token, args.timeout, args.session_id)
        await client.call("thread/resume", {"threadId": args.session_id})
        print("router probe: bounded approval-only retest", file=sys.stderr)
        turn_id = await client.turn(
            "Harmless native approval correlation retest. Request human approval to run "
            "`printf mesh-router-approval-retest` with exec_command sandbox_permissions=require_escalated "
            "and justification='Mesh approval correlation retest'. The client will decline. "
            "Do not retry, inspect files, run other commands, or create subagents."
        )
        evidence["turnId"] = turn_id
        completed = await client.completed(turn_id)
        await asyncio.sleep(0.1)
        approvals = [a for a in client.approvals if a["method"] == "item/commandExecution/requestApproval"]
        evidence["turnStatus"] = completed.get("status")
        evidence["approvalsDeclined"] = len(approvals)
        evidence["approvalThreadAndMappedIdsMatch"] = bool(approvals) and all(a["threadMatches"] and a["mappedId"] for a in approvals)
        evidence["nativeResolvedRequestIdsMatch"] = bool(approvals) and all(a["id"] in client.resolved_approval_ids for a in approvals)
        evidence["unexpectedResponseEchoes"] = len(client.approval_acks)
        evidence["nativeApprovalResolvedEvents"] = client.events["serverRequest/resolved"]
        evidence["passed"] = all((
            evidence["turnStatus"] == "completed", evidence["approvalsDeclined"] == 1,
            evidence["approvalThreadAndMappedIdsMatch"], evidence["nativeResolvedRequestIdsMatch"],
            evidence["unexpectedResponseEchoes"] == 0,
        ))
    except Exception as exc:
        evidence["error"] = type(exc).__name__ + ": " + str(exc)
    finally:
        if client:
            await client.close()
        save(Path(args.evidence), evidence)
    if args.review_full_evidence:
        original_path = Path(args.review_full_evidence)
        original_bytes = original_path.read_bytes()
        original = json.loads(original_bytes)
        checks = full_checks(original)
        reviewed = {
            "sourceEvidence": str(original_path),
            "sourceEvidenceSha256": hashlib.sha256(original_bytes).hexdigest(),
            "sourceOriginalAggregatePassed": original.get("passed"),
            "approvalRetestEvidence": args.evidence,
            "approvalRetestPassed": evidence["passed"],
            "sameBinaryAndThread": original.get("binary_sha256") == evidence["binary_sha256"]
            and original.get("threadId") == evidence["threadId"],
            "oracleCorrection": "Require native serverRequest/resolved and no JSON-RPC response to the approval response.",
            "checks": checks,
        }
        reviewed["passed"] = all(checks.values()) and evidence["passed"] and reviewed["sameBinaryAndThread"]
        review_path = original_path.with_name("router-evidence-reviewed.json")
        save(review_path, reviewed)
        evidence["reviewedEvidence"] = str(review_path)
        evidence["reviewedAggregatePassed"] = reviewed["passed"]
    print(json.dumps(evidence, indent=2, sort_keys=True))
    return 0 if evidence["passed"] and evidence.get("reviewedAggregatePassed", True) else 1


async def probe(args):
    manifest = json.loads(Path(args.manifest).read_text())
    token_path = Path(manifest["client_token_file"])
    if token_path.stat().st_mode & 0o077:
        raise RuntimeError("operator token file is not private")
    token = token_path.read_text().strip()
    nonce = uuid.uuid4().hex[:12]
    evidence = {
        "timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "transport": "real native JSON-RPC over authenticated WebSocket and SSH tunnels",
        "mock": False, "binary_sha256": manifest.get("binary_sha256"),
        "target_node": args.target_node, "completed": False, "passed": False,
        "actualTuiTest": False,
    }
    client = None
    try:
        url = websocket_url(manifest, args.local_node)
        evidence["unauthenticatedWebSocketStatus"] = await rejected_connection(url)
        if args.create_test_session:
            print("router probe: create dedicated native test session", file=sys.stderr)
            created = await asyncio.to_thread(
                operator_rpc, manifest, token, "mesh.create_agent",
                {"node_id": manifest["nodes"][args.target_node]["node_id"],
                 "cwd": manifest["nodes"][args.target_node]["workspace"],
                 "name": "Mesh router probe " + nonce, "request_id": "router-probe-" + nonce},
            )
            target = created["session_id"]
        else:
            target = args.session_id
        evidence["threadId"] = target
        client = await RouterClient.open(url, token, args.timeout, target)
        evidence["nativeInitializePlatform"] = client.platform
        evidence["secondControllerStatus"] = await rejected_connection(url, token)
        print("router probe: global list and response correlation", file=sys.stderr)
        listed, read = await asyncio.gather(
            client.call("thread/list", {"limit": 100}, request_id=7),
            client.call("thread/read", {"threadId": target, "includeTurns": True}, request_id="7"),
        )
        target_entry = next((thread for thread in listed["data"] if thread["id"] == target), None)
        evidence["globalListContainsTarget"] = target_entry is not None
        mesh = (target_entry or {}).get("extra", {}).get("mesh", {})
        evidence["remoteMetadataMatches"] = (
            mesh.get("nodeId") == manifest["nodes"][args.target_node]["node_id"]
            and mesh.get("nodeName") == args.target_node
            and mesh.get("isLocal") is False
        )
        evidence["globalNodeNames"] = sorted({thread.get("extra", {}).get("mesh", {}).get("nodeName", "") for thread in listed["data"]})
        evidence["mixedRequestIdTypesCorrelated"] = read["thread"]["id"] == target and isinstance(listed["data"], list)
        before = read["thread"]
        resumed = await client.call("thread/resume", {"threadId": target})
        evidence["resumePreservesIdAndHistory"] = resumed["thread"]["id"] == target and history_hash(resumed["thread"]) == history_hash(before)
        evidence["remoteModel"] = resumed.get("model")
        evidence["remoteReasoning"] = resumed.get("reasoningEffort", resumed.get("effort"))

        print("router probe: genuine remote hostname/pwd turn", file=sys.stderr)
        turn_id = await client.turn(
            "Harmless native remote-routing test. Run exactly one shell command `hostname; pwd`, "
            "then report those two values. Do not inspect files, use the network, create subagents, "
            "or invoke Mesh tools. Keep the response brief."
        )
        evidence["executionTurnId"] = turn_id
        completed = await client.completed(turn_id)
        evidence["executionTurnStatus"] = completed.get("status")
        output = "\n".join(str(item.get("aggregatedOutput", "")) for item in client.commands)
        nodes = await asyncio.to_thread(operator_rpc, manifest, token, "mesh.list_nodes", {})
        expected_host = next(node["hostname"] for node in nodes if node["node_id"] == manifest["nodes"][args.target_node]["node_id"])
        evidence["executionOnTargetHost"] = expected_host in output
        evidence["executionInTargetWorkspace"] = manifest["nodes"][args.target_node]["workspace"] in output
        evidence["streamedAgentDeltas"] = client.events["item/agentMessage/delta"]
        evidence["commandCompletedEvents"] = len(client.commands)

        print("router probe: genuine native approval, decline through mapped ID", file=sys.stderr)
        approval_turn = await client.turn(
            "Harmless human-approval routing test. Request approval for `printf mesh-router-approval` "
            "using exec_command with sandbox_permissions=require_escalated and justification="
            "'Mesh router approval test'. The test client will decline. Do not retry, run another "
            "command, inspect files, or create subagents."
        )
        completed = await client.completed(approval_turn)
        evidence["approvalTurnStatus"] = completed.get("status")
        evidence["approvalsDeclined"] = len([p for p in client.approvals if p["method"] == "item/commandExecution/requestApproval"])
        evidence["approvalThreadAndMappedIdsMatch"] = bool(client.approvals) and all(p["threadMatches"] and p["mappedId"] for p in client.approvals)
        evidence["approvalResponseAcknowledgments"] = len(client.approval_acks)
        evidence["nativeApprovalResolvedEvents"] = client.events["serverRequest/resolved"]

        print("router probe: native interrupt during harmless sleep", file=sys.stderr)
        interrupt_turn = await client.turn(
            "Harmless interrupt test. Run exactly `sleep 20` once, then say completed. "
            "Do not use other tools or create subagents. The client will interrupt this command."
        )
        evidence["interruptTurnId"] = interrupt_turn
        await client.command_begins(interrupt_turn, "native sleep command start")
        await client.call("turn/interrupt", {"threadId": target, "turnId": interrupt_turn})
        completed = await client.completed(interrupt_turn)
        evidence["interruptTurnStatus"] = completed.get("status")

        print("router probe: disconnect frontend during native execution, then reconcile", file=sys.stderr)
        detached_turn = await client.turn(
            "Harmless frontend-detach test. Run exactly one command `sleep 6; hostname; pwd`, "
            "then reply briefly. Do not inspect files, use other tools, or create subagents. "
            "The frontend will disconnect; keep doing this task."
        )
        evidence["detachedTurnId"] = detached_turn
        await client.command_begins(detached_turn, "detached command start")
        events_before_detach = dict(client.events)
        external_requests_before_detach = client.unhandled_external_requests
        await client.close()
        client = None
        for attempt in range(10):
            try:
                client = await RouterClient.open(url, token, args.timeout, target)
                break
            except InvalidStatus as exc:
                if exc.response.status_code != 409 or attempt == 9:
                    raise
                await asyncio.sleep(0.5)
        await client.call("thread/resume", {"threadId": target})
        deadline = time.monotonic() + args.timeout
        final_thread = None
        while time.monotonic() < deadline:
            final_thread = (await client.call("thread/read", {"threadId": target, "includeTurns": True}))["thread"]
            turn = next((turn for turn in final_thread.get("turns", []) if turn["id"] == detached_turn), None)
            if turn and turn.get("status") in ("completed", "failed", "interrupted"):
                evidence["detachedTurnStatusAfterReconnect"] = turn["status"]
                break
            await asyncio.sleep(1)
        evidence["frontendDisconnectPreservesTask"] = evidence.get("detachedTurnStatusAfterReconnect") == "completed"
        evidence["historyTurnCountAfterReconnect"] = len(final_thread.get("turns", [])) if final_thread else 0
        evidence["historyHashAfterReconnect"] = history_hash(final_thread or {})
        evidence["eventsBeforeDetach"] = events_before_detach
        evidence["eventsAfterReconnect"] = dict(client.events)
        evidence["unrelatedApprovalRequestsLeftUnanswered"] = (
            external_requests_before_detach + client.unhandled_external_requests
        )
        evidence["completed"] = True
        evidence["checks"] = full_checks(evidence)
        evidence["passed"] = all(evidence["checks"].values())
    except Exception as exc:
        evidence["error"] = type(exc).__name__ + ": " + str(exc)
    finally:
        if client:
            await client.close()
        save(Path(args.evidence), evidence)
    print(json.dumps(evidence, indent=2, sort_keys=True))
    return 0 if evidence["passed"] else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", default=str(ROOT / ".mesh/cluster/manifest.json"))
    selection = parser.add_mutually_exclusive_group(required=True)
    selection.add_argument("--create-test-session", action="store_true")
    selection.add_argument("--session-id", help="exact project-owned, explicitly enrolled native thread ID")
    parser.add_argument("--local-node", default="ascend")
    parser.add_argument("--target-node", default="gpuplct")
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--evidence", help="private metadata evidence file; defaults by probe mode")
    parser.add_argument("--approval-only", action="store_true", help="one approval turn on a known healthy test thread")
    parser.add_argument("--review-full-evidence", help="preserve and re-evaluate captured full-run observations with the corrected JSON-RPC oracle")
    args = parser.parse_args()
    if args.approval_only and not args.session_id:
        parser.error("--approval-only requires --session-id")
    if args.review_full_evidence and not args.approval_only:
        parser.error("--review-full-evidence requires --approval-only")
    if args.evidence is None:
        args.evidence = str(ROOT / ".mesh/cluster" / ("router-approval-evidence.json" if args.approval_only else "router-evidence.json"))
    if args.approval_only and args.review_full_evidence and Path(args.evidence).resolve() == Path(args.review_full_evidence).resolve():
        parser.error("approval retest evidence must not overwrite original full-run evidence")
    return asyncio.run(approval_only(args) if args.approval_only else probe(args))


if __name__ == "__main__":
    sys.exit(main())
