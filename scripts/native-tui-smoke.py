#!/usr/bin/env python3
"""Exercise the real Codex command center through Mesh and retain terminal evidence.

Requires pyte (`python3 -m pip install -r scripts/requirements-tui.txt`). This
uses terminal keys only to test the actual UI; Agent communication stays on RPC.
The default starts no model turn; --model-turn explicitly runs one harmless
hostname/pwd acceptance turn. Run after other controller tests have finished.
"""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import pty
import select
import shutil
import signal
import struct
import subprocess
import termios
import time
import urllib.request
import uuid

import pyte


ROOT = Path(__file__).resolve().parents[1]


def binary_sha256(command: str) -> str:
    path = shutil.which(command)
    if path is None:
        raise RuntimeError(f"Cannot resolve test executable: {command}")
    digest = hashlib.sha256()
    with open(path, "rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, default=ROOT / ".mesh/cluster/manifest.json")
    parser.add_argument("--mesh", type=Path, default=ROOT / "target/release/codex-mesh")
    parser.add_argument("--codex", default="codex")
    parser.add_argument("--output", type=Path, default=ROOT / ".mesh/native-tui-smoke")
    parser.add_argument("--timeout", type=float, default=30)
    parser.add_argument("--patched", action="store_true", help="Require host-prefixed project labels and F6 local/global filtering")
    parser.add_argument("--open-remote", action="store_true", help="Select an exact remote Session ID and open its native conversation without sending a prompt")
    parser.add_argument("--remote-session", help="Exact joined project test Session ID to select")
    parser.add_argument("--model-turn", action="store_true", help="Send one harmless hostname/pwd prompt through the real native composer and verify its new turn")
    parser.add_argument("--rename", help="Use the actual native /rename command on the selected project test Session")
    parser.add_argument("--mesh-commands", action="store_true", help="Verify no-inference native /mesh and /status read commands")
    parser.add_argument("--shortcut-actions", action="store_true", help="Send one harmless ordinary peer message and create one idle test Agent using /send and /spawn; starts no model turn")
    parser.add_argument("--diff-marker", help="Check /diff opens native pager with this known harmless remote Git fixture marker")
    parser.add_argument("--turn-timeout", type=float, default=240)
    args = parser.parse_args()
    if args.output.with_suffix(".json").exists():
        raise RuntimeError("evidence path already exists; choose a new --output path to preserve prior results")
    if args.shortcut_actions:
        args.mesh_commands = True
    if args.model_turn or args.rename or args.mesh_commands or args.diff_marker:
        args.open_remote = True
    manifest = json.loads(args.manifest.read_text())
    binary_evidence = {
        "codex_sha256": binary_sha256(args.codex),
        "mesh_sha256": binary_sha256(str(args.mesh)),
        "deployed_codex_sha256": manifest.get("native_codex", {}).get("sha256"),
        "deployed_mesh_sha256": manifest.get("binary_sha256"),
    }
    token_path = Path(manifest["client_token_file"])
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    def rpc(method: str, params: dict) -> object:
        request = urllib.request.Request(
            manifest["hub_url"] + "/v1/rpc",
            data=json.dumps({"id": str(uuid.uuid4()), "method": method, "params": params}).encode(),
            headers={"Authorization": "Bearer " + token_path.read_text().strip(), "Content-Type": "application/json"},
        )
        with opener.open(request, timeout=30) as response:
            result = json.load(response)
        if "error" in result:
            raise RuntimeError(result["error"])
        return result["result"]

    agents = rpc("mesh.list_agents", {})
    if isinstance(agents, dict):
        agents = agents.get("agents", agents.get("data", []))
    joined = [agent for agent in agents if agent.get("membership_status") == "joined"]
    local_node = manifest["nodes"]["ascend"]["node_id"]
    remote = [agent for agent in joined if agent.get("node_id") != local_node]
    if not remote or not any(agent.get("node_id") == local_node for agent in joined):
        raise RuntimeError("Need explicitly joined project test Agents on ascend and a remote Node")
    selected = next((agent for agent in remote if agent["session_id"] == args.remote_session), None) if args.remote_session else max(remote, key=lambda agent: agent.get("updated_at", 0))
    if not selected:
        raise RuntimeError("Requested Session ID is not an explicitly joined remote Agent")

    def read_selected() -> dict:
        return rpc("mesh.native", {"node_id": selected["node_id"], "request": {
            "method": "thread/read", "params": {"threadId": selected["session_id"], "includeTurns": True}
        }})["thread"]

    before_thread = read_selected() if args.model_turn or args.rename or args.mesh_commands or args.diff_marker else None
    before_ids = {turn["id"] for turn in before_thread.get("turns", [])} if before_thread else set()
    shortcut_recipient = next((agent for agent in joined if agent.get("node_id") == local_node), None)
    shortcut_marker = "MESH_TUI_SHORTCUT_" + uuid.uuid4().hex[:12]
    shortcut_agent_name = "Mesh shortcut " + uuid.uuid4().hex[:12]
    shortcut_agent_id = None
    shortcut_recipient_before_ids = set()
    if args.shortcut_actions:
        if not shortcut_recipient:
            raise RuntimeError("Need an explicitly joined local test recipient for /send")
        recipient_thread = rpc("mesh.native", {"node_id": local_node, "request": {
            "method": "thread/read", "params": {"threadId": shortcut_recipient["session_id"], "includeTurns": True}
        }})["thread"]
        shortcut_recipient_before_ids = {turn["id"] for turn in recipient_thread.get("turns", [])}
    if args.rename and before_thread.get("name") == args.rename:
        raise RuntimeError("Choose a different test name so /rename proves a real native name change")

    args.output.parent.mkdir(parents=True, exist_ok=True)
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 44, 180, 0, 0))
    screen = pyte.Screen(180, 44)
    stream = pyte.Stream(screen)
    raw = bytearray()
    snapshots: list[tuple[str, str]] = []
    env = os.environ.copy()
    env["TERM"] = "xterm-256color"
    command = [str(args.mesh), "tui", "--hub", manifest["hub_url"], "--token-file", str(token_path),
               "--node", local_node, "--codex", args.codex, "--", "--no-alt-screen", "agents"]

    def controlling_terminal() -> None:
        os.setsid()
        fcntl.ioctl(slave, termios.TIOCSCTTY, 0)

    process = subprocess.Popen(command, stdin=slave, stdout=slave, stderr=slave, env=env,
                               close_fds=True, preexec_fn=controlling_terminal)
    os.close(slave)

    def drain(duration: float) -> str:
        deadline = time.monotonic() + duration
        while time.monotonic() < deadline:
            ready, _, _ = select.select([master], [], [], min(0.2, max(0, deadline - time.monotonic())))
            if not ready:
                if process.poll() is not None:
                    break
                continue
            try:
                data = os.read(master, 65536)
            except OSError:
                break
            if not data:
                break
            raw.extend(data)
            stream.feed(data.decode("utf-8", errors="replace"))
            # Answer terminal queries. Never manufacture application output.
            for query, reply in [
                (b"\x1b[6n", b"\x1b[1;1R"),
                (b"\x1b[c", b"\x1b[?1;2c"),
                (b"\x1b]10;?", b"\x1b]10;rgb:ffff/ffff/ffff\x1b\\"),
                (b"\x1b]11;?", b"\x1b]11;rgb:0000/0000/0000\x1b\\"),
            ]:
                if query in data:
                    os.write(master, reply)
        return "\n".join(line.rstrip() for line in screen.display)

    checks: dict[str, bool] = {}
    nonce = "mesh_native_tui_" + uuid.uuid4().hex
    model_started = False
    model_active = False
    verification_error = None

    def submit_text(text: str) -> None:
        os.write(master, b"\x1b[200~" + text.encode() + b"\x1b[201~")
        drain(0.7)
        os.write(master, b"\r")

    try:
        deadline = time.monotonic() + args.timeout
        rendered = ""
        while time.monotonic() < deadline and process.poll() is None:
            rendered = drain(1)
            if "Agent command center" in rendered and any(agent.get("name", "") in rendered for agent in remote if agent.get("name")):
                break
        snapshots.append(("global", rendered))
        checks["native_command_center"] = "Agent command center" in rendered
        checks["remote_task_visible"] = any(agent.get("name", "") in rendered for agent in remote if agent.get("name"))
        checks["local_task_visible"] = any(agent.get("name", "") in rendered for agent in joined if agent.get("node_id") == local_node and agent.get("name"))
        if args.patched:
            checks["remote_project_prefix"] = any(str(agent.get("node_name")) + ":" in rendered for agent in remote)
            left_groups = "\n".join(line[:138] for line in screen.display)
            checks["remote_project_group_prefix"] = any(str(agent.get("node_name")) + ":" in left_groups for agent in remote)
            os.write(master, b"\x1b[17~")  # F6: native Mesh local/global view toggle.
            local_screen = drain(2)
            snapshots.append(("local", local_screen))
            checks["local_toggle"] = "Local [F6]" in local_screen
            checks["local_hides_remote_tasks"] = all(agent.get("name", "") not in local_screen for agent in remote if agent.get("name"))
            os.write(master, b"\x1b[17~")
            global_screen = drain(2)
            snapshots.append(("global-restored", global_screen))
            checks["global_toggle"] = "Global [F6]" in global_screen
        if args.open_remote:
            remote_id = selected["session_id"]
            os.write(master, b"/")
            drain(0.5)
            os.write(master, b"\x1b[200~" + remote_id.encode() + b"\x1b[201~")
            selected_screen = drain(3)
            snapshots.append(("remote-details", selected_screen))
            details = "\n".join(line[140:] for line in screen.display)
            checks["selected_remote_session_id"] = remote_id in details
            if args.patched:
                checks["remote_details_project_prefix"] = str(selected.get("node_name")) + ":" in details
            os.write(master, b"\r")
            opened = drain(10)
            snapshots.append(("remote-conversation", opened))
            checks["native_remote_conversation"] = "Agent command center" not in opened and "›" in opened
            if args.mesh_commands and checks["native_remote_conversation"]:
                for name, slash, expected in [
                    ("nodes", "/mesh nodes", ["ascend · online", "gpuplct · online"]),
                    ("agents", "/mesh agents", [selected["session_id"]]),
                    ("whoami", "/mesh whoami", ["Session: " + selected["session_id"], "Node: " + selected["node_name"]]),
                    ("inbox", "/mesh inbox", ["Your Mesh inbox is empty.", "From "]),
                    ("status", "/status", ["Mesh:", "nodes online"]),
                    ("send_validation", "/send", ["/send <session ID or unique name> <message>"]),
                    ("spawn_validation", "/spawn", ["/spawn <node> <absolute directory> <name>"]),
                ]:
                    submit_text(slash)
                    captured = drain(3)
                    snapshots.append(("slash-" + name, captured))
                    checks["native_slash_" + name] = (any if name == "inbox" else all)(part in captured for part in expected)
            if args.diff_marker and checks["native_remote_conversation"]:
                submit_text("/diff")
                diff = drain(5)
                snapshots.append(("remote-diff", diff))
                checks["native_remote_diff_pager_contains_fixture"] = "D I F F" in diff and args.diff_marker in diff
                os.write(master, b"q")  # Native diff pager explicitly advertises q to close.
                closed_diff = drain(2)
                snapshots.append(("remote-diff-closed", closed_diff))
                checks["native_remote_diff_pager_closed_to_composer"] = "D I F F" not in closed_diff and "›" in closed_diff
                if not checks["native_remote_diff_pager_closed_to_composer"]:
                    raise RuntimeError("Native diff pager did not close; refusing to send further composer input")
            if args.shortcut_actions and checks["native_remote_conversation"]:
                submit_text("/send " + shortcut_recipient["session_id"] + " " + shortcut_marker)
                sent = drain(4)
                snapshots.append(("shortcut-send", sent))
                checks["native_slash_send_accepted"] = "Message accepted by Mesh:" in sent
                # Quote using JSON's string format: these controlled test paths
                # have no shell evaluation, and the native parser uses shlex.
                spawn = "/spawn " + " ".join(json.dumps(value) for value in (
                    selected["node_id"], selected["cwd"], shortcut_agent_name
                ))
                submit_text(spawn)
                spawned = drain(5)
                snapshots.append(("shortcut-spawn", spawned))
                checks["native_slash_spawn_accepted"] = "Created Mesh agent" in spawned
            if args.model_turn and checks["native_remote_conversation"]:
                prompt = ("Harmless native TUI Mesh acceptance. Run exactly hostname; pwd once with exec_command, "
                          "then reply with " + nonce + " and the hostname and working directory. "
                          "Do not inspect files, modify files, create agents, or request extra permissions.")
                submit_text(prompt)
                model_started = model_active = True
                print("Submitted one harmless prompt through the real native composer", flush=True)
                deadline = time.monotonic() + args.turn_timeout
                previous = ""
                while time.monotonic() < deadline and process.poll() is None:
                    rendered = drain(5)
                    snapshots.append(("model-latest", rendered))
                    # This is only an observation heuristic. Structured native history below
                    # must independently prove a newly completed turn, command and nonce.
                    if rendered.count(nonce) >= 2 and rendered != previous:
                        tail = rendered.rsplit(nonce, 1)[-1]
                        if "Worked for" in tail and "for agents" in tail:
                            model_active = False
                            break
                    previous = rendered
                    print("Observing the original native model turn; no resend", flush=True)
                snapshots.append(("model-final", rendered))
            if args.rename and not model_active:
                submit_text("/rename " + args.rename)
                snapshots.append(("renamed", drain(3)))
    finally:
        if process.poll() is None and not model_active:
            os.write(master, b"\x03")
            drain(1)
        if process.poll() is None and not model_active:
            os.write(master, b"\x03")
            drain(1)
        if process.poll() is None:
            os.killpg(process.pid, signal.SIGTERM)
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait(timeout=5)
        os.close(master)
        args.output.with_suffix(".ansi").write_bytes(raw)
        for label, captured in snapshots:
            args.output.with_name(args.output.name + "-" + label).with_suffix(".txt").write_text(captured + "\n")
        if model_started or args.rename or args.mesh_commands or args.diff_marker:
            try:
                deadline = time.monotonic() + 15
                while True:
                    try:
                        thread = read_selected()
                        break
                    except RuntimeError as error:
                        if "attached controller" not in str(error) or time.monotonic() >= deadline:
                            raise
                        time.sleep(0.3)
                if model_started:
                    new_turns = [turn for turn in thread.get("turns", []) if turn["id"] not in before_ids]
                    completed = [turn for turn in new_turns if turn.get("status") == "completed"]
                    messages = [item.get("text", "") for turn in completed for item in turn.get("items", []) if item.get("type") == "agentMessage"]
                    commands = [item for turn in completed for item in turn.get("items", []) if item.get("type") == "commandExecution"]
                    checks["one_new_native_model_turn"] = len(new_turns) == 1 and len(completed) == 1
                    checks["new_model_reply_contains_nonce"] = any(nonce in message for message in messages)
                    checks["new_native_command_hostname_pwd"] = any("hostname" in item.get("command", "") and "pwd" in item.get("command", "") for item in commands)
                    checks["command_ran_on_remote_host"] = any("plct-gpu" in item.get("aggregatedOutput", "") and selected["cwd"] in item.get("aggregatedOutput", "") for item in commands)
                    checks["new_native_tool_row_visible"] = "Ran " in rendered and "plct-gpu" in rendered
                if args.rename:
                    checks["native_rename_persisted"] = thread.get("name") == args.rename
                    roster = rpc("mesh.list_agents", {})
                    if isinstance(roster, dict):
                        roster = roster.get("agents", roster.get("data", []))
                    checks["native_rename_synced_to_hub"] = any(agent["session_id"] == selected["session_id"] and agent.get("name") == args.rename for agent in roster)
                if not model_started and (args.mesh_commands or args.diff_marker):
                    checks["native_slash_reads_did_not_start_model_turn"] = {turn["id"] for turn in thread.get("turns", [])} == before_ids
                if args.shortcut_actions:
                    roster = rpc("mesh.list_agents", {})
                    if isinstance(roster, dict):
                        roster = roster.get("agents", roster.get("data", []))
                    created = [agent for agent in roster if agent.get("name") == shortcut_agent_name]
                    checks["shortcut_spawn_created_one_joined_native_peer"] = (
                        len(created) == 1 and created[0].get("node_id") == selected["node_id"]
                        and created[0].get("created_by") == selected["session_id"]
                        and created[0].get("cwd") == selected["cwd"]
                        and created[0].get("membership_status") == "joined"
                    )
                    if len(created) == 1:
                        shortcut_agent_id = created[0]["session_id"]
                        child = rpc("mesh.native", {"node_id": selected["node_id"], "request": {
                            "method": "thread/read", "params": {"threadId": shortcut_agent_id, "includeTurns": True}
                        }})["thread"]
                        checks["shortcut_spawn_has_distinct_native_id_and_no_turns"] = (
                            child["id"] == shortcut_agent_id and shortcut_agent_id not in {agent["session_id"] for agent in joined}
                            and not child.get("turns", [])
                        )
                    inbox = rpc("mesh.native", {"node_id": local_node, "request": {
                        "method": "mesh/control", "params": {"threadId": shortcut_recipient["session_id"],
                            "operation": "mesh_get_messages", "arguments": {}}
                    }})["result"]
                    entries = inbox if isinstance(inbox, list) else inbox.get("messages", [])
                    messages = [entry.get("message", {}) for entry in entries
                                if entry.get("message", {}).get("content") == shortcut_marker]
                    checks["shortcut_send_delivered_one_attributed_ordinary_message"] = (
                        len(messages) == 1 and messages[0].get("sender_session_id") == selected["session_id"]
                        and messages[0].get("recipient_session_id") == shortcut_recipient["session_id"]
                        and messages[0].get("message_type") == "message"
                    )
                    recipient = rpc("mesh.native", {"node_id": local_node, "request": {
                        "method": "thread/read", "params": {"threadId": shortcut_recipient["session_id"], "includeTurns": True}
                    }})["thread"]
                    checks["shortcut_send_did_not_wake_recipient"] = (
                        {turn["id"] for turn in recipient.get("turns", [])} == shortcut_recipient_before_ids
                    )
            except Exception as error:
                verification_error = str(error)
                checks["native_model_or_rename_verified"] = False
        summary = {"codex": args.codex, "mesh": str(args.mesh), "patched": args.patched,
                   **binary_evidence,
                   "checks": checks, "exit_code": process.returncode, "captured_bytes": len(raw),
                   "session_id": selected["session_id"], "model_turn_started": model_started,
                   "model_turn_observation_pending": model_active, "nonce": nonce if model_started else None,
                   "shortcut_actions": args.shortcut_actions, "shortcut_agent_id": shortcut_agent_id,
                   "shortcut_recipient_id": shortcut_recipient["session_id"] if args.shortcut_actions else None,
                   "rename": args.rename, "verification_error": verification_error}
        args.output.with_suffix(".json").write_text(json.dumps(summary, indent=2) + "\n")
        print(json.dumps(summary, indent=2))
    if not checks or not all(checks.values()):
        raise SystemExit("Native TUI smoke did not meet all requested checks; inspect saved real terminal evidence")


if __name__ == "__main__":
    main()
