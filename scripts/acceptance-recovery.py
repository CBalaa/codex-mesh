#!/usr/bin/env python3
"""Real project-only recovery/security checks after successful genuine Test C.

Stops/restarts only the authorized codex-mesh-test Hub/remote Node. Requires all
managed native sessions idle/terminal and no native frontend controller. Messages
originate from a real model tool call, never an operator posing as a Session.
"""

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
import urllib.error
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[1]
SSH = ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10"]
HUB_UNIT = "codex-mesh-test-hub.service"
NODE_UNIT = "codex-mesh-test-node.service"


def private_json(path, value):
    path = Path(path)
    path.parent.mkdir(parents=True, mode=0o700, exist_ok=True)
    temporary = path.with_name(path.name + ".new-" + uuid.uuid4().hex)
    descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(descriptor, "w") as stream:
        json.dump(value, stream, indent=2, sort_keys=True)
        stream.write("\n")
    temporary.replace(path)


def command(args):
    result = subprocess.run([str(arg) for arg in args], capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError("command failed: " + shlex.join([str(arg) for arg in args]) + "\n" + result.stderr.strip())
    return result.stdout


def remote(host, args):
    return command(SSH + [host, shlex.join([str(arg) for arg in args])])


def service(host, action, unit):
    if (host, unit) not in (("ali", HUB_UNIT), ("gpuplct", NODE_UNIT)):
        raise RuntimeError("refusing to control a service outside the exact project test scope")
    return remote(host, ["systemctl", "--user", action, unit])


def verify_managed_service(host, unit):
    code = "import pathlib,sys; p=pathlib.Path.home()/'.config/systemd/user'/sys.argv[1]; assert p.read_text().startswith('# Managed by Codex Mesh project test deployment.')"
    remote(host, ["python3", "-c", code, unit])
    service(host, "is-active", unit)


def history_hash(thread):
    return hashlib.sha256(json.dumps(thread.get("turns", []), sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def tool_outputs(item):
    values = []
    for content in item.get("contentItems") or []:
        if content.get("type") == "inputText":
            try:
                values.append(json.loads(content["text"]))
            except (KeyError, ValueError):
                pass
    return values


# Read only rows for the exact message ID produced by this genuine model test.
# No Node credential is used, no live connection is fenced, and no row is written.
SQL_OBSERVE = r'''
import hashlib,json,sqlite3,sys,urllib.parse
path,kind,key=sys.argv[1:]
db=sqlite3.connect('file:'+urllib.parse.quote(path,safe='/')+'?mode=ro',uri=True,timeout=5)
if kind=='hub':
    rows=db.execute('SELECT sender,recipient,stage,envelope FROM messages WHERE message_id=?',(key,)).fetchall()
    out={'count':len(rows),'rows':[]}
    for sender,recipient,stage,raw in rows:
        envelope=json.loads(raw)
        content=envelope.get('content')
        out['rows'].append({'sender':sender,'recipient':recipient,'stage':stage,'message_id':envelope.get('message_id'),'delivery_mode':envelope.get('delivery_mode'),'message_type':envelope.get('message_type'),'contentSha256':hashlib.sha256(json.dumps(content,sort_keys=True,separators=(',',':')).encode()).hexdigest()})
else:
    rows=db.execute('SELECT session_id,status,turn_id,wake_counted FROM deliveries WHERE message_id=?',(key,)).fetchall()
    out={'count':len(rows),'rows':[{'session_id':r[0],'status':r[1],'turn_id':r[2],'wake_counted':r[3]} for r in rows]}
print(json.dumps(out))
db.close()
'''


class Recovery:
    def __init__(self, args):
        self.args = args
        self.manifest = json.loads(Path(args.manifest).read_text())
        self.acceptance = json.loads(Path(args.acceptance).read_text())
        required = ("C_B_model_sent_authentic_result_envelope", "C_A_model_consumed_same_authentic_B_result")
        if self.acceptance.get("failure") or not all(self.acceptance.get("checks", {}).get(key) is True for key in required):
            raise RuntimeError("recovery requires new successful genuine Test C evidence; never reuse the failed orphan-output recipients")
        self.a, self.b = (self.acceptance["sessions"][key] for key in ("A", "B"))
        self.nodes = self.manifest["nodes"]
        for name in ("ascend", "gpuplct"):
            if self.acceptance["node_ids"][name] != self.nodes[name]["node_id"]:
                raise RuntimeError("acceptance and deployed Node identities differ")
        token_file = Path(self.manifest["client_token_file"])
        if token_file.stat().st_mode & 0o077:
            raise RuntimeError("operator token must be private")
        self.token = token_file.read_text().strip()
        self.http = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        self.hub_stopped = self.node_stopped = False
        self.evidence = {
            "startedAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "kind": "real three-machine notification recovery and security",
            "mock": False, "sessions": {"A": self.a, "B": self.b},
            "meshBinarySha256": self.manifest.get("binary_sha256"),
            "checks": {}, "passed": False,
        }

    def save(self):
        private_json(self.args.evidence, self.evidence)

    def check(self, name, condition):
        self.evidence["checks"][name] = bool(condition)
        self.save()
        if not condition:
            raise AssertionError(name)
        print("PASS " + name, flush=True)

    def rpc(self, method, params=None, *, authenticate=True):
        headers = {"Content-Type": "application/json"}
        if authenticate:
            headers["Authorization"] = "Bearer " + self.token
        request = urllib.request.Request(
            self.manifest["hub_url"].rstrip("/") + "/v1/rpc",
            data=json.dumps({"id": "recovery-" + uuid.uuid4().hex, "method": method, "params": params or {}}).encode(),
            headers=headers,
        )
        with self.http.open(request, timeout=70) as response:
            result = json.load(response)
        if "error" in result:
            raise RuntimeError(str(result["error"].get("message")))
        return result["result"]

    def native(self, name, method, params):
        return self.rpc("mesh.native", {"node_id": self.nodes[name]["node_id"], "request": {"method": method, "params": params}})

    def read(self, name, session, turns=True):
        return self.native(name, "thread/read", {"threadId": session, "includeTurns": turns})["thread"]

    def idle(self, names=("ascend", "gpuplct")):
        checked = []
        for name in names:
            cursor = None
            while True:
                params = {"limit": 100}
                if cursor:
                    params["cursor"] = cursor
                page = self.native(name, "thread/list", params)
                for thread in page["data"]:
                    status = thread.get("status", {}).get("type")
                    if status not in ("idle", "notLoaded", "systemError"):
                        raise RuntimeError(f"refusing service stop: managed test thread {thread['id']} on {name} is {status}")
                    checked.append({"node": name, "threadId": thread["id"], "nativeStatus": status})
                cursor = page.get("nextCursor")
                if not cursor:
                    break
        return checked

    def wait(self, description, callback, timeout=60):
        deadline = time.monotonic() + timeout
        last = None
        while time.monotonic() < deadline:
            try:
                value = callback()
                if value:
                    return value
            except (OSError, RuntimeError, ValueError) as exc:
                last = str(exc)
            time.sleep(0.5)
        raise TimeoutError(description + "; last observation: " + str(last))

    def node_status(self, name, expected):
        return next((node for node in self.rpc("mesh.list_nodes") if node["node_id"] == self.nodes[name]["node_id"] and node["connection_status"] == expected), None)

    def message(self, message_id):
        path = str(Path(self.manifest["hub"]["state_dir"]) / "hub.sqlite")
        return json.loads(remote("ali", ["python3", "-c", SQL_OBSERVE, path, "hub", message_id]))

    def delivery(self, message_id):
        path = str(Path(self.nodes["gpuplct"]["state_dir"]) / "node.sqlite")
        return json.loads(remote("gpuplct", ["python3", "-c", SQL_OBSERVE, path, "node", message_id]))

    def security(self):
        unauthorized = None
        try:
            self.rpc("mesh.list_nodes", authenticate=False)
        except urllib.error.HTTPError as exc:
            unauthorized = exc.code
        self.check("H_HTTP_unauthenticated_rejected_401", unauthorized == 401)
        forged = False
        try:
            self.rpc("mesh.send_message", {"session_id": self.a, "sender_session_id": self.b,
                "recipient_session_id": self.b, "content": "harmless rejected operator forgery",
                "delivery_mode": "notify", "message_type": "result", "message_id": "rejected-forgery-" + uuid.uuid4().hex})
        except RuntimeError as exc:
            forged = "node credential" in str(exc) or "authenticated" in str(exc)
        self.check("H_operator_cannot_impersonate_Agent_sender", forged)
        denied = False
        try:
            self.native("ascend", "fs/readFile", {"path": str(ROOT / "README.md")})
        except RuntimeError as exc:
            denied = "allowlist" in str(exc)
        self.check("H_native_fs_read_outside_destination_allowlist_rejected", denied)
        mutation = False
        try:
            self.native("gpuplct", "fs/writeFile", {"path": str(Path(self.nodes["gpuplct"]["workspace"]) / ("rejected-write-" + uuid.uuid4().hex)), "contentsBase64": "aGFybWxlc3M="})
        except RuntimeError as exc:
            mutation = "mutations" in str(exc) or "unavailable" in str(exc)
        self.check("H_native_fs_mutation_method_rejected", mutation)

    def sender_message_turn(self, message_id, content):
        arguments = {"recipient_session_id": self.b, "content": content, "message_type": "result", "delivery_mode": "notify", "message_id": message_id}
        prompt = (
            "Authorized harmless Mesh recovery test. The peer Node is deliberately offline. "
            "Call mesh_send_message exactly twice with exactly these SAME arguments (the stable ID intentionally tests idempotency): "
            + json.dumps(arguments, sort_keys=True)
            + ". Use the actual Mesh tool for both calls. Do not simulate results, supply a sender identity, "
            "wait for a reply, use shell/network tools, or create Agents. After both calls finish, reply briefly."
        )
        started = self.native("ascend", "turn/start", {"threadId": self.a, "input": [{"type": "text", "text": prompt}]})
        turn_id = started["turn"]["id"]
        self.evidence["senderTurnId"] = turn_id
        self.save()
        deadline = time.monotonic() + 240
        while time.monotonic() < deadline:
            thread = self.read("ascend", self.a)
            turn = next((item for item in thread.get("turns", []) if item["id"] == turn_id), None)
            if turn and turn["status"] in ("completed", "failed", "interrupted"):
                self.check("G_real_A_sender_turn_completed", turn["status"] == "completed")
                calls = [item for item in turn.get("items", []) if item.get("type") == "dynamicToolCall" and item.get("tool") == "mesh_send_message" and item.get("arguments", {}).get("message_id") == message_id]
                # The native dynamic-tool records prove trusted App Server
                # callbacks, even when the model invokes them via code mode.
                # A natural-language claim or outer code-mode item is inadequate.
                self.evidence["senderNativeDynamicToolCallIds"] = [item.get("id") for item in calls]
                self.check("G_real_A_model_sent_same_stable_ID_twice", len(calls) == 2 and len({item.get("id") for item in calls}) == 2 and all(item.get("arguments") == arguments and item.get("success") is True and item.get("status") == "completed" for item in calls))
                values = [value for item in calls for value in tool_outputs(item) if isinstance(value, dict) and "message" in value]
                self.check("G_tool_results_bind_authentic_A_sender_and_B_recipient", len(values) == 2 and all(value["message"].get("sender_session_id") == self.a and value["message"].get("recipient_session_id") == self.b and value["message"].get("message_id") == message_id and value["message"].get("content") == content for value in values))
                self.check("G_Hub_reports_duplicate_without_second_message", sorted(value.get("duplicate") for value in values) == [False, True])
                return thread
            time.sleep(1)
        raise TimeoutError(f"sender native turn {turn_id} still not proven terminal; reconcile it, do not start another turn")

    def execute(self):
        verify_managed_service("ali", HUB_UNIT)
        verify_managed_service("gpuplct", NODE_UNIT)
        self.evidence["quiescentSessionsBeforeStop"] = self.idle()
        self.check("G_all_managed_native_sessions_idle_or_terminal_before_stop", True)
        nodes_before = self.rpc("mesh.list_nodes")
        before_generations = {node["node_name"]: node["generation"] for node in nodes_before}
        baseline_b = self.read("gpuplct", self.b)
        before_b_hash = history_hash(baseline_b)
        expected_names = {name: self.rpc("mesh.get_agent", {"session_id": session})["name"] for name, session in (("A", self.a), ("B", self.b))}
        self.evidence["B_history_before"] = before_b_hash
        self.security()

        print("recovery: stop only idle project gpuplct Node", flush=True)
        self.node_stopped = True
        service("gpuplct", "stop", NODE_UNIT)
        self.wait("Hub must observe stopped remote Node offline", lambda: self.node_status("gpuplct", "offline"))
        self.check("G_Hub_observes_remote_Node_offline", True)
        message_id = "mesh-recovery-" + uuid.uuid4().hex
        content = "MESH_RECOVERY_NOTIFY_" + uuid.uuid4().hex
        self.evidence["messageId"] = message_id
        a_after_send = self.sender_message_turn(message_id, content)
        snapshot = self.message(message_id)
        self.evidence["HubOfflineRecipientMessage"] = snapshot
        self.check("G_offline_message_durable_one_Hub_row_at_hub_received", snapshot["count"] == 1 and snapshot["rows"][0]["stage"] == "hub_received")
        self.check("G_offline_target_has_not_received_message", self.delivery(message_id)["count"] == 0)

        self.evidence["quiescentAscendBeforeHubStop"] = self.idle(("ascend",))
        print("recovery: stop only testHub; run ordinary local native Codex independently", flush=True)
        self.hub_stopped = True
        service("ali", "stop", HUB_UNIT)
        local_evidence = ROOT / ".mesh/recovery-local-native-evidence.json"
        result = subprocess.run([sys.executable, str(ROOT / "scripts/native-probe.py"), "--codex", self.args.codex,
            "--workspace", str(ROOT / ".mesh/recovery-native-workspace"), "--turn", "--timeout", "120"], capture_output=True, text=True)
        # This child emits metadata only and owns its separate native App Server.
        native_result = json.loads(result.stdout)
        private_json(local_evidence, native_result)
        self.evidence["HubOffLocalNativeEvidence"] = str(local_evidence)
        self.check("G_Hub_off_ordinary_local_native_model_and_tool_still_work", result.returncode == 0 and native_result.get("passed") is True and native_result.get("modelTurnStatus") == "completed")
        print("recovery: restart testHub while gpuplct stays stopped", flush=True)
        service("ali", "start", HUB_UNIT)
        self.wait("ascend must reregister after Hub restart", lambda: self.node_status("ascend", "online"))
        self.hub_stopped = False
        persisted = self.message(message_id)
        self.evidence["HubAfterRestartMessage"] = persisted
        self.check("G_Hub_restart_retains_pending_message_before_target_reconnect", persisted["count"] == 1 and persisted["rows"][0]["stage"] == "hub_received")
        self.check("G_Hub_restart_retains_original_Agent_IDs_and_names", all(self.rpc("mesh.get_agent", {"session_id": session})["name"] == expected_names[name] for name, session in (("A", self.a), ("B", self.b))))
        self.check("G_ascend_native_history_survives_Hub_restart", history_hash(self.read("ascend", self.a)) == history_hash(a_after_send))

        print("recovery: restore gpuplct; observe durable receipt without model wake", flush=True)
        service("gpuplct", "start", NODE_UNIT)
        self.wait("gpuplct must reregister", lambda: self.node_status("gpuplct", "online"))
        self.node_stopped = False
        delivered = self.wait("Hub must receive target Node receipt ACK", lambda: (value if (value := self.message(message_id))["count"] == 1 and value["rows"][0]["stage"] == "node_received" else None))
        self.evidence["HubAfterDeliveryMessage"] = delivered
        local = self.delivery(message_id)
        self.evidence["NodeAfterDelivery"] = local
        self.check("G_receipt_is_node_received_not_Agent_processed", delivered["rows"][0]["stage"] == "node_received")
        self.check("G_one_durable_target_copy_and_no_auto_wake", local["count"] == 1 and local["rows"][0]["turn_id"] is None and local["rows"][0]["wake_counted"] == 0)
        recovered_b = self.read("gpuplct", self.b)
        self.check("G_notify_does_not_start_a_new_target_model_turn", history_hash(recovered_b) == before_b_hash)
        self.check("G_Node_restart_preserves_original_native_ID_and_name", recovered_b["id"] == self.b and recovered_b["name"] == baseline_b["name"])
        after_generations = {node["node_name"]: node["generation"] for node in self.rpc("mesh.list_nodes")}
        self.check("G_both_Nodes_reregister_with_new_connection_generations", all(after_generations[name] > before_generations[name] for name in ("ascend", "gpuplct")))

        # Force a second ordinary inbox replay of the unprocessed notification,
        # with all managed target threads authoritative idle/terminal first.
        self.idle(("gpuplct",))
        self.node_stopped = True
        service("gpuplct", "restart", NODE_UNIT)
        self.wait("gpuplct second registration", lambda: (node if (node := self.node_status("gpuplct", "online")) and node["generation"] > after_generations["gpuplct"] else None))
        self.node_stopped = False
        replayed = self.delivery(message_id)
        self.evidence["NodeAfterSecondInboxReplay"] = replayed
        self.check("G_replayed_inbox_keeps_one_copy_without_model_execution", replayed["count"] == 1 and replayed["rows"][0]["turn_id"] is None and replayed["rows"][0]["wake_counted"] == 0 and history_hash(self.read("gpuplct", self.b)) == before_b_hash)
        self.evidence["passed"] = all(self.evidence["checks"].values())

    def cleanup(self):
        errors = []
        for needed, host, unit in ((self.hub_stopped, "ali", HUB_UNIT), (self.node_stopped, "gpuplct", NODE_UNIT)):
            if needed:
                try:
                    service(host, "start", unit)
                except Exception as exc:
                    errors.append(str(exc))
        if errors:
            self.evidence["cleanupErrors"] = errors
            self.evidence["passed"] = False
        self.evidence["finishedAt"] = datetime.datetime.now(datetime.timezone.utc).isoformat()
        self.save()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", default=str(ROOT / ".mesh/cluster/manifest.json"))
    parser.add_argument("--acceptance", default=str(ROOT / ".mesh/cluster/acceptance-evidence.json"))
    parser.add_argument("--evidence", default=str(ROOT / ".mesh/cluster/recovery-evidence.json"))
    parser.add_argument("--codex", default="codex", help="ordinary installed native CLI for Hub-off local check")
    parser.add_argument("--run", action="store_true", required=True, help="explicitly execute authorized project test service recovery")
    args = parser.parse_args()
    recovery = None
    try:
        recovery = Recovery(args)
        recovery.execute()
    except Exception as exc:
        if recovery:
            recovery.evidence["failure"] = {"type": type(exc).__name__, "message": str(exc)}
        print(type(exc).__name__ + ": " + str(exc), file=sys.stderr)
        return_code = 1
    else:
        return_code = 0
    finally:
        if recovery:
            recovery.cleanup()
            print(json.dumps(recovery.evidence, indent=2, sort_keys=True))
    return return_code if recovery is None or recovery.evidence["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
