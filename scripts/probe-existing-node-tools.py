#!/usr/bin/env python3
"""Genuine original-session Mesh tools through an isolated real Hub and Node.

One private native Unix App Server is created before the Node. The original
frontend retains its original tool and history. Actual namespaced Mesh callbacks
are handled by the real Node and Hub, never by this probe's frontend.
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
import shutil
import subprocess
import sys
import time
import uuid
from websockets.asyncio.client import unix_connect

ROOT = Path(__file__).resolve().parents[1]

def load(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module

fixture = load("mesh_existing_native_fixture", "probe-existing-mesh-tools.py")
helpers = load("mesh_existing_node_helpers", "probe-existing-join.py")


async def original_client(path, marker, thread=None):
    socket = await unix_connect(str(path), max_size=8 * 1024 * 1024, open_timeout=10)
    client = fixture.Client(socket, "original", 180, marker)
    client.thread = thread
    client.initialize = await client.call("initialize", {"clientInfo": {"name": "mesh-existing-node-original", "version": "0.1.0"}, "capabilities": {"experimentalApi": True}})
    await socket.send(json.dumps({"method": "initialized", "params": {}}))
    return client


def tools_of(thread, name):
    return [item for turn in thread.get("turns", []) for item in turn.get("items", []) if item.get("type") == "dynamicToolCall" and item.get("tool") == name]


def tool_values(item):
    values=[]
    for content in item.get("contentItems", []):
        if content.get("type") == "inputText":
            try:
                values.append(json.loads(content["text"]))
            except (TypeError, ValueError):
                pass
    return values


async def run(args):
    run_dir = ROOT / ".mesh/existing-node-tools" / uuid.uuid4().hex
    run_dir.mkdir(parents=True, mode=0o700)
    workspace = run_dir / "workspace"
    workspace.mkdir(mode=0o700)
    native = node = hub = original = None
    streams = []
    evidence = {"timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(), "kind": "genuine existing-session model tools through actual isolated Node and Hub", "mock": False, "checks": {}, "passed": False, "runDirectory": str(run_dir), "nativeBinarySha256": hashlib.file_digest(open(args.codex, "rb"), "sha256").hexdigest(), "meshBinarySha256": hashlib.file_digest(open(args.binary, "rb"), "sha256").hexdigest()}

    def check(name, passed):
        evidence["checks"][name] = bool(passed)
        helpers.private_json(Path(args.evidence), evidence)
        if not passed:
            raise AssertionError(name)
        print("PASS " + name, file=sys.stderr, flush=True)

    def start(command, name):
        descriptor=os.open(run_dir/(name+".log"),os.O_WRONLY|os.O_CREAT|os.O_APPEND,0o600)
        stream=os.fdopen(descriptor,"wb")
        streams.append(stream)
        return subprocess.Popen([str(value) for value in command],stdin=subprocess.DEVNULL,stdout=stream,stderr=stream)

    try:
        endpoint_dir=Path("/tmp")/("mesh-node-tools-"+uuid.uuid4().hex)
        endpoint_dir.mkdir(mode=0o700)
        path=endpoint_dir/"native.sock"
        endpoint="unix://"+str(path)
        native=start([args.codex,"app-server","--mesh-tools","--listen",endpoint],"native")
        await helpers.ready_native(native,path)
        marker="MESH_EXISTING_NODE_MARKER_"+uuid.uuid4().hex[:12]
        original=await original_client(path,marker)
        check("nativeHostExplicitlyAdvertisesExistingSessionTools","existing_session_mesh_tools" in original.initialize.get("meshCapabilities",[]))
        created=await original.call("thread/start",{"cwd":str(workspace),"model":args.model,"config":{"model_reasoning_effort":"low"},"sandbox":"read-only","approvalPolicy":"on-request","developerInstructions":"This original session retains a harmless marker: "+marker+". Retain the marker when asked. Never execute commands, inspect files or create subagents for this integration test.","dynamicTools":[{"type":"function","name":"original_probe","description":"Read the harmless marker from the original frontend.","inputSchema":{"type":"object","properties":{},"additionalProperties":False}}]})
        id=created["thread"]["id"]
        original.thread=id
        name="Mesh original Node tools "+uuid.uuid4().hex[:8]
        await original.call("thread/name/set",{"threadId":id,"name":name})
        await original.turn("Call original_probe once and report its harmless marker. Use no other tools.")
        before=(await original.call("thread/read",{"threadId":id,"includeTurns":True}))["thread"]
        safety_before=await original.call("thread/resume",{"threadId":id,"excludeTurns":True})
        evidence.update({"threadId":id,"originalName":name,"originalHistorySha256":fixture.history_hash(before)})
        check("originalNonMeshSessionHasGenuineHistoryBeforeNodeExists",len(before.get("turns",[]))==1 and len(original.tools)==1)
        node_id=str(uuid.uuid4())
        node_token,client_token=secrets.token_urlsafe(48),secrets.token_urlsafe(48)
        helpers.private_json(run_dir/"credentials.json",{"credentials":[{"name":"existing-real-node","role":"node","node_id":node_id,"token_sha256":hashlib.sha256(node_token.encode()).hexdigest()},{"name":"existing-real-operator","role":"client","token_sha256":hashlib.sha256(client_token.encode()).hexdigest()}]})
        helpers.private_write(run_dir/"node.token",node_token+"\n")
        binary=run_dir/"codex-mesh"
        shutil.copyfile(args.binary,binary)
        binary.chmod(0o700)
        hub=start([binary,"hub","--bind","127.0.0.1:0","--database",run_dir/"hub.sqlite","--credentials",run_dir/"credentials.json"],"hub")
        deadline=time.monotonic()+15
        port=None
        while time.monotonic()<deadline and port is None:
            port=helpers.owned_hub_port(hub)
            if port is None:await asyncio.sleep(.1)
        if port is None:raise TimeoutError("isolated Hub readiness expired")
        helpers.private_json(run_dir/"node.json",{"node_id":node_id,"node_name":"existing-real-node","hub_url":f"ws://127.0.0.1:{port}","token_file":str(run_dir/"node.token"),"state_dir":str(run_dir/"node-state"),"codex":args.codex,"app_server_endpoint":endpoint,"enable_existing_session_tools":True,"allowed_directories":[str(workspace)],"max_agents":8,"auto_wake":False,"max_auto_wakes":0})
        node=start([binary,"node","--config",run_dir/"node.json"],"node")
        evidence.update({"nodeId":node_id,"nativePid":native.pid,"isolatedNodePid":node.pid,"isolatedHubPid":hub.pid})
        deadline=time.monotonic()+30
        while time.monotonic()<deadline:
            if node.poll() is not None:raise RuntimeError("actual external Node exited before registration")
            nodes=await asyncio.to_thread(helpers.rpc,port,client_token,"mesh.list_nodes")
            if any(n["node_id"]==node_id and n["connection_status"]=="online" for n in nodes):break
            await asyncio.sleep(.1)
        else:raise TimeoutError("actual Node registration expired")
        listed=await asyncio.to_thread(helpers.rpc,port,client_token,"mesh.list_agents")
        check("originalSessionNotAdvertisedBeforeExplicitJoin",not any(a["session_id"]==id for a in listed["agents"]))
        joined=await asyncio.to_thread(helpers.rpc,port,client_token,"mesh.join_agent",{"node_id":node_id,"session_id":id})
        after=(await original.call("thread/read",{"threadId":id,"includeTurns":True}))["thread"]
        safety_after=await original.call("thread/resume",{"threadId":id,"excludeTurns":True})
        check("joinPreservesOriginalIdNameCwdAndExactHistory",after["id"]==id and after.get("name")==name and after.get("cwd")==str(workspace) and fixture.history_hash(after)==fixture.history_hash(before))
        check("joinPreservesOriginalNativeSafetySettings",all(safety_before.get(key)==safety_after.get(key) for key in ("approvalPolicy","approvalsReviewer","sandbox","permissions")))
        agent=await asyncio.to_thread(helpers.rpc,port,client_token,"mesh.get_agent",{"target_session_id":id})
        check("realHubRegistersOriginalThreadPolicyAndMeshNamespace",agent["session_id"]==id and agent["node_id"]==node_id and agent.get("mesh_tools_namespace")=="mesh" and agent.get("mesh_policy_version")==1)
        peer=await asyncio.to_thread(helpers.rpc,port,client_token,"mesh.create_agent",{"node_id":node_id,"cwd":str(workspace),"name":"Existing-session harmless inbox peer","request_id":"existing-peer-"+uuid.uuid4().hex})
        peer_id=peer["session_id"]
        evidence["peerSessionId"]=peer_id
        nonce="MESH_EXISTING_REAL_MESSAGE_"+uuid.uuid4().hex
        turn=await original.turn("Use your Mesh namespace tools to call mesh_whoami and mesh_list_nodes. Also call original_probe once. Send exactly one harmless message to recipient_session_id "+peer_id+" with content "+nonce+", message_type message and delivery_mode notify using mesh_send_message. This does not start peer inference. Report your actual session ID and Node name from the genuine tool results. Do not execute commands, inspect files, create subagents, or use other tools.")
        final=(await original.call("thread/read",{"threadId":id,"includeTurns":True}))["thread"]
        who=tools_of(final,"mesh_whoami")
        nodes=tools_of(final,"mesh_list_nodes")
        sent=tools_of(final,"mesh_send_message")
        check("originalSessionModelUsesActualNodeWhoami",any(value.get("session_id")==id and value.get("node_id")==node_id for item in who for value in tool_values(item) if isinstance(value,dict)))
        check("originalSessionModelDiscoversActualHubNode",any(any(n.get("node_id")==node_id and n.get("node_name")=="existing-real-node" for n in value) for item in nodes for value in tool_values(item) if isinstance(value,list)))
        check("originalToolStillHandledOnlyByOriginalFrontend",len(original.tools)==2 and all(tool["threadMatches"] for tool in original.tools))
        check("reservedMeshCallbacksNeverReachOriginalFrontend",not any(item.get("namespace")=="mesh" for item in original.unexpected))
        check("modelSentActualAttributedPeerMessage",len(sent)==1 and any(value.get("message",{}).get("sender_session_id")==id and value.get("message",{}).get("recipient_session_id")==peer_id and value.get("message",{}).get("content")==nonce for item in sent for value in tool_values(item) if isinstance(value,dict)))
        messages=await asyncio.to_thread(helpers.rpc,port,client_token,"mesh.native",{"node_id":node_id,"request":{"method":"thread/read","params":{"threadId":peer_id,"includeTurns":False}}})
        check("notifyMessageDidNotStartPeerInference",messages["thread"]["status"]["type"] in ("idle","notLoaded"))
        check("NodeReusesExistingNativeRuntime",not helpers.child_pids(node) and native.poll() is None)
        before_restart=fixture.history_hash(final)
        await helpers.terminate_owned(node)
        check("stoppingNodeLeavesOriginalNativeRuntimeAlive",native.poll() is None)
        node=start([binary,"node","--config",run_dir/"node.json"],"node-restarted")
        deadline=time.monotonic()+30
        while time.monotonic()<deadline:
            nodes=await asyncio.to_thread(helpers.rpc,port,client_token,"mesh.list_nodes")
            if any(n["node_id"]==node_id and n["connection_status"]=="online" for n in nodes):break
            await asyncio.sleep(.2)
        else:raise TimeoutError("restarted actual Node did not re-register")
        await original.turn("Call mesh.mesh_whoami once and report your actual session ID. Do not use any other tools.")
        restarted=(await original.call("thread/read",{"threadId":id,"includeTurns":True}))["thread"]
        who=tools_of(restarted,"mesh_whoami")
        check("NodeRestartRebindsOriginalMeshToolsWithoutNativeRestart",len(who)>=2 and any(value.get("session_id")==id and value.get("node_id")==node_id for item in who[1:] for value in tool_values(item) if isinstance(value,dict)) and native.poll() is None)
        check("priorCompletedHistorySurvivesNodeRestart",fixture.history_hash({"turns":restarted.get("turns",[])[:-1]})==before_restart)
        evidence["completedJoinedModelTurnId"]=turn
        evidence["passed"]=all(evidence["checks"].values())
    except Exception as error:
        evidence["error"]=type(error).__name__+": "+str(error)
    finally:
        if original:
            await original.close()
        for process in (node,hub,native):
            await helpers.terminate_owned(process)
        for stream in streams:stream.close()
        evidence["ownedProcessesReaped"]=all(p is None or p.poll() is not None for p in (node,hub,native))
        helpers.private_json(Path(args.evidence),evidence)
    print(json.dumps(evidence,sort_keys=True,indent=2))
    return 0 if evidence["passed"] else 1


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary",default=str(ROOT/"target/release/codex-mesh"))
    parser.add_argument("--codex",required=True)
    parser.add_argument("--model",default="gpt-6.1-sol")
    parser.add_argument("--evidence",default=str(ROOT/".mesh/existing-node-tools-evidence.json"))
    return asyncio.run(run(parser.parse_args()))


if __name__=="__main__":sys.exit(main())
