#!/usr/bin/env python3
"""Real Codex tests over the deployed Mesh. Never uses a simulated Agent.

Run after deploy-test-cluster.py. Only creates/reads project-owned test threads.
Evidence contains IDs, checks, hashes and tool names, not credentials/history.
"""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import time
import urllib.error
import urllib.request
import uuid


class Cluster:
    def __init__(self, root, hub):
        self.root = root
        self.hub = hub.rstrip("/")
        self.http = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        self.token = (root / "client.token").read_text().strip()
        self.manifest = json.loads((root / "manifest.json").read_text())
        self.evidence = {"started_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
                         "kind": "real-three-machine-native-Codex", "checks": {}, "sessions": {}}

    def rpc(self, method, params=None):
        body = json.dumps({"id": str(uuid.uuid4()), "method": method, "params": params or {}}).encode()
        req = urllib.request.Request(self.hub + "/v1/rpc", body,
                                     {"Authorization": "Bearer " + self.token, "Content-Type": "application/json"})
        with self.http.open(req, timeout=75) as response:
            result = json.load(response)
        if "error" in result:
            raise RuntimeError(f"{method}: {result['error']['message']}")
        return result["result"]

    def native(self, node, method, params):
        return self.rpc("mesh.native", {"node_id": node, "request": {"method": method, "params": params}})

    def read(self, node, session):
        return self.native(node, "thread/read", {"threadId": session, "includeTurns": True})["thread"]

    def turn(self, node, session, prompt, timeout=240):
        started = self.native(node, "turn/start", {"threadId": session,
                                                   "input": [{"type": "text", "text": prompt}]})
        turn_id = started["turn"]["id"]
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            thread = self.read(node, session)
            for turn in thread.get("turns", []):
                if turn.get("id") == turn_id and turn.get("status") in ("completed", "failed", "interrupted"):
                    if turn["status"] != "completed":
                        raise RuntimeError(f"native turn terminal state {turn['status']}: {turn.get('error')}")
                    return turn
            time.sleep(2)
        raise TimeoutError(f"native turn still nonterminal: {turn_id}; inspect it, do not automatically restart")

    def check(self, name, condition):
        self.evidence["checks"][name] = bool(condition)
        self.save()
        if not condition:
            raise AssertionError(name)
        print("PASS " + name, flush=True)

    def save(self):
        path = self.root / "acceptance-evidence.json"
        path.write_text(json.dumps(self.evidence, indent=2) + "\n")
        os.chmod(path, 0o600)


def text_of(turn):
    return "\n".join(i.get("text", "") for i in turn.get("items", []) if i.get("type") == "agentMessage")


def history_hash(thread):
    return hashlib.sha256(json.dumps(thread.get("turns", []), sort_keys=True).encode()).hexdigest()


def tool_calls(thread, name=None):
    return [item for turn in thread.get("turns", []) for item in turn.get("items", [])
            if item.get("type") == "dynamicToolCall" and (name is None or item.get("tool") == name)]


def outputs(item):
    values = []
    for content in item.get("contentItems", []):
        if content.get("type") == "inputText":
            try:
                values.append(json.loads(content["text"]))
            except (ValueError, KeyError):
                pass
    return values


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", type=Path, default=Path(".mesh/cluster"))
    parser.add_argument("--hub", default="http://127.0.0.1:19010")
    parser.add_argument("--transport-only", action="store_true")
    args = parser.parse_args()
    cluster = Cluster(args.state, args.hub)
    nonce = uuid.uuid4().hex[:12]
    try:
        nodes = cluster.rpc("mesh.list_nodes")
        by_name = {node["node_name"]: node for node in nodes}
        cluster.check("A_two_real_nodes_online", all(by_name.get(n, {}).get("connection_status") == "online" for n in ["ascend", "gpuplct"]))
        cluster.evidence["node_ids"] = {n: by_name[n]["node_id"] for n in ["ascend", "gpuplct"]}
        if args.transport_only:
            return
        # Explicit directories come from our deployment manifest, never private sessions.
        hosts = cluster.manifest["nodes"]
        if isinstance(hosts, list):
            hosts = {n["node_name"]: n for n in hosts}
        local_cwd = hosts["ascend"]["workspace"]
        remote_cwd = hosts["gpuplct"]["workspace"]
        first = cluster.native("ascend", "thread/start", {"cwd": local_cwd, "model": "gpt-6.1-sol",
                    "sandbox": "read-only", "approvalPolicy": "on-request", "config": {"model_reasoning_effort": "low"}})
        a = first["thread"]["id"]
        cluster.evidence["sessions"]["A"] = a
        cluster.save()
        cluster.native("ascend", "thread/name/set", {"threadId": a, "name": "Mesh A " + nonce})
        cluster.turn("ascend", a, "Reply exactly: MESH_HISTORY_" + nonce)
        before = cluster.read("ascend", a)
        cluster.rpc("mesh.join_agent", {"node_id": "ascend", "session_id": a})
        after = cluster.read("ascend", a)
        cluster.check("B_existing_native_id_history_name_cwd_preserved",
                      before["id"] == after["id"] == a and history_hash(before) == history_hash(after)
                      and before["name"] == after["name"] and before["cwd"] == after["cwd"])
        cluster.evidence["existing_history_sha256"] = history_hash(after)
        create = {"node_id": "gpuplct", "cwd": remote_cwd, "name": "Mesh B " + nonce,
                  "request_id": "acceptance-B-" + nonce, "model": "gpt-6.1-sol", "reasoning_effort": "low"}
        second = cluster.rpc("mesh.create_agent", create)
        b = second["session_id"]
        cluster.evidence["sessions"]["B"] = b
        duplicate = cluster.rpc("mesh.create_agent", create)
        cluster.check("D_operator_remote_create_idempotent_native_id", duplicate["session_id"] == b)
        agents = cluster.rpc("mesh.list_agents")["agents"]
        cluster.check("B_remote_session_discoverable", all(any(item["session_id"] == session for item in agents) for session in [a, b]))
        prompt = (
            "This is an authorized harmless Mesh integration test. Use mesh_list_agents to find the peer named "
            f"'Mesh B {nonce}'. Then use mesh_send_message to send that peer an enqueue request. "
            "The task content must ask it to compute 19 * 23, then use mesh_send_message to send a result back to "
            f"your native session {a}, with delivery_mode notify and message_type result, including nonce {nonce}. "
            "After sending, use mesh_wait (repeat if needed) or mesh_get_messages to read the real reply. "
            f"Finish by reporting the result and nonce {nonce}. Do not simulate a tool result or use shell networking."
        )
        turn = cluster.turn("ascend", a, prompt, timeout=300)
        final = text_of(turn)
        b_thread = cluster.read("gpuplct", b)
        a_thread = cluster.read("ascend", a)
        tool_names = [item.get("tool") for thread in [a_thread, b_thread] for item in tool_calls(thread)]
        cluster.evidence["observed_native_tool_names"] = tool_names
        cluster.check("C_both_real_agents_used_mesh_tools", "mesh_list_agents" in tool_names and tool_names.count("mesh_send_message") >= 2)
        actual_results = [value["message"] for item in tool_calls(b_thread, "mesh_send_message")
                          for value in outputs(item) if isinstance(value, dict) and "message" in value
                          and value["message"].get("sender_session_id") == b
                          and value["message"].get("recipient_session_id") == a
                          and value["message"].get("message_type") == "result"
                          and nonce in str(value["message"].get("content", ""))]
        cluster.check("C_B_model_sent_authentic_result_envelope", len(actual_results) >= 1)
        result_ids = {message["message_id"] for message in actual_results}
        consumed = []
        for item in tool_calls(a_thread):
            if item.get("tool") not in ("mesh_wait", "mesh_get_messages"):
                continue
            for value in outputs(item):
                entries = value if isinstance(value, list) else value.get("messages", []) if isinstance(value, dict) else []
                consumed.extend(entry.get("message", {}) for entry in entries if isinstance(entry, dict))
        cluster.check("C_A_model_consumed_same_authentic_B_result",
                      any(message.get("message_id") in result_ids for message in consumed))
        cluster.check("C_real_agent_A_understood_B_result", "437" in final and nonce in final)
        cluster.evidence["verified_result_message_ids"] = sorted(result_ids)
        cluster.check("C_remote_agent_received_attributed_tool_output", any(
            item.get("type") == "dynamicToolCall" and item.get("tool") == "mesh_send_message"
            for turn in b_thread.get("turns", []) for item in turn.get("items", [])))
        # A real peer creates C and repeats the identical idempotency request.
        child_nonce = "child_" + nonce
        child_task = (f"Authorized harmless peer test: use mesh_send_message to send a result to native session {a}, "
                      f"delivery_mode notify, message_type result, content CHILD_READY_{child_nonce}. Do not spawn another Agent.")
        create_params = {"node_id": "gpuplct", "cwd": remote_cwd, "name": "Mesh C " + nonce,
                         "request_id": "model-C-" + nonce, "initial_task": child_task,
                         "model": "gpt-6.1-sol", "reasoning_effort": "low"}
        creation_prompt = (
            "Authorized Mesh remote creation acceptance. Use mesh_create_agent with exactly these JSON arguments: "
            + json.dumps(create_params) + ". Repeat the EXACT same tool request once with the SAME request_id and parameters. "
            "Verify the returned native IDs match. Then use mesh_wait/get_messages until the child sends its CHILD_READY result. "
            "Report the actual child native ID and the received marker. Use real tools only."
        )
        child_turn = cluster.turn("ascend", a, creation_prompt, timeout=300)
        a_after_child = cluster.read("ascend", a)
        created = [value for item in tool_calls(a_after_child, "mesh_create_agent") for value in outputs(item)
                   if isinstance(value, dict) and value.get("agent", {}).get("name") == "Mesh C " + nonce]
        cluster.check("D_A_model_created_real_remote_C_and_replayed_same_id",
                      len(created) >= 2 and len({value["session_id"] for value in created}) == 1)
        child = created[0]["session_id"]
        cluster.evidence["sessions"]["C"] = child
        cluster.save()
        child_thread = cluster.read("gpuplct", child)
        child_results = [value["message"] for item in tool_calls(child_thread, "mesh_send_message")
                         for value in outputs(item) if isinstance(value, dict) and isinstance(value.get("message"), dict)
                         and value["message"].get("sender_session_id") == child
                         and value["message"].get("recipient_session_id") == a
                         and "CHILD_READY_" + child_nonce in str(value["message"].get("content", ""))]
        cluster.check("D_C_model_sent_authentic_followup_to_A", len(child_results) >= 1)
        cluster.check("D_A_understood_C_followup", "CHILD_READY_" + child_nonce in text_of(child_turn))
        cluster.check("D_C_uses_target_directory_and_native_identity",
                      child_thread["id"] == child and child_thread["cwd"] == remote_cwd
                      and created[0]["agent"]["created_by"] == a)
        # Cross-Agent rename must change the native name, with no operator impersonation.
        peer_name = "Mesh B peer renamed " + nonce
        cluster.turn("ascend", a, "Use mesh_rename_agent to rename native peer " + b + " to exactly "
                     + json.dumps(peer_name) + ". Report only the tool's real result.")
        cluster.check("E_A_model_rename_changes_B_native_task_name", cluster.read("gpuplct", b)["name"] == peer_name)
        # Native and Mesh renames must update the same authoritative native name.
        cluster.native("ascend", "thread/name/set", {"threadId": a, "name": "Mesh renamed local " + nonce})
        time.sleep(2)
        cluster.check("E_native_name_syncs_to_Hub", cluster.rpc("mesh.get_agent", {"session_id": a})["name"] == "Mesh renamed local " + nonce)
        renamed = "Mesh renamed remote " + nonce
        cluster.rpc("mesh.rename_agent", {"target_session_id": b, "name": renamed})
        cluster.check("E_Mesh_rename_changes_native_task_name", cluster.read("gpuplct", b)["name"] == renamed)
        # Denial must be real: no creation in a non-allowlisted directory.
        rejected = False
        try:
            cluster.rpc("mesh.create_agent", {"node_id": "gpuplct", "cwd": "/tmp", "name": "denied", "request_id": "denied-" + nonce})
        except RuntimeError as exc:
            rejected = "allowlist" in str(exc)
        cluster.check("H_destination_rejects_directory_outside_allowlist", rejected)
    except BaseException as exc:
        cluster.evidence["failure"] = {"type": type(exc).__name__, "message": str(exc)}
        raise
    finally:
        cluster.evidence["finished_at"] = datetime.datetime.now(datetime.timezone.utc).isoformat()
        cluster.save()


if __name__ == "__main__":
    main()
