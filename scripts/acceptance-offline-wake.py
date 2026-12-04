#!/usr/bin/env python3
"""Prove one real enqueued peer request wakes once after the target Node reconnects.

Uses only the explicitly joined A/B Sessions from successful Test C, and stops
only the managed project gpuplct Mesh Node. All native model work is performed
by those real Sessions. Evidence stores IDs, check results and hashes, not
credentials or conversation bodies.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import time
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[1]
SSH = ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10"]
NODE_UNIT = "codex-mesh-test-node.service"

SQL_READ = r'''
import json,sqlite3,sys,urllib.parse
path,kind,key=sys.argv[1:]
db=sqlite3.connect('file:'+urllib.parse.quote(path,safe='/')+'?mode=ro',uri=True,timeout=5)
if kind=='hub':
 rows=db.execute('SELECT sender,recipient,stage,envelope FROM messages WHERE message_id=?',(key,)).fetchall()
 data={'count':len(rows),'rows':[]}
 for sender,recipient,stage,raw in rows:
  env=json.loads(raw)
  data['rows'].append({'sender':sender,'recipient':recipient,'stage':stage,'message_id':env.get('message_id'),'message_type':env.get('message_type'),'delivery_mode':env.get('delivery_mode'),'content_sha256':__import__('hashlib').sha256(json.dumps(env.get('content'),sort_keys=True,separators=(',',':')).encode()).hexdigest()})
else:
 rows=db.execute('SELECT session_id,status,turn_id,wake_counted,acked FROM deliveries WHERE message_id=?',(key,)).fetchall()
 data={'count':len(rows),'rows':[{'session_id':r[0],'status':r[1],'turn_id':r[2],'wake_counted':r[3],'acked':r[4]} for r in rows]}
print(json.dumps(data))
db.close()
'''


def run(args: list[object]) -> str:
    result = subprocess.run([str(value) for value in args], capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(shlex.join([str(value) for value in args]) + " failed: " + result.stderr.strip())
    return result.stdout.strip()


def remote(host: str, args: list[object]) -> str:
    return run(SSH + [host, shlex.join([str(value) for value in args])])


def private_json(path: Path, value: object) -> None:
    path.parent.mkdir(parents=True, mode=0o700, exist_ok=True)
    temporary = path.with_name(path.name + ".new-" + uuid.uuid4().hex)
    descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(descriptor, "w") as stream:
        json.dump(value, stream, indent=2, sort_keys=True)
        stream.write("\n")
    temporary.replace(path)


def history_hash(thread: dict) -> str:
    raw = json.dumps(thread.get("turns", []), sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(raw).hexdigest()


def item_text(turn: dict) -> list[str]:
    return [item.get("text", "") for item in turn.get("items", []) if item.get("type") == "agentMessage"]


def tool_items(thread: dict, name: str) -> list[dict]:
    return [item for turn in thread.get("turns", []) for item in turn.get("items", [])
            if item.get("type") == "dynamicToolCall" and item.get("tool") == name]


def tool_values(item: dict) -> list[dict]:
    values = []
    for content in item.get("contentItems") or []:
        if content.get("type") == "inputText":
            try:
                value = json.loads(content["text"])
            except (KeyError, ValueError):
                continue
            if isinstance(value, dict):
                values.append(value)
    return values


class Acceptance:
    def __init__(self, args: argparse.Namespace):
        self.args = args
        if args.evidence.exists():
            raise RuntimeError("evidence path already exists; choose a new --evidence path to preserve prior results")
        self.manifest = json.loads(args.manifest.read_text())
        self.cluster_dir = args.manifest.parent
        self.cluster = json.loads(args.cluster_evidence.read_text())
        required = ("C_B_model_sent_authentic_result_envelope", "C_A_model_consumed_same_authentic_B_result")
        if self.cluster.get("failure") or not all(self.cluster.get("checks", {}).get(key) is True for key in required):
            raise RuntimeError("requires successful real Test C evidence")
        self.a = self.cluster["sessions"]["A"]
        self.b = self.cluster["sessions"]["B"]
        self.nodes = self.manifest["nodes"]
        self.token = Path(self.manifest["client_token_file"]).read_text().strip()
        if Path(self.manifest["client_token_file"]).stat().st_mode & 0o077:
            raise RuntimeError("operator token file is not private")
        self.http = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        self.stopped = False
        self.evidence = {
            "kind": "real-offline-enqueued-request-wake",
            "startedAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "mock": False,
            "sessions": {"A": self.a, "B": self.b},
            "meshBinarySha256": self.manifest.get("binary_sha256"),
            "checks": {},
            "passed": False,
        }

    def save(self) -> None:
        private_json(self.args.evidence, self.evidence)

    def check(self, key: str, passed: bool) -> None:
        self.evidence["checks"][key] = bool(passed)
        self.save()
        if not passed:
            raise AssertionError(key)
        print("PASS " + key, flush=True)

    def rpc(self, method: str, params: dict | None = None) -> object:
        request = urllib.request.Request(
            self.manifest["hub_url"].rstrip("/") + "/v1/rpc",
            data=json.dumps({"id": "offline-wake-" + uuid.uuid4().hex, "method": method, "params": params or {}}).encode(),
            headers={"Authorization": "Bearer " + self.token, "Content-Type": "application/json"},
        )
        with self.http.open(request, timeout=75) as response:
            result = json.load(response)
        if "error" in result:
            raise RuntimeError(str(result["error"].get("message")))
        return result["result"]

    def native(self, node: str, method: str, params: dict) -> object:
        return self.rpc("mesh.native", {"node_id": self.nodes[node]["node_id"], "request": {"method": method, "params": params}})

    def read(self, node: str, session: str) -> dict:
        return self.native(node, "thread/read", {"threadId": session, "includeTurns": True})["thread"]

    def wait(self, description: str, callback, timeout: int = 300):
        deadline = time.monotonic() + timeout
        last = None
        while time.monotonic() < deadline:
            try:
                value = callback()
                if value:
                    return value
            except (OSError, RuntimeError, ValueError) as error:
                last = str(error)
            time.sleep(1)
        raise TimeoutError(description + ("; last observation: " + last if last else ""))

    def node(self, name: str, status: str) -> dict | None:
        return next((item for item in self.rpc("mesh.list_nodes")
                     if item["node_id"] == self.nodes[name]["node_id"] and item["connection_status"] == status), None)

    def database(self, host: str, path: str, kind: str, message_id: str) -> dict:
        return json.loads(remote(host, ["python3", "-c", SQL_READ, path, kind, message_id]))

    def sender_turn(self, turn_id: str, timeout: int = 300) -> dict:
        def terminal():
            thread = self.read("ascend", self.a)
            return next((turn for turn in thread.get("turns", []) if turn.get("id") == turn_id
                         and turn.get("status") in ("completed", "failed", "interrupted")), None)
        turn = self.wait("sender Agent A native turn did not finish", terminal, timeout)
        if turn["status"] != "completed":
            raise RuntimeError("sender Agent A native turn failed: " + str(turn.get("error")))
        return self.read("ascend", self.a)

    def execute(self) -> None:
        unit_path = Path.home() / ".config/systemd/user" / NODE_UNIT
        if not unit_path.read_text().startswith("# Managed by Codex Mesh project test deployment."):
            raise RuntimeError("gpuplct Node service is not the managed project test unit")
        remote("gpuplct", ["python3", "-c",
            "import json,pathlib,sys; c=json.loads(pathlib.Path(sys.argv[1]).read_text()); assert c['auto_wake'] is True and c['node_id']==sys.argv[2]",
            self.nodes["gpuplct"]["config"], self.nodes["gpuplct"]["node_id"]])
        remote("gpuplct", ["python3", "-c",
            "import pathlib,sys; p=pathlib.Path.home()/'.config/systemd/user'/sys.argv[1]; assert p.read_text().startswith('# Managed by Codex Mesh project test deployment.')", NODE_UNIT])
        run(["systemctl", "--user", "is-active", NODE_UNIT])
        remote("gpuplct", ["systemctl", "--user", "is-active", NODE_UNIT])
        before_nodes = self.rpc("mesh.list_nodes")
        generations = {item["node_name"]: item["generation"] for item in before_nodes}
        a_before = self.read("ascend", self.a)
        b_before = self.read("gpuplct", self.b)
        for label, thread in (("A", a_before), ("B", b_before)):
            if thread.get("status", {}).get("type") not in ("idle", "notLoaded"):
                raise RuntimeError(f"refusing acceptance while Agent {label} is active")
            if any(turn.get("status") not in ("completed", "failed", "interrupted") for turn in thread.get("turns", [])):
                raise RuntimeError(f"refusing acceptance while Agent {label} has a nonterminal turn")
        before_hash = history_hash(b_before)
        a_history_before = history_hash(a_before)
        gpu_threads = []
        cursor = None
        while True:
            params = {"limit": 100}
            if cursor:
                params["cursor"] = cursor
            page = self.native("gpuplct", "thread/list", params)
            gpu_threads.extend(page["data"])
            cursor = page.get("nextCursor")
            if not cursor:
                break
        active_gpu_threads = [
            {"threadId": thread.get("id"), "status": thread.get("status", {}).get("type")}
            for thread in gpu_threads
            if thread.get("status", {}).get("type") not in ("idle", "notLoaded", "systemError")
        ]
        if active_gpu_threads:
            raise RuntimeError("refusing to restart gpuplct Node while a native Session is active: "
                               + json.dumps(active_gpu_threads))
        self.evidence.update({"nodeGenerationsBefore": generations, "AHistoryBeforeSha256": a_history_before,
                              "BHistoryBeforeSha256": before_hash,
                              "gpuplctSessionsBeforeRestart": [
                                  {"threadId": thread.get("id"), "status": thread.get("status", {}).get("type")}
                                  for thread in gpu_threads
                              ]})
        self.check("precondition_all_gpuplct_native_sessions_idle_or_unloaded", True)

        # A native turn can start only on a loaded Session. Restore its exact
        # existing ID through the shared App Server and prove no history change.
        self.native("ascend", "thread/resume", {"threadId": self.a})
        a_resumed = self.read("ascend", self.a)
        self.check("A_existing_native_session_resumed_without_history_change",
                   a_resumed["id"] == self.a and history_hash(a_resumed) == a_history_before
                   and a_resumed.get("status", {}).get("type") == "idle")

        message_id = "mesh-offline-wake-" + uuid.uuid4().hex
        nonce = "MESH_OFFLINE_WAKE_" + uuid.uuid4().hex[:12]
        content = ("Harmless queued acceptance request. Compute 37 * 41, then use mesh_send_message exactly once "
                   "to send a result message with delivery_mode notify to native sender session " + self.a +
                   ". Include the exact marker " + nonce + " and the computed value. Do not run shell commands.")
        self.evidence.update({"messageId": message_id, "nonce": nonce, "messageContentSha256": hashlib.sha256(content.encode()).hexdigest()})
        self.save()
        print("Stopping only the managed gpuplct test Node", flush=True)
        self.stopped = True
        remote("gpuplct", ["systemctl", "--user", "stop", NODE_UNIT])
        self.wait("Hub did not observe gpuplct Node offline", lambda: self.node("gpuplct", "offline"), 90)
        self.check("gpuplct_node_offline_before_send", True)

        prompt = ("Authorized harmless offline-queue acceptance. Call mesh_send_message exactly once with these "
                  "exact arguments and do not change them: " + json.dumps({
                      "recipient_session_id": self.b, "content": content, "message_type": "request",
                      "delivery_mode": "enqueue", "message_id": message_id,
                  }) + ". Then report only the tool's actual duplicate flag and message ID. Do not use other Mesh tools.")
        started = self.native("ascend", "turn/start", {"threadId": self.a, "input": [{"type": "text", "text": prompt}]})
        a_after = self.sender_turn(started["turn"]["id"])
        calls = tool_items(a_after, "mesh_send_message")
        matches = []
        for item in calls:
            for value in tool_values(item):
                message = value.get("message", {})
                if message.get("message_id") == message_id and message.get("sender_session_id") == self.a:
                    matches.append((item, value, message))
        self.check("A_real_native_model_called_mesh_send_message", bool(matches))
        exact = bool(matches) and all(
            message.get("recipient_session_id") == self.b and message.get("message_type") == "request"
            and message.get("delivery_mode") == "enqueue" and message.get("content") == content
            and item.get("status") == "completed" for item, _, message in matches
        )
        self.check("A_tool_result_is_exact_authenticated_offline_enqueue", exact)
        self.check("A_model_sent_stable_message_id_only_once", len(matches) == 1)

        hub_path = str(Path(self.manifest["hub"]["state_dir"]) / "hub.sqlite")
        node_path = str(Path(self.nodes["gpuplct"]["state_dir"]) / "node.sqlite")
        hub_offline = self.database("ali", hub_path, "hub", message_id)
        node_offline = self.database("gpuplct", node_path, "node", message_id)
        self.evidence["HubWhileBOffline"] = hub_offline
        self.evidence["NodeWhileBOffline"] = node_offline
        self.check("Hub_persisted_one_hub_received_request_while_B_offline",
                   hub_offline["count"] == 1 and hub_offline["rows"][0]["stage"] == "hub_received"
                   and hub_offline["rows"][0]["delivery_mode"] == "enqueue")
        self.check("B_has_no_delivery_copy_before_reconnect", node_offline["count"] == 0)

        print("Restarting only the managed gpuplct test Node to deliver and wake B", flush=True)
        remote("gpuplct", ["systemctl", "--user", "start", NODE_UNIT])
        self.wait("gpuplct Node did not reregister", lambda: (node if (node := self.node("gpuplct", "online"))
                   and node["generation"] > generations["gpuplct"] else None), 120)
        self.stopped = False
        self.check("gpuplct_reregistered_with_new_generation", True)

        def processed_thread():
            delivery = self.database("gpuplct", node_path, "node", message_id)
            if delivery["count"] != 1 or delivery["rows"][0]["status"] != "processed":
                return None
            thread = self.read("gpuplct", self.b)
            before_turn_ids = {turn.get("id") for turn in b_before.get("turns", [])}
            turns = [turn for turn in thread.get("turns", []) if turn.get("id") not in before_turn_ids]
            return (delivery, thread, turns) if turns else None

        delivery, b_after, new_turns = self.wait("B did not complete the queued request turn", processed_thread, 360)
        hub_after = self.database("ali", hub_path, "hub", message_id)
        self.evidence["NodeAfterWake"] = delivery
        self.evidence["HubAfterWake"] = hub_after
        self.evidence["BHistoryAfterWakeSha256"] = history_hash(b_after)
        self.evidence["BNewTurnIds"] = [turn.get("id") for turn in new_turns]
        self.check("B_has_one_durable_processed_delivery_and_one_wake_count",
                   delivery["count"] == 1 and delivery["rows"][0]["wake_counted"] == 1
                   and delivery["rows"][0]["turn_id"] and len(new_turns) == 1
                   and delivery["rows"][0]["turn_id"] == new_turns[0].get("id"))
        self.check("B_wake_turn_completed", new_turns[0].get("status") == "completed")
        messages = "\n".join(text for turn in new_turns for text in item_text(turn))
        self.check("B_real_model_understood_offline_request_marker_and_result",
                   nonce in messages and "1517" in messages)
        replies = [value["message"] for item in tool_items(b_after, "mesh_send_message")
                   for value in tool_values(item) if isinstance(value.get("message"), dict)
                   and value["message"].get("message_id") != message_id
                   and value["message"].get("sender_session_id") == self.b
                   and value["message"].get("recipient_session_id") == self.a
                   and value["message"].get("message_type") == "result"
                   and value["message"].get("delivery_mode") == "notify"
                   and nonce in str(value["message"].get("content", ""))]
        self.check("B_real_native_model_sent_attributed_result_to_A", bool(replies))
        self.check("Hub_marks_the_same_request_processed_once",
                   hub_after["count"] == 1 and hub_after["rows"][0]["stage"] == "processed")

        hash_after_wake = history_hash(b_after)
        second_generation = self.node("gpuplct", "online")["generation"]
        if b_after.get("status", {}).get("type") not in ("idle", "notLoaded"):
            raise RuntimeError("B is still active; refusing second Node restart")
        self.stopped = True
        remote("gpuplct", ["systemctl", "--user", "restart", NODE_UNIT])
        self.wait("gpuplct second Node generation did not become online",
                  lambda: (node if (node := self.node("gpuplct", "online"))
                           and node["generation"] > second_generation else None), 120)
        self.stopped = False
        replayed = self.database("gpuplct", node_path, "node", message_id)
        after_restart = self.read("gpuplct", self.b)
        self.evidence["NodeAfterSecondRestart"] = replayed
        self.evidence["BHistoryAfterSecondRestartSha256"] = history_hash(after_restart)
        self.check("second_restart_did_not_dispatch_or_duplicate_request",
                   replayed["count"] == 1 and replayed["rows"][0]["status"] == "processed"
                   and replayed["rows"][0]["turn_id"] == delivery["rows"][0]["turn_id"]
                   and history_hash(after_restart) == hash_after_wake)
        self.check("B_has_exactly_one_completed_new_turn_after_second_restart",
                   len([turn for turn in after_restart.get("turns", [])
                        if turn.get("id") in {item.get("id") for item in new_turns}
                        and turn.get("status") == "completed"]) == 1)
        self.evidence["passed"] = all(self.evidence["checks"].values())

    def cleanup(self) -> None:
        if self.stopped:
            try:
                remote("gpuplct", ["systemctl", "--user", "start", NODE_UNIT])
            except Exception as error:  # keep the failure in evidence without hiding it
                self.evidence["cleanupError"] = str(error)
                self.evidence["passed"] = False
        self.evidence["finishedAt"] = datetime.datetime.now(datetime.timezone.utc).isoformat()
        self.save()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, default=ROOT / ".mesh/cluster/manifest.json")
    parser.add_argument("--cluster-evidence", type=Path, default=ROOT / ".mesh/cluster/acceptance-evidence-ABC-delivery-passed.json")
    parser.add_argument("--evidence", type=Path, default=ROOT / ".mesh/cluster/offline-wake-evidence.json")
    args = parser.parse_args()
    acceptance = Acceptance(args)
    try:
        acceptance.execute()
        return 0 if acceptance.evidence["passed"] else 1
    except BaseException as error:
        acceptance.evidence["failure"] = {"type": type(error).__name__, "message": str(error)}
        raise
    finally:
        acceptance.cleanup()


if __name__ == "__main__":
    sys.exit(main())
