#!/usr/bin/env python3
"""Migrate a real 0.5.1 Hub database/credentials into the current multi-account schema."""
import argparse
import asyncio
import hashlib
import json
import os
from pathlib import Path
import secrets
import socket
import sqlite3
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
import uuid

from websockets.asyncio.client import connect


async def run(args):
    old = args.old_binary.resolve()
    new = args.new_binary.resolve()
    result = {"kind": "real 0.5.1 artifacts migrated to current Hub; synthetic transport only", "checks": {}, "passed": False}
    if subprocess.check_output([old, "--version"], text=True).strip() != "codex-mesh 0.5.1":
        raise RuntimeError("old binary must be codex-mesh 0.5.1")
    expected = "codex-mesh " + json.loads((Path(__file__).resolve().parents[1] / "package.json").read_text())["version"]
    if subprocess.check_output([new, "--version"], text=True).strip() != expected:
        raise RuntimeError("new binary version mismatch")
    hub = None

    def check(name, value):
        result["checks"][name] = bool(value)
        print(("PASS " if value else "FAIL ") + name, flush=True)
        if not value:
            raise AssertionError(name)

    with tempfile.TemporaryDirectory(prefix="mesh-account-migration-") as temporary:
        root = Path(temporary)
        root.chmod(0o700)
        credentials = root / "credentials.json"
        manager_file = root / "manager.token"
        node_file = root / "node.token"
        subprocess.run([old, "credentials", "issue", "--credentials", credentials, "--token-file", manager_file, "--name", "manager", "--role", "client"], check=True, capture_output=True)
        subprocess.run([old, "credentials", "allow-node-enrollment", "--credentials", credentials, "--name", "manager"], check=True, capture_output=True)
        issued = json.loads(subprocess.check_output([old, "credentials", "issue", "--credentials", credentials, "--token-file", node_file, "--name", "legacy-node", "--role", "node"], text=True))
        node_id = issued["node_id"]
        manager = manager_file.read_text().strip()
        node_token = node_file.read_text().strip()
        with socket.socket() as reservation:
            reservation.bind(("127.0.0.1", 0))
            port = reservation.getsockname()[1]
        origin = f"http://127.0.0.1:{port}"
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

        def http(endpoint, body=None, token=None, cookie=None, method=None):
            headers = {}
            data = None
            if token:
                headers["Authorization"] = "Bearer " + token
            if cookie:
                headers["Cookie"] = cookie
            if body is not None:
                headers["Content-Type"] = "application/json"
                data = json.dumps(body).encode()
            request = urllib.request.Request(origin + endpoint, data=data, headers=headers, method=method or ("POST" if data is not None else "GET"))
            try:
                response = opener.open(request, timeout=10)
            except urllib.error.HTTPError as error:
                response = error
            with response:
                raw = response.read()
                try:
                    value = json.loads(raw or b"{}")
                except ValueError:
                    value = {}
                return response.status, value, response.headers.get("Set-Cookie")

        def start(binary):
            process = subprocess.Popen([binary, "hub", "--bind", f"127.0.0.1:{port}", "--database", root / "hub.sqlite", "--credentials", credentials, "--public-url", origin], stdout=(root / "hub.log").open("ab"), stderr=subprocess.STDOUT)
            for _ in range(100):
                if process.poll() is not None:
                    raise RuntimeError("Hub exited")
                try:
                    if http("/health")[0] == 200:
                        return process
                except OSError:
                    pass
                time.sleep(0.05)
            process.terminate()
            process.wait(timeout=5)
            raise TimeoutError("Hub readiness")

        def stop(process):
            if process is not None and process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=5)

        async def call(websocket, request_id, method, params):
            await websocket.send(json.dumps({"id": request_id, "method": method, "params": params}))
            while True:
                response = json.loads(await asyncio.wait_for(websocket.recv(), 5))
                if response.get("id") == request_id:
                    if "error" in response:
                        raise RuntimeError(response["error"])
                    return response["result"]

        agent = str(uuid.uuid4())
        created = str(uuid.uuid4())
        node_secret = secrets.token_hex(32)
        claim = secrets.token_hex(32)
        enrollment = None
        try:
            hub = start(old)
            async with connect(f"ws://127.0.0.1:{port}/v1/node", additional_headers={"Authorization": "Bearer " + node_token}, proxy=None) as websocket:
                await call(websocket, "hello", "mesh.hello", {"protocol_version": 1, "node_name": "legacy-node", "hostname": "legacy-host"})
                await call(websocket, "agent", "mesh.upsert_agent", {"agent": {"session_id": agent, "name": "legacy-agent", "cwd": "/legacy", "task_status": "idle"}})
                await call(websocket, "message", "mesh.send_message", {"session_id": agent, "recipient_session_id": agent, "message_id": "legacy-message", "content": "preserved-message", "delivery_mode": "notify"})

                async def answer_create():
                    async for raw in websocket:
                        request = json.loads(raw)
                        if request.get("method") == "node.create":
                            await websocket.send(json.dumps({"id": request["id"], "result": {"session_id": created, "native_thread": {"id": created}}}))
                server = asyncio.create_task(answer_create())
                status, response, _ = await asyncio.to_thread(http, "/v1/rpc", {"id": "create", "method": "mesh.create_agent", "params": {"node_id": node_id, "request_id": "legacy-create", "cwd": "/legacy", "name": "created"}}, manager)
                server.cancel()
                check("OldCreateRequestRecorded", status == 200 and "error" not in response)
            status, enrollment, _ = await asyncio.to_thread(http, "/v1/enrollment/start", {"node_name": "legacy-browser", "hostname": "legacy-browser-host", "token_sha256": hashlib.sha256(node_secret.encode()).hexdigest(), "claim_sha256": hashlib.sha256(claim.encode()).hexdigest()})
            check("OldEnrollmentCreated", status == 200)
            endpoint = "/v1/enrollment/" + enrollment["request_id"]
            status, _, _ = await asyncio.to_thread(http, endpoint + "/decision", {"decision": "approve", "user_code": enrollment["user_code"]}, manager)
            check("OldEnrollmentApproved", status == 200)
            await asyncio.to_thread(http, endpoint + "/complete", {}, claim)
            stop(hub)
            hub = None
            hub = start(new)
            check("NewVersionAfterMigration", http("/health")[1]["version"] == expected.split(" ", 1)[1])
            check("LegacyNodeTokenAccepted", (await asyncio.to_thread(http, "/v1/node/check", token=node_token))[0] == 200)
            check("LegacyBrowserTokenAccepted", (await asyncio.to_thread(http, "/v1/node/check", token=node_secret))[0] == 200)
            status, _, cookie = await asyncio.to_thread(http, "/v1/web/session", None, manager, None, "POST")
            check("LegacyManagerCookie", status == 200 and cookie)
            cookie = cookie.split(";", 1)[0]
            status, listed, _ = await asyncio.to_thread(http, "/v1/rpc", {"id": "list", "method": "mesh.list_agents", "params": {"include_left": True}}, manager)
            check("LegacyAgentVisible", status == 200 and [row["session_id"] for row in listed["result"]["agents"]] == [agent])
            async with connect(f"ws://127.0.0.1:{port}/v1/node", additional_headers={"Authorization": "Bearer " + node_token}, proxy=None) as websocket:
                messages = await call(websocket, "inbox", "mesh.get_messages", {"session_id": agent, "include_processed": True})
                check("LegacyMessageReadable", any(row["message"]["content"] == "preserved-message" for row in messages))
            status, account, _ = await asyncio.to_thread(http, "/v1/admin/accounts", {"username": "new-user", "password": "new private password", "is_admin": False}, cookie=cookie)
            check("NewAccountOnMigratedDatabase", status == 200 and account["account_id"] != "legacy")
            database = sqlite3.connect(root / "hub.sqlite")
            check("LegacyOwnerCreated", database.execute("SELECT is_admin,password_hash FROM users WHERE account_id='legacy'").fetchone() == (1, None))
            for table in ("nodes", "agents", "messages", "create_requests", "audit", "enrollments"):
                check("AccountBackfill_" + table, database.execute(f"SELECT count(*) FROM {table} WHERE account_id!='legacy' OR account_id IS NULL").fetchone()[0] == 0)
            check("MessageIdPreserved", database.execute("SELECT count(*) FROM messages WHERE message_id='legacy-message'").fetchone()[0] == 1)
            check("CreateRequestPreserved", database.execute("SELECT count(*) FROM create_requests WHERE request_id='legacy-create'").fetchone()[0] == 1)
            check("EnrollmentCompleted", database.execute("SELECT status FROM enrollments").fetchone()[0] == "completed")
            check("ForeignKeysValid", not database.execute("PRAGMA foreign_key_check").fetchall())
            check("SchemaVersion", database.execute("PRAGMA user_version").fetchone()[0] == 2)
            check("InvitesTableReady", database.execute("SELECT count(*) FROM sqlite_master WHERE type='table' AND name='invites'").fetchone()[0] == 1)
            database.close()
            result["passed"] = all(result["checks"].values())
        except Exception as error:
            result["error"] = repr(error)
        finally:
            stop(hub)
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(result, indent=2) + "\n")
    args.evidence.chmod(0o600)
    print(json.dumps(result), flush=True)
    if not result["passed"]:
        raise RuntimeError("account migration acceptance failed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--old-binary", type=Path, required=True)
    parser.add_argument("--new-binary", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    asyncio.run(run(parser.parse_args()))


if __name__ == "__main__":
    main()
