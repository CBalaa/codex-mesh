#!/usr/bin/env python3
"""Isolated real Hub + Chromium management acceptance; no Codex sessions/model."""
import argparse
import asyncio
import contextlib
import hashlib
import json
import os
from pathlib import Path
import pty
import secrets
import select
import signal
import socket
import sqlite3
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
import uuid

from websockets.asyncio.client import connect
from websockets.exceptions import ConnectionClosed

ROOT = Path(__file__).resolve().parents[1]
opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def suppress_close(connection):
    class SuppressClose:
        async def __aenter__(self):
            return await connection.__aenter__()
        async def __aexit__(self, exc_type, exc, tb):
            try:
                return await connection.__aexit__(exc_type, exc, tb)
            except ConnectionClosed:
                if exc is not None:
                    raise exc
                return True
    return SuppressClose()


def http(origin, endpoint, token=None, body=None, method=None):
    headers = {}
    data = None
    if token:
        headers["Authorization"] = "Bearer " + token
    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode()
    request = urllib.request.Request(origin + endpoint, data=data, headers=headers, method=method or ("POST" if data else "GET"))
    try:
        with opener.open(request, timeout=10) as response:
            return response.status, json.loads(response.read() or b"{}")
    except urllib.error.HTTPError as error:
        return error.code, {}


def cli(binary, *args):
    return subprocess.check_output([str(binary), *map(str, args)], text=True)


def probe_setup_name(root, origin, entered, expected):
    root.mkdir(mode=0o700)
    environment = os.environ.copy()
    environment["CODEX_MESH_HOME"] = str(root)
    codex_home = root / "codex"; codex_home.mkdir(mode=0o700)
    environment["CODEX_HOME"] = str(codex_home)
    environment.pop("DISPLAY", None)
    environment.pop("WAYLAND_DISPLAY", None)
    module = (ROOT / "npm/lib/onboarding.mjs").as_uri()
    version = json.loads((ROOT / "package.json").read_text())["version"]
    source = f"import {{main}} from {json.dumps(module)}; await main(['setup','--hub',{json.dumps(origin)}],{{version:{json.dumps(version)}}});"
    master, slave = pty.openpty()
    process = subprocess.Popen(["node", "--input-type=module", "-e", source], stdin=slave, stdout=slave, stderr=slave, env=environment, close_fds=True)
    os.close(slave)
    output = ""
    sent = False
    deadline = time.monotonic() + 15
    try:
        while time.monotonic() < deadline:
            ready, _, _ = select.select([master], [], [], 0.1)
            if ready:
                try:
                    output += os.read(master, 4096).decode(errors="replace")
                except OSError:
                    break
            if not sent and "Node display name [" in output:
                os.write(master, (entered + "\n").encode())
                sent = True
            if "Confirmation code:" in output:
                break
            if process.poll() is not None:
                raise RuntimeError("interactive setup exited before authorization")
        if "Confirmation code:" not in output:
            raise TimeoutError("interactive setup name/authorization prompt")
        process.send_signal(signal.SIGINT)
        process.wait(timeout=5)
        saved = json.loads((root / "enrollment.json").read_text())
        return saved["node_name"] == expected
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=5)
        os.close(master)


async def run(args):
    if args.evidence.exists():
        raise FileExistsError("refusing to replace evidence")
    binary = args.binary.resolve()
    result = {"kind": "isolated real Rust Hub and Chromium; fake transport Node, no native Codex/history/model", "checks": {}, "passed": False}
    hub = None
    log = None

    def check(name, value):
        result["checks"][name] = bool(value)
        if not value:
            raise AssertionError(name)

    with tempfile.TemporaryDirectory(prefix="mesh-web-management-") as temporary:
        root = Path(temporary)
        root.chmod(0o700)
        credentials = root / "credentials.json"
        manager_file = root / "manager.token"
        node_file = root / "node.token"
        cli(binary, "credentials", "issue", "--credentials", credentials, "--token-file", manager_file, "--name", "manager", "--role", "client")
        cli(binary, "credentials", "allow-node-enrollment", "--credentials", credentials, "--name", "manager")
        issued = json.loads(cli(binary, "credentials", "issue", "--credentials", credentials, "--token-file", node_file, "--name", "browser-fixture", "--role", "node"))
        node_id = issued["node_id"]
        manager = manager_file.read_text().strip()
        node_token = node_file.read_text().strip()
        with socket.socket() as reservation:
            reservation.bind(("127.0.0.1", 0))
            port = reservation.getsockname()[1]
        origin = f"http://127.0.0.1:{port}"
        log = (root / "hub.log").open("w")
        hub = subprocess.Popen([str(binary), "hub", "--bind", f"127.0.0.1:{port}", "--database", root / "hub.sqlite", "--credentials", credentials, "--public-url", origin], stdout=log, stderr=subprocess.STDOUT)
        try:
            for _ in range(100):
                if hub.poll() is not None:
                    raise RuntimeError("isolated Hub exited")
                try:
                    if http(origin, "/health")[0] == 200:
                        break
                except OSError:
                    pass
                await asyncio.sleep(0.05)
            else:
                raise TimeoutError("isolated Hub readiness")
            activation_name = "activation-with-saved-session"
            activation_token = secrets.token_urlsafe(48)
            status, activation = http(origin, "/v1/enrollment/start", body={
                "node_name": activation_name, "hostname": "activation-host",
                "token_sha256": hashlib.sha256(activation_token.encode()).hexdigest(),
                "claim_sha256": hashlib.sha256(secrets.token_bytes(32)).hexdigest(),
            })
            check("ActivationRequestCreated", status == 200)
            check("InteractiveSetupDefaultsToHostname", await asyncio.to_thread(probe_setup_name, root / "setup-default", origin, "", socket.gethostname()))
            check("InteractiveSetupAcceptsCustomName", await asyncio.to_thread(probe_setup_name, root / "setup-custom", origin, "custom-setup-name", "custom-setup-name"))
            agent_keep = str(uuid.uuid4())
            agent_delete = str(uuid.uuid4())
            agent_name = "delete-me"
            async with suppress_close(connect(f"ws://127.0.0.1:{port}/v1/node", additional_headers={"Authorization": "Bearer " + node_token}, proxy=None)) as websocket:
                check("SocketWithoutHelloDoesNotAdvertiseCredential", http(origin, "/v1/rpc", manager, {"id": "before-hello", "method": "mesh.list_nodes", "params": {}})[1]["result"] == [])
                async def call(request_id, method, params):
                    await websocket.send(json.dumps({"id": request_id, "method": method, "params": params}))
                    response = json.loads(await asyncio.wait_for(websocket.recv(), 5))
                    if response.get("error"):
                        raise RuntimeError(method + " rejected")
                    return response["result"]

                await call("hello", "mesh.hello", {"protocol_version": 1, "node_name": "friendly-setup-name", "hostname": "fixture-host", "home_dir": "/home/fixture"})
                for session_id, name in [(agent_keep, "keep-me"), (agent_delete, agent_name)]:
                    await call(session_id, "mesh.upsert_agent", {"agent": {"session_id": session_id, "name": name, "cwd": "/native/project", "task_status": "idle"}})
                nodes = http(origin, "/v1/rpc", manager, {"id": 1, "method": "mesh.list_nodes", "params": {}})[1]["result"]
                check("HelloOverridesBrowserCredentialLabel", nodes[0]["node_name"] == "friendly-setup-name" and nodes[0]["node_name"] != "browser-fixture")
                leaves = []
                closed = asyncio.Event()

                async def heartbeat():
                    while True:
                        await websocket.send(json.dumps({"method": "mesh.heartbeat", "params": {}}))
                        await asyncio.sleep(5)

                async def serve():
                    try:
                        async for raw in websocket:
                            request = json.loads(raw)
                            if request.get("method") == "node.leave":
                                leaves.append(request["params"]["session_id"])
                                await websocket.send(json.dumps({"id": request["id"], "result": {"membership_status": "left"}}))
                            elif request.get("id") is not None:
                                await websocket.send(json.dumps({"id": request["id"], "error": {"message": "unexpected fixture call"}}))
                    except ConnectionClosed:
                        pass
                    finally:
                        closed.set()

                heartbeat_task = asyncio.create_task(heartbeat())
                serve_task = asyncio.create_task(serve())
                fixture = root / "fixture.json"
                fixture.write_text(json.dumps({"isolated": True, "node_name": "friendly-setup-name", "activation_name": activation_name, "activation_url": activation["verification_uri"], "agent_name": agent_name}))
                fixture.chmod(0o600)
                browser_evidence = root / "browser.json"
                environment = os.environ.copy()
                command = ["node", str(ROOT / "scripts/probe-web-management-browser.mjs"), "--url", origin, "--token-file", str(manager_file), "--fixture", str(fixture), "--evidence", str(browser_evidence)]
                completed = await asyncio.to_thread(subprocess.run, command, cwd=ROOT, env=environment, capture_output=True, text=True, timeout=120)
                if completed.returncode != 0:
                    raise RuntimeError("browser acceptance failed: " + completed.stdout[-2000:] + completed.stderr[-1000:])
                browser_result = json.loads(browser_evidence.read_text())
                check("RealChromiumChecks", browser_result["passed"])
                result["browser_checks"] = browser_result["checks"]
                check("AgentLeaveReachedOwningNode", leaves == [agent_delete])
                await asyncio.wait_for(closed.wait(), 5)
                check("DeletedNodeConnectionClosed", closed.is_set())
                heartbeat_task.cancel()
                with contextlib.suppress(asyncio.CancelledError, ConnectionClosed):
                    await heartbeat_task
                serve_task.cancel()
                with contextlib.suppress(asyncio.CancelledError):
                    await serve_task
            check("DeletedNodeCredentialRejected", http(origin, "/v1/node/check", node_token)[0] == 401)
            status, listed = http(origin, "/v1/rpc", manager, {"id": 2, "method": "mesh.list_nodes", "params": {}})
            check("ManagerCredentialPreserved", status == 200 and listed["result"] == [])
            grants = json.loads(credentials.read_text())["credentials"]
            check("CredentialFileEntryActuallyRemoved", all(entry.get("node_id") != node_id for entry in grants) and any(entry["name"] == "manager" for entry in grants))
            database = sqlite3.connect(root / "hub.sqlite")
            check("HubMetadataActuallyRemoved", database.execute("SELECT count(*) FROM nodes").fetchone()[0] == 0 and database.execute("SELECT count(*) FROM agents").fetchone()[0] == 0)
            check("UnusedBrowserApprovalAuthenticatesWithoutAdvertisingPhantomNode", http(origin, "/v1/node/check", activation_token)[0] == 200 and http(origin, "/v1/rpc", manager, {"id": "unused-browser-grant", "method": "mesh.list_nodes", "params": {}})[1]["result"] == [])
            status, removed = http(origin, "/v1/rpc", manager, {"id": "revoke-unused-browser-grant", "method": "mesh.delete_node", "params": {"node_id": activation["node_id"]}})
            check("HiddenReservationCanStillBeExplicitlyRevoked", status == 200 and removed["result"]["credential_revoked"] and http(origin, "/v1/node/check", activation_token)[0] == 401)
            database.close()
            result["passed"] = all(result["checks"].values())
        except Exception as error:
            result["error"] = str(error)
            log.flush()
            result["hub_log"] = (root / "hub.log").read_text()[-4000:]
            result["hub_exit_code"] = hub.poll()
        finally:
            if hub.poll() is None:
                hub.terminate()
                try:
                    hub.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    hub.kill()
                    hub.wait(timeout=5)
            log.close()
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(result, indent=2) + "\n")
    args.evidence.chmod(0o600)
    print(json.dumps(result, indent=2))
    if not result["passed"]:
        raise RuntimeError("web management acceptance failed")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    asyncio.run(run(args))


if __name__ == "__main__":
    main()
