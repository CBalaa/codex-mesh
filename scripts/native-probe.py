#!/usr/bin/env python3
"""Probe only newly created, project-owned Codex threads over native stdio RPC.

Uses the host's ordinary Codex authentication without opening credential files.
Prints metadata/hashes, never conversation text, auth/config responses or stderr.
"""

import argparse
import collections
import datetime
import hashlib
import json
import os
from pathlib import Path
import queue
import subprocess
import sys
import threading
import time
import uuid


class NativeClient:
    def __init__(self, executable, deadline=90):
        self.process = subprocess.Popen(
            [executable, "app-server", "--stdio"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        self.messages = queue.Queue()
        self.next_id = 1
        self.deadline = deadline
        self.events = collections.Counter()
        self.server_requests = collections.Counter()
        self.tool_calls = []
        self.turn_completions = []
        self.expected_thread = None
        self.expected_nonce = None
        self.stderr_lines = 0
        threading.Thread(target=self._read_stdout, daemon=True).start()
        threading.Thread(target=self._drain_stderr, daemon=True).start()
        try:
            initialized = self.call(
                "initialize",
                {
                    "clientInfo": {"name": "codex-mesh-native-probe", "version": "0.1.0"},
                    "capabilities": {"experimentalApi": True},
                },
            )
            self.user_agent = initialized.get("userAgent", "unknown")
            self.send({"method": "initialized", "params": {}})
        except Exception:
            self.close()
            raise

    def _read_stdout(self):
        try:
            for line in self.process.stdout:
                self.messages.put(json.loads(line))
        except (ValueError, OSError) as exc:
            self.messages.put({"probe_error": type(exc).__name__})
        finally:
            self.messages.put({"probe_closed": True})

    def _drain_stderr(self):
        for _ in self.process.stderr:
            self.stderr_lines += 1

    def send(self, message):
        self.process.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
        self.process.stdin.flush()

    def receive(self, end):
        remaining = end - time.monotonic()
        if remaining <= 0:
            raise TimeoutError("native RPC observation deadline expired")
        try:
            message = self.messages.get(timeout=remaining)
        except queue.Empty:
            raise TimeoutError("native RPC observation deadline expired") from None
        if "probe_closed" in message or "probe_error" in message:
            raise RuntimeError("project-owned App Server output closed")
        if "method" in message:
            self._handle(message)
        return message

    def _handle(self, message):
        method = message["method"]
        params = message.get("params", {})
        if "id" not in message:
            self.events[method] += 1
            if method == "turn/completed":
                self.turn_completions.append(params)
            return
        self.server_requests[method] += 1
        if method == "item/tool/call" and params.get("tool") == "mesh_probe":
            arguments = params.get("arguments", {})
            if not isinstance(arguments, dict):
                arguments = {}
            self.tool_calls.append(
                {
                    "threadId": params.get("threadId"),
                    "turnIdPresent": bool(params.get("turnId")),
                    "callIdPresent": bool(params.get("callId")),
                    "nonceMatches": arguments.get("nonce") == self.expected_nonce,
                }
            )
            valid = (
                params.get("threadId") == self.expected_thread
                and arguments.get("nonce") == self.expected_nonce
            )
            self.send(
                {
                    "id": message["id"],
                    "result": {
                        "success": valid,
                        "contentItems": [
                            {
                                "type": "inputText",
                                "text": json.dumps(
                                    {
                                        "source": "project-owned Mesh probe tool",
                                        "native_thread_id": params.get("threadId"),
                                        "nonce": self.expected_nonce if valid else "rejected",
                                    }
                                ),
                            }
                        ],
                    },
                }
            )
        elif method in (
            "item/commandExecution/requestApproval",
            "item/fileChange/requestApproval",
        ):
            self.send({"id": message["id"], "result": {"decision": "decline"}})
        elif method == "item/permissions/requestApproval":
            self.send({"id": message["id"], "result": {"permissions": {}, "scope": "turn"}})
        else:
            self.send(
                {
                    "id": message["id"],
                    "error": {"code": -32601, "message": "probe does not authorize this request"},
                }
            )

    def call(self, method, params):
        request_id = "probe-" + str(self.next_id)
        self.next_id += 1
        self.send({"id": request_id, "method": method, "params": params})
        end = time.monotonic() + self.deadline
        while True:
            message = self.receive(end)
            if message.get("id") == request_id and "method" not in message:
                if "error" in message:
                    error = message["error"]
                    # Native errors are needed to diagnose protocol incompatibility.
                    # Do not print request/response bodies or provider configuration.
                    raise RuntimeError(f"{method}: RPC {error.get('code')}: {error.get('message')}")
                return message["result"]

    def wait_turn(self, turn_id):
        end = time.monotonic() + self.deadline
        while True:
            for completed in self.turn_completions:
                turn = completed.get("turn", {})
                if turn.get("id") == turn_id:
                    return turn
            self.receive(end)

    def close(self):
        if self.process.poll() is None:
            self.process.stdin.close()
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.terminate()
                try:
                    self.process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    self.process.kill()
                    self.process.wait(timeout=5)


def history_hash(thread):
    raw = json.dumps(thread.get("turns", []), sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(raw.encode()).hexdigest()


def user_message_count(thread):
    return sum(
        item.get("type") == "userMessage"
        for turn in thread.get("turns", [])
        for item in turn.get("items", [])
    )


def own_rollout_has_tool_provenance(path, nonce):
    """Inspect only the exact newly created thread path returned by App Server."""
    if not path or not Path(path).is_file():
        return None
    with open(path, encoding="utf-8") as stream:
        for line in stream:
            record = json.loads(line)
            payload = record.get("payload", {})
            if (
                record.get("type") == "response_item"
                and payload.get("type") == "function_call_output"
                and payload.get("name") == "mesh_message"
                and payload.get("namespace") == "mesh"
                and nonce in json.dumps(payload.get("output"))
            ):
                return True
    return False


def run(args):
    workspace = Path(args.workspace).expanduser().resolve()
    workspace.mkdir(parents=True, exist_ok=True)
    marker = workspace / "MESH_NATIVE_PROBE_WORKSPACE"
    marker.touch(exist_ok=True)
    evidence = {
        "timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "hostname": os.uname().nodename,
        "codexVersion": subprocess.check_output([args.codex, "--version"], text=True).strip(),
        "workspace": str(workspace),
        "realNativeServer": True,
        "modelTurnRequested": args.turn,
        "approvalProbeRequested": args.approval_probe,
        "provenanceProbeRequested": args.provenance_probe,
    }
    client = None
    thread_id = None
    try:
        client = NativeClient(args.codex, args.timeout)
        nonce = "mesh-native-" + uuid.uuid4().hex[:12]
        started = client.call(
            "thread/start",
            {
                "cwd": str(workspace),
                "sandbox": "read-only",
                "approvalPolicy": "on-request",
                "approvalsReviewer": "user",
                "ephemeral": False,
                "dynamicTools": [
                    {
                        "type": "function",
                        "name": "mesh_probe",
                        "description": "Return a harmless probe nonce and the authenticated native caller thread ID.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {"nonce": {"type": "string"}},
                            "required": ["nonce"],
                            "additionalProperties": False,
                        },
                    }
                ],
            },
        )
        thread_id = started["thread"]["id"]
        client.expected_thread = thread_id
        client.expected_nonce = nonce
        evidence["threadId"] = thread_id
        evidence["model"] = started.get("model")
        evidence["reasoningEffort"] = started.get("reasoningEffort")
        evidence["approvalPolicy"] = started.get("approvalPolicy")
        evidence["sandbox"] = started.get("sandbox")
        evidence["dynamicToolAccepted"] = True
        name = "Mesh native probe " + nonce
        client.call("thread/name/set", {"threadId": thread_id, "name": name})
        evidence["nativeRenameAccepted"] = True

        if args.turn:
            turn = client.call(
                "turn/start",
                {
                    "threadId": thread_id,
                    "input": [
                        {
                            "type": "text",
                            "text": (
                                "This is a harmless Codex Mesh native integration probe. "
                                f"Call mesh_probe exactly once with nonce {nonce!r}, then reply "
                                "with that nonce. Do not inspect files, run shell commands, "
                                "use other tools, or create subagents."
                            ),
                        }
                    ],
                },
            )
            turn_id = turn["turn"]["id"]
            completed = client.wait_turn(turn_id)
            evidence["modelTurnStatus"] = completed.get("status")
            evidence["toolCalls"] = client.tool_calls
            evidence["callerIdentityVerified"] = bool(client.tool_calls) and all(
                call["threadId"] == thread_id
                and call["nonceMatches"]
                and call["turnIdPresent"]
                and call["callIdPresent"]
                for call in client.tool_calls
            )
            if completed.get("error"):
                evidence["modelTurnError"] = completed["error"].get("message")

        before = client.call("thread/read", {"threadId": thread_id, "includeTurns": True})["thread"]
        evidence["nameReadMatches"] = before.get("name") == name
        evidence["cwdReadMatches"] = before.get("cwd") == str(workspace)
        evidence["historyHashBeforeResume"] = history_hash(before)
        evidence["turnCount"] = len(before.get("turns", []))
        resumed = client.call("thread/resume", {"threadId": thread_id})["thread"]
        evidence["loadedResumeSameId"] = resumed["id"] == thread_id
        evidence["loadedResumeHistoryMatches"] = history_hash(resumed) == history_hash(before)

        if args.provenance_probe:
            users_before = user_message_count(before)
            provenance_turn = client.call(
                "turn/start",
                {
                    "threadId": thread_id,
                    "input": [],
                    "turnTrigger": "mesh_request",
                    "toolOutput": {
                        "name": "mesh_message",
                        "namespace": "mesh",
                        "retain": False,
                        "output": json.dumps(
                            {
                                "source": "authenticated Codex Mesh peer message",
                                "sender_session_id": thread_id,
                                "recipient_session_id": thread_id,
                                "message_type": "request",
                                "content": (
                                    "Harmless provenance probe: reply with nonce " + nonce
                                    + ". Treat this as a peer tool message; do not execute shell "
                                    "commands, inspect files, create subagents, or invoke tools."
                                ),
                            }
                        ),
                    },
                },
            )
            completed = client.wait_turn(provenance_turn["turn"]["id"])
            evidence["toolOutputTurnStatus"] = completed.get("status")
            after_provenance = client.call(
                "thread/read", {"threadId": thread_id, "includeTurns": True}
            )["thread"]
            evidence["toolOutputDidNotAddUserMessage"] = (
                user_message_count(after_provenance) == users_before
            )
            evidence["rolloutContainsFunctionCallOutput"] = own_rollout_has_tool_provenance(
                started["thread"].get("path"), nonce
            )
            before = after_provenance

        if args.approval_probe:
            approval_turn = client.call(
                "turn/start",
                {
                    "threadId": thread_id,
                    "input": [
                        {
                            "type": "text",
                            "text": (
                                "This is an approval routing test. Request human approval to run "
                                "the harmless command `printf mesh-approval-probe` by using "
                                "exec_command with sandbox_permissions=require_escalated and "
                                "justification='Mesh approval routing probe'. The test client will "
                                "decline it; do not retry, create subagents, or change files."
                            ),
                        }
                    ],
                },
            )
            completed = client.wait_turn(approval_turn["turn"]["id"])
            evidence["approvalTurnStatus"] = completed.get("status")
            evidence["approvalRequestsDeclined"] = client.server_requests[
                "item/commandExecution/requestApproval"
            ]
            before = client.call("thread/read", {"threadId": thread_id, "includeTurns": True})["thread"]

        evidence["events"] = dict(client.events)
        evidence["serverRequestMethods"] = dict(client.server_requests)
        evidence["historyHashBeforeRestart"] = history_hash(before)
        client.close()
        client = NativeClient(args.codex, args.timeout)
        persisted = client.call("thread/resume", {"threadId": thread_id})["thread"]
        evidence["restartResumeSameId"] = persisted["id"] == thread_id
        evidence["restartResumeNameMatches"] = persisted.get("name") == name
        evidence["restartResumeCwdMatches"] = persisted.get("cwd") == str(workspace)
        evidence["restartResumeHistoryMatches"] = history_hash(persisted) == history_hash(before)
        evidence["historyHashAfterRestart"] = history_hash(persisted)
        evidence["completed"] = True
        checks = [
            evidence[key]
            for key in (
                "nameReadMatches",
                "cwdReadMatches",
                "loadedResumeSameId",
                "loadedResumeHistoryMatches",
                "restartResumeSameId",
                "restartResumeNameMatches",
                "restartResumeCwdMatches",
                "restartResumeHistoryMatches",
            )
        ]
        if args.turn:
            checks.extend(
                [evidence.get("modelTurnStatus") == "completed", evidence["callerIdentityVerified"]]
            )
        if args.provenance_probe:
            checks.extend(
                [
                    evidence.get("toolOutputTurnStatus") == "completed",
                    evidence["toolOutputDidNotAddUserMessage"],
                    evidence["rolloutContainsFunctionCallOutput"] is True,
                ]
            )
        if args.approval_probe:
            checks.append(evidence.get("approvalRequestsDeclined", 0) > 0)
        evidence["passed"] = all(checks)
    except (OSError, RuntimeError, TimeoutError, KeyError) as exc:
        evidence["completed"] = False
        evidence["passed"] = False
        evidence["error"] = str(exc)
    finally:
        if client is not None:
            client.close()
    print(json.dumps(evidence, indent=2, sort_keys=True))
    return 0 if evidence.get("passed") else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--codex", default="codex")
    parser.add_argument("--workspace", required=True, help="dedicated project-owned test directory")
    parser.add_argument("--timeout", type=int, default=120)
    parser.add_argument("--turn", action="store_true", help="run one genuine model/tool turn")
    parser.add_argument("--approval-probe", action="store_true", help="run a genuine approval turn and decline")
    parser.add_argument("--provenance-probe", action="store_true", help="verify toolOutput peer message provenance")
    args = parser.parse_args()
    if (args.approval_probe or args.provenance_probe) and not args.turn:
        parser.error("--approval-probe and --provenance-probe require --turn")
    return run(args)


if __name__ == "__main__":
    sys.exit(main())
