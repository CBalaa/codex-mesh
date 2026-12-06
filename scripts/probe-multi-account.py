#!/usr/bin/env python3
"""Real two-account Hub isolation with transport Nodes; no Codex/model/history."""
import argparse
import atexit
import asyncio
import contextlib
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
from websockets.exceptions import ConnectionClosed


async def run(args):
    binary = args.binary.resolve()
    result = {"kind": "real two-account Rust Hub/WebSocket transport; no Codex/model/history", "checks": {}, "passed": False}
    hub = None
    log = None

    def check(name, value):
        result["checks"][name] = bool(value)
        print(("PASS " if value else "FAIL ") + name, flush=True)
        if not value:
            raise AssertionError(name)

    with tempfile.TemporaryDirectory(prefix="mesh-multi-account-") as temporary:
        root = Path(temporary)
        root.chmod(0o700)
        credentials = root / "credentials.json"
        manager_file = root / "manager.token"
        manager_file.write_text(secrets.token_hex(32) + "\n")
        manager_file.chmod(0o600)

        def cli(*argv):
            return json.loads(subprocess.check_output([str(binary), *map(str, argv)], text=True))

        cli("credentials", "issue", "--credentials", credentials, "--token-file", manager_file, "--name", "manager", "--role", "client")
        cli("credentials", "allow-node-enrollment", "--credentials", credentials, "--name", "manager")
        manager = manager_file.read_text().strip()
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

        log = (root / "hub.log").open("wb")
        hub = subprocess.Popen([str(binary), "hub", "--bind", f"127.0.0.1:{port}", "--database", root / "hub.sqlite", "--credentials", credentials, "--public-url", origin], stdout=log, stderr=log)

        def cleanup():
            if hub.poll() is None:
                hub.terminate()
                try:
                    hub.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    hub.kill()
                    hub.wait(timeout=5)
            log.close()
        atexit.register(cleanup)
        for _ in range(100):
            if hub.poll() is not None:
                raise RuntimeError("isolated Hub exited")
            try:
                if (await asyncio.to_thread(http, "/health"))[0] == 200:
                    break
            except OSError:
                pass
            await asyncio.sleep(0.05)
        else:
            raise TimeoutError("Hub readiness")

        status, _, cookie_header = await asyncio.to_thread(http, "/v1/web/session", None, manager, None, "POST")
        result["owner_login_status"] = status
        print("Owner login HTTP", status, flush=True)
        check("OwnerTokenLogin", status == 200 and cookie_header)
        owner_cookie = cookie_header.split(";", 1)[0]

        async def login(name, password):
            status, value, cookie_header = await asyncio.to_thread(http, "/v1/auth/login", {"username": name, "password": password})
            return status, value, cookie_header.split(";", 1)[0] if cookie_header else None

        accounts = {}
        for name in ("alice", "bob"):
            status, account, _ = await asyncio.to_thread(http, "/v1/admin/accounts", {"username": name, "password": name + " private password", "is_admin": False}, cookie=owner_cookie)
            check("Create_" + name, status == 200 and account["account_id"] != "legacy")
            accounts[name] = account
        check("PasswordLoginAlice", (await login("alice", "alice private password"))[0] == 200)
        alice_cookie = (await login("alice", "alice private password"))[2]
        bob_cookie = (await login("bob", "bob private password"))[2]
        check("PasswordLoginBob", bool(bob_cookie))
        check("GenericUnknownLoginRejection", (await login("unknown", "unknown private password"))[0] == 401)
        status, invitation, _ = await asyncio.to_thread(http, "/v1/invitations", {}, cookie=alice_cookie)
        code = invitation["code"]
        check("RegisteredUserGeneratesInvitation", status == 200 and len(code) == 64)
        status, bob_invitations, _ = await asyncio.to_thread(http, "/v1/invitations", cookie=bob_cookie)
        check("InvitationListScopedToOwner", status == 200 and bob_invitations["invitations"] == [])
        statuses = await asyncio.gather(
            asyncio.to_thread(http, "/v1/auth/register", {"invitation_code": code, "username": "charlie", "password": "charlie private password"}),
            asyncio.to_thread(http, "/v1/auth/register", {"invitation_code": code, "username": "dana", "password": "dana private password"}),
        )
        check("ConcurrentInvitationRegistrationSingleWinner", sorted(status for status, _, _ in statuses) == [200, 400])
        invited_cookies = []
        for name in ("charlie", "dana"):
            login_status, _, invited_cookie = await login(name, name + " private password")
            invited_cookies.append(invited_cookie)
        check("InvitedUserPasswordLogin", sum(cookie is not None for cookie in invited_cookies) == 1)
        invited_cookie = next(cookie for cookie in invited_cookies if cookie)
        check("InvitedUserIsNotAdministrator", (await asyncio.to_thread(http, "/v1/admin/accounts", cookie=invited_cookie))[0] == 403)
        check("UsedInvitationCannotBeReused", (await asyncio.to_thread(http, "/v1/auth/register", {"invitation_code": code, "username": "erin", "password": "erin private password"}))[0] == 400)
        database = sqlite3.connect(root / "hub.sqlite")
        stored_digest = database.execute("SELECT code_sha256 FROM invites WHERE invite_id=?", [invitation["invite_id"]]).fetchone()[0]
        check("InvitationCodeStoredOnlyAsHash", stored_digest != code and stored_digest == hashlib.sha256(code.encode()).hexdigest())
        status, invitation_list, _ = await asyncio.to_thread(http, "/v1/invitations", cookie=alice_cookie)
        check("UsedInvitationRecordsInvitee", any(row["status"] == "used" and row["used_by"] in ("charlie", "dana") for row in invitation_list["invitations"]))
        status, revoked, _ = await asyncio.to_thread(http, "/v1/invitations", {}, cookie=alice_cookie)
        check("OtherAccountCannotRevokeInvitation", (await asyncio.to_thread(http, "/v1/invitations/" + revoked["invite_id"] + "/revoke", {}, cookie=bob_cookie))[0] == 409)
        check("RevokeOwnInvitation", (await asyncio.to_thread(http, "/v1/invitations/" + revoked["invite_id"] + "/revoke", {}, cookie=alice_cookie))[0] == 200)
        revoked_status = (await asyncio.to_thread(http, "/v1/auth/register", {"invitation_code": revoked["code"], "username": "erin", "password": "erin private password"}))[0]
        print("Revoked registration HTTP", revoked_status, flush=True)
        check("RevokedInvitationCannotRegister", revoked_status == 400)
        status, expired, _ = await asyncio.to_thread(http, "/v1/invitations", {}, cookie=alice_cookie)
        database.execute("UPDATE invites SET expires_at=0 WHERE invite_id=?", [expired["invite_id"]])
        database.commit()
        database.close()
        check("ExpiredInvitationCannotRegister", (await asyncio.to_thread(http, "/v1/auth/register", {"invitation_code": expired["code"], "username": "erin", "password": "erin private password"}))[0] == 400)

        enrollment_node = secrets.token_hex(32)
        claim = secrets.token_hex(32)
        application = {"node_name": "alice-enrolled", "hostname": "alice-host", "token_sha256": hashlib.sha256(enrollment_node.encode()).hexdigest(), "claim_sha256": hashlib.sha256(claim.encode()).hexdigest()}
        status, enrollment, _ = await asyncio.to_thread(http, "/v1/enrollment/start", application)
        check("AliceEnrollmentStarted", status == 200)
        endpoint = "/v1/enrollment/" + enrollment["request_id"]
        decision = {"decision": "approve", "user_code": enrollment["user_code"]}
        check("AlicePasswordSessionApprovesEnrollment", (await asyncio.to_thread(http, endpoint + "/decision", decision, cookie=alice_cookie))[0] == 200)
        check("OtherAccountEnrollmentMetadataHidden", (await asyncio.to_thread(http, endpoint, cookie=bob_cookie))[0] == 404)
        check("OtherAccountEnrollmentDecisionRejected", (await asyncio.to_thread(http, endpoint + "/decision", decision, cookie=bob_cookie))[0] == 409)
        check("AliceEnrollmentCompletes", (await asyncio.to_thread(http, endpoint + "/complete", {}, claim))[0] == 200)
        grants = json.loads(credentials.read_text())["credentials"]
        check("EnrollmentCredentialOwnedByAlice", any(entry.get("node_id") == enrollment["node_id"] and entry.get("account_id") == accounts["alice"]["account_id"] for entry in grants) and enrollment_node not in credentials.read_text())

        shared_node = str(uuid.uuid4())
        alice_only_node = str(uuid.uuid4())
        node_tokens = {}
        for name, node_id in (("alice", shared_node), ("bob", shared_node), ("alice-only", alice_only_node)):
            token_file = root / (name + ".token")
            cli("credentials", "issue", "--credentials", credentials, "--token-file", token_file, "--name", "shared-" + name, "--role", "node", "--node-id", node_id, "--account-id", accounts["alice" if name.startswith("alice") else "bob"]["account_id"])
            node_tokens[name] = token_file.read_text().strip()
            check("NodeAdmission_" + name, (await asyncio.to_thread(http, "/v1/node/check", token=node_tokens[name]))[0] == 200)
        for name in ("alice", "bob"):
            cli("credentials", "issue", "--credentials", credentials, "--token-file", root / (name + ".client.token"), "--name", name + "-client", "--role", "client", "--account-id", accounts[name]["account_id"])

        def client_token(name):
            return (root / (name + ".client.token")).read_text().strip()

        async def call(websocket, request_id, method, params):
            await websocket.send(json.dumps({"id": request_id, "method": method, "params": params}))
            while True:
                response = json.loads(await asyncio.wait_for(websocket.recv(), 5))
                if response.get("id") == request_id:
                    return response

        def accepted(response):
            return "error" not in response

        def account_rpc(cookie, method, params):
            status, value, _ = http("/v1/rpc", {"id": method, "method": method, "params": params}, cookie=cookie)
            return status, value

        try:
            async with contextlib.AsyncExitStack() as stack:
                a_node = await stack.enter_async_context(connect(f"ws://127.0.0.1:{port}/v1/node", additional_headers={"Authorization": "Bearer " + node_tokens["alice"]}, proxy=None))
                b_node = await stack.enter_async_context(connect(f"ws://127.0.0.1:{port}/v1/node", additional_headers={"Authorization": "Bearer " + node_tokens["bob"]}, proxy=None))
                for name, ws in (("alice", a_node), ("bob", b_node)):
                    response = await call(ws, "hello", "mesh.hello", {"protocol_version": 1, "node_name": "shared-node", "hostname": "shared-host"})
                    check("Hello_" + name, accepted(response))
                shared_agent = str(uuid.uuid4())
                alice_agent = str(uuid.uuid4())
                for name, ws in (("alice", a_node), ("bob", b_node)):
                    response = await call(ws, "upsert", "mesh.upsert_agent", {"agent": {"session_id": shared_agent, "name": name + "-agent", "cwd": "/work", "task_status": "idle"}})
                    check("SameThreadAccepted_" + name, accepted(response))
                check("AliceOnlyThread", accepted(await call(a_node, "alice-only", "mesh.upsert_agent", {"agent": {"session_id": alice_agent, "name": "alice-only", "cwd": "/work", "task_status": "idle"}})))
                for name, cookie in (("alice", alice_cookie), ("bob", bob_cookie)):
                    status, listed = await asyncio.to_thread(account_rpc, cookie, "mesh.list_agents", {"include_left": True})
                    check("OwnAgents_" + name, status == 200 and len(listed["result"]["agents"]) == (2 if name == "alice" else 1) and all(agent["name"].startswith(name) for agent in listed["result"]["agents"]))
                for name, ws, content in (("alice", a_node, "alice-private"), ("bob", b_node, "bob-private")):
                    response = await call(ws, "send", "mesh.send_message", {"session_id": shared_agent, "recipient_session_id": shared_agent, "message_id": "shared-message", "content": content, "delivery_mode": "notify"})
                    check("SameMessageId_" + name, accepted(response) and response["result"]["message"]["content"] == content)
                check("CrossAccountMessageRejected", not accepted(await call(b_node, "cross-send", "mesh.send_message", {"session_id": shared_agent, "recipient_session_id": alice_agent, "content": "must-not-cross"})))
                check("CrossAccountGetRejected", "error" in (await asyncio.to_thread(account_rpc, bob_cookie, "mesh.get_agent", {"target_session_id": alice_agent}))[1])
                check("CrossAccountRenameRejected", "error" in (await asyncio.to_thread(account_rpc, bob_cookie, "mesh.rename_agent", {"target_session_id": alice_agent, "name": "stolen"}))[1])
                check("CrossAccountNativeRejected", "error" in (await asyncio.to_thread(account_rpc, bob_cookie, "mesh.native", {"target_session_id": alice_agent, "request": {"id": 1, "method": "thread/read", "params": {"threadId": alice_agent}}}))[1])
                check("CrossAccountDeleteRejected", "error" in (await asyncio.to_thread(account_rpc, bob_cookie, "mesh.delete_node", {"node_id": alice_only_node}))[1])
                check("CrossAccountDeletePreservesCredential", (await asyncio.to_thread(http, "/v1/node/check", token=node_tokens["alice-only"]))[0] == 200)
                a_client = await stack.enter_async_context(connect(f"ws://127.0.0.1:{port}/v1/client", additional_headers={"Authorization": "Bearer " + client_token("alice")}, proxy=None))
                b_client = await stack.enter_async_context(connect(f"ws://127.0.0.1:{port}/v1/client", additional_headers={"Authorization": "Bearer " + client_token("bob")}, proxy=None))
                event_agent = str(uuid.uuid4())
                check("EventSourceJoined", accepted(await call(a_node, "event-upsert", "mesh.upsert_agent", {"agent": {"session_id": event_agent, "name": "event-agent", "cwd": "/work", "task_status": "idle"}})))
                event = json.loads(await asyncio.wait_for(a_client.recv(), 5))
                check("OwnAgentEvent", event["method"] == "mesh.agent_updated" and event["params"]["agent"]["session_id"] == event_agent and "account_id" not in event)
                with contextlib.suppress(asyncio.TimeoutError):
                    await asyncio.wait_for(b_client.recv(), 0.4)
                    raise AssertionError("Bob received Alice event")
                check("CrossAccountAgentEventAbsent", True)
                await a_node.send(json.dumps({"method": "mesh.node_event", "params": {"event": {"method": "turn/started", "params": {"threadId": event_agent}}}}))
                event = json.loads(await asyncio.wait_for(a_client.recv(), 5))
                check("OwnNativeEvent", event["method"] == "mesh.node_event" and event["params"]["event"]["params"]["threadId"] == event_agent)
                with contextlib.suppress(asyncio.TimeoutError):
                    await asyncio.wait_for(b_client.recv(), 0.4)
                    raise AssertionError("Bob received Alice native event")
                check("CrossAccountNativeEventAbsent", True)
                a_app = await stack.enter_async_context(connect(f"ws://127.0.0.1:{port}/v1/app?node_id={shared_node}&global=false", additional_headers={"Authorization": "Bearer " + client_token("alice")}, proxy=None))
                b_app = await stack.enter_async_context(connect(f"ws://127.0.0.1:{port}/v1/app?node_id={shared_node}&global=false", additional_headers={"Authorization": "Bearer " + client_token("bob")}, proxy=None))
                check("SameNodeIdAllowsIndependentNativeControllers", a_app.state.name == "OPEN" and b_app.state.name == "OPEN")
                await a_app.close()
                await b_app.close()
                status, disabled, _ = await asyncio.to_thread(http, "/v1/admin/accounts/" + accounts["alice"]["account_id"] + "/disabled", {"disabled": True}, cookie=owner_cookie)
                check("DisableAlice", status == 200 and disabled["disabled"])
                check("DisabledAliceCredentialRejected", (await asyncio.to_thread(http, "/v1/node/check", token=node_tokens["alice"]))[0] == 401)
                check("DisabledAliceLoginRejected", (await login("alice", "alice private password"))[0] == 401)
                check("BobStillConnected", accepted(await call(b_node, "bob-after-disable", "mesh.heartbeat", {})))
                check("BobCredentialStillAccepted", (await asyncio.to_thread(http, "/v1/node/check", token=node_tokens["bob"]))[0] == 200)
                try:
                    await call(a_node, "alice-after-disable", "mesh.heartbeat", {})
                    node_closed = False
                except ConnectionClosed:
                    node_closed = True
                check("DisabledAccountExistingNodeClosed", node_closed)
                try:
                    await asyncio.wait_for(a_client.recv(), 2)
                    closed = False
                except ConnectionClosed:
                    closed = True
                check("DisabledAccountExistingClientClosed", closed)
                status, enabled, _ = await asyncio.to_thread(http, "/v1/admin/accounts/" + accounts["alice"]["account_id"] + "/disabled", {"disabled": False}, cookie=owner_cookie)
                check("ReenableAlice", status == 200 and not enabled["disabled"] and (await asyncio.to_thread(http, "/v1/node/check", token=node_tokens["alice"]))[0] == 200)
                statuses = []
                for _ in range(10):
                    statuses.append((await login("unknown", "unknown private password"))[0])
                check("LoginRateLimited", 429 in statuses)
                result["passed"] = all(result["checks"].values())
        except Exception as error:
            result["error"] = repr(error)
            result["hub_exit_code"] = hub.poll()
        finally:
            cleanup()
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(result, indent=2) + "\n")
    args.evidence.chmod(0o600)
    print(json.dumps(result, ensure_ascii=False), flush=True)
    if not result["passed"]:
        raise RuntimeError("multi-account acceptance failed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    asyncio.run(run(parser.parse_args()))


if __name__ == "__main__":
    main()
