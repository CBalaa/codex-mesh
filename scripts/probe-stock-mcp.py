#!/usr/bin/env python3
"""Real stock Codex MCP -> private Nodes -> Hub -> native queue wake.

Creates only owned isolated services and selected threads; never attaches to or
restarts the user's daemon. Evidence files must be new. No installed CLI changes.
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
import sqlite3
import subprocess
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]

def load(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts' / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module

helpers = load('stock_join_helpers', 'probe-existing-join.py')
fixture = load('stock_node_helpers', 'probe-existing-node-tools.py')

class ApprovalSocket:
    """Original test frontend approves only this probe's named Mesh MCP calls.

    Execution/file/permission requests still go to the declining original client.
    No persistent approvals or policy overrides are installed.
    """
    def __init__(self, socket):
        self.socket=socket
        self.hold_native=False
        self.held=asyncio.Event()
        self.release=asyncio.Event()
        self.background=[]
    def __aiter__(self):return self
    async def __anext__(self):
        while True:
            raw=await self.iterator.__anext__()
            message=json.loads(raw)
            params=message.get('params',{})
            questions=params.get('questions',[])
            if message.get('method')=='item/tool/call' and params.get('tool')=='original_probe' and self.hold_native:
                self.held.set()
                async def answer(message=message):
                    await self.release.wait()
                    await self.socket.send(json.dumps({'id':message['id'],'result':{'success':True,'contentItems':[{'type':'inputText','text':'Owned acceptance probe released.'}]}}))
                self.background.append(asyncio.create_task(answer()))
                continue
            if message.get('method')=='item/tool/requestUserInput' and questions and all(q.get('id','').startswith('mcp_tool_call_approval_') and 'mesh' in json.dumps(q).lower() for q in questions):
                await self.socket.send(json.dumps({'id':message['id'],'result':{'answers':{q['id']:{'answers':['Allow']} for q in questions}}}))
                continue
            if message.get('method')=='mcpServer/elicitation/request' and params.get('serverName')=='mesh':
                await self.socket.send(json.dumps({'id':message['id'],'result':{'action':'accept','content':{},'_meta':None}}))
                continue
            return raw
    async def send(self,*args,**kwargs):return await self.socket.send(*args,**kwargs)
    async def close(self):
        self.release.set()
        for task in self.background:task.cancel()
        await asyncio.gather(*self.background,return_exceptions=True)
        return await self.socket.close()

async def stock_client(path, timeout):
    from websockets.asyncio.client import unix_connect
    socket=await unix_connect(str(path),max_size=8*1024*1024,open_timeout=10)
    # websockets uses an async generator for iteration rather than socket.__anext__.
    wrapped=ApprovalSocket(socket)
    wrapped.iterator=socket.__aiter__()
    client=fixture.fixture.Client(wrapped,'original',timeout,'stock')
    client.initialize=await client.call('initialize',{'clientInfo':{'name':'mesh-stock-probe','version':'0.1.0'},'capabilities':{'experimentalApi':True}})
    await client.socket.send(json.dumps({'method':'initialized','params':{}}))
    return client

async def local_call(path, thread, tool, arguments=None):
    reader, writer = await asyncio.open_unix_connection(path)
    writer.write((json.dumps({'thread_id': thread, 'tool': tool, 'arguments': arguments or {}})+'\n').encode())
    await writer.drain()
    response = json.loads(await asyncio.wait_for(reader.readline(), 45))
    writer.close()
    await writer.wait_closed()
    if 'error' in response:
        raise RuntimeError(response['error'])
    return response['result']

def mcp_items(thread, tool):
    return [item for turn in thread.get('turns', []) for item in turn.get('items', []) if item.get('type')=='mcpToolCall' and item.get('tool')==tool]

async def run(args):
    evidence_path = Path(args.evidence)
    if evidence_path.exists():
        raise FileExistsError('Refusing to overwrite evidence')
    run_dir = ROOT/'.mesh/stock-mcp'/uuid.uuid4().hex
    run_dir.mkdir(parents=True, mode=0o700)
    endpoint_dir=Path('/tmp')/('mesh-stock-'+uuid.uuid4().hex[:12])
    endpoint_dir.mkdir(mode=0o700)
    evidence={'timestamp':datetime.datetime.now(datetime.timezone.utc).isoformat(),'mock':False,'synchronization':'Busy tests hold one harmless test-only native dynamic tool callback; Mesh transport and model calls are real.','checks':{},'passed':False,'runDirectory':str(run_dir),'stockCodex':args.codex,'stockCodexVersion':subprocess.check_output([args.codex,'--version'],text=True).strip(),'stockEntrypointSha256':hashlib.file_digest(open(args.codex,'rb'),'sha256').hexdigest(),'meshSha256':hashlib.file_digest(open(args.binary,'rb'),'sha256').hexdigest()}
    processes=[]
    streams=[]
    clients=[]
    def check(name, value):
        evidence['checks'][name]=bool(value)
        helpers.private_json(evidence_path,evidence)
        print(('PASS ' if value else 'FAIL ')+name,flush=True)
        if not value:raise AssertionError(name)
    def start(command,name):
        fd=os.open(run_dir/(name+'.log'),os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
        log=os.fdopen(fd,'wb');streams.append(log)
        process=subprocess.Popen([str(x) for x in command],stdin=subprocess.DEVNULL,stdout=log,stderr=log)
        processes.append(process)
        return process
    async def until(predicate,label,timeout=30):
        deadline=time.monotonic()+timeout
        while time.monotonic()<deadline:
            result=await predicate()
            if result:return result
            await asyncio.sleep(.2)
        raise TimeoutError(label)
    try:
        binary=run_dir/'codex-mesh'
        shutil.copyfile(args.binary,binary);binary.chmod(0o700)
        token=secrets.token_urlsafe(48)
        creds=[{'name':'operator','role':'client','token_sha256':hashlib.sha256(token.encode()).hexdigest()}]
        nodes=[]
        for name in ('a','b'):
            workspace=run_dir/name;workspace.mkdir(mode=0o700)
            node_id=str(uuid.uuid4());node_token=secrets.token_urlsafe(48)
            creds.append({'name':name,'role':'node','node_id':node_id,'token_sha256':hashlib.sha256(node_token.encode()).hexdigest()})
            helpers.private_write(run_dir/(name+'.token'),node_token+'\n')
            nodes.append({'name':name,'id':node_id,'workspace':workspace,'native_socket':endpoint_dir/(name+'.sock'),'mcp_socket':endpoint_dir/(name+'m.sock')})
        helpers.private_json(run_dir/'credentials.json',{'credentials':creds})
        hub=start([binary,'hub','--bind','127.0.0.1:0','--database',run_dir/'hub.sqlite','--credentials',run_dir/'credentials.json'],'hub')
        async def hub_ready():return helpers.owned_hub_port(hub)
        port=await until(hub_ready,'Hub ready')
        for n in nodes:
            native=start([args.codex,'app-server','--listen','unix://'+str(n['native_socket'])],n['name']+'-native')
            await helpers.ready_native(native,n['native_socket'])
            client=await stock_client(n['native_socket'],args.timeout)
            client.timeout=args.timeout
            clients.append(client);n['client']=client
            check(n['name']+'UsesUnmodifiedBackend',not client.initialize.get('meshCapabilities'))
            config={'node_id':n['id'],'node_name':'stock-'+n['name'],'hub_url':f'ws://127.0.0.1:{port}','token_file':str(run_dir/(n['name']+'.token')),'state_dir':str(run_dir/(n['name']+'-state')),'codex':args.codex,'app_server_endpoint':'unix://'+str(n['native_socket']),'stock_message_input':True,'local_mcp_socket':str(n['mcp_socket']),'allowed_directories':[str(n['workspace'])],'auto_wake':True,'max_auto_wakes':8,'max_agents':8}
            helpers.private_json(run_dir/(n['name']+'.json'),config)
            start([binary,'node','--config',run_dir/(n['name']+'.json')],n['name']+'-node')
            async def node_ready(n=n):
                data=await asyncio.to_thread(helpers.rpc,port,token,'mesh.list_nodes')
                return n['mcp_socket'].exists() and any(x['node_id']==n['id'] and x['connection_status']=='online' for x in data)
            await until(node_ready,'Node ready')
            created=await client.call('thread/start',{'cwd':str(n['workspace']),'model':args.model,'approvalPolicy':'untrusted','sandbox':'workspace-write','dynamicTools':[{'name':'original_probe','description':'Harmless owned acceptance synchronization probe.','inputSchema':{'type':'object','properties':{},'additionalProperties':False}}],'config':{'mcp_servers':{'mesh':{'command':str(binary),'args':['mcp','--socket',str(n['mcp_socket'])]}}}})
            n['thread']=created['thread']['id'];client.thread=n['thread']
            n['before']=created
        a,b=nodes
        evidence['threads']={n['name']:n['thread'] for n in nodes}
        agents=await asyncio.to_thread(helpers.rpc,port,token,'mesh.list_agents')
        check('UnenrolledThreadsRemainPrivate',not agents['agents'])
        # Real stock model uses MCP; no synthetic dynamic tool callback injected.
        await b['client'].turn('Use the mesh MCP tool mesh_join to explicitly enroll THIS session, then mesh_whoami. Do not execute shell commands. When later receiving a labelled Mesh peer request, calculate its answer and reply using mesh_send_message to sender_session_id from the trusted header, message_type=result, delivery_mode=notify. For now just enroll and confirm.')
        before=(await b['client'].call('thread/read',{'threadId':b['thread'],'includeTurns':True}))['thread']
        check('StockModelExplicitlyJoinsViaMcp',bool(mcp_items(before,'mesh_join')))
        joined=await asyncio.to_thread(helpers.rpc,port,token,'mesh.list_agents')
        check('ExplicitModelJoinReallyRegistersOriginalId',any(x['session_id']==b['thread'] for x in joined['agents']))
        check('StockMcpIdentityIsNativeThread',bool(mcp_items(before,'mesh_whoami')))
        original_turn_ids={t['id'] for t in before['turns']}
        await a['client'].turn(f'Use mesh MCP: explicitly mesh_join this session, then mesh_list_nodes and mesh_list_agents. Send exactly one request to native recipient_session_id {b["thread"]}, content "Compute 37*41. Reply with the numeric answer via Mesh MCP to sender_session_id in the Mesh header, message_type=result, delivery_mode=notify.", message_type=request, delivery_mode=enqueue, message_id "stock-{run_dir.name}". Do not use shell or send any other message.')
        async def reply_ready():
            inbox=await local_call(a['mcp_socket'],a['thread'],'mesh_get_messages')
            return next((entry for entry in (inbox if isinstance(inbox,list) else inbox.get('messages',[])) if entry.get('message',entry).get('sender_session_id')==b['thread'] and '1517' in json.dumps(entry)),None)
        reply=await until(reply_ready,'real receiver wake and reply',args.timeout)
        check('AutomaticWakeComputesAndReplies',bool(reply))
        await b['client'].wait(lambda:any(t not in original_turn_ids for t in b['client'].completed),'receiver turn completed after reply')
        check('AutomaticReceiverTurnCompletes',any(t not in original_turn_ids and status.get('status')=='completed' for t,status in b['client'].completed.items()))
        after=(await b['client'].call('thread/read',{'threadId':b['thread'],'includeTurns':True}))['thread']
        new=[t for t in after['turns'] if t['id'] not in original_turn_ids]
        check('WakePreservesSameNativeThread',after['id']==b['thread'])
        check('ExactlyOneNewReceiverTurnInThisRun',len(new)==1)
        check('ReceiverModelUsesActualMcpSend',any(i.get('type')=='mcpToolCall' and i.get('tool')=='mesh_send_message' for t in new for i in t.get('items',[])))
        check('GeneratedSourceHeaderInNativeHistory','Codex Mesh external message' in json.dumps(new) and a['thread'] in json.dumps(new))
        a_history=(await a['client'].call('thread/read',{'threadId':a['thread'],'includeTurns':True}))['thread']
        check('SenderModelUsesActualMcpSend',bool(mcp_items(a_history,'mesh_send_message')))
        sender_turn_count=len(a_history['turns'])
        await asyncio.sleep(2)
        a_after=(await a['client'].call('thread/read',{'threadId':a['thread'],'includeTurns':True}))['thread']
        check('NotifyResultDoesNotCauseWakeLoop',len(a_after['turns'])==sender_turn_count)
        def delivery(message_id):
            db=sqlite3.connect('file:'+str(run_dir/'b-state/node.sqlite')+'?mode=ro',uri=True)
            try:return db.execute('SELECT status,turn_id FROM deliveries WHERE message_id=?',(message_id,)).fetchone()
            finally:db.close()
        async def processed():
            state=delivery('stock-'+run_dir.name)
            return state and state[0]=='processed'
        await until(processed,'receiver durable processed ACK')
        check('CompletedWakeHasDurableProcessedState',True)
        # Hold a harmless native dynamic-tool callback so the original real turn
        # stays active while queue/steer routes are tested. Only the synchronization
        # tool is synthetic; Hub, Node, MCP, queue and model inference are real.
        wrapped=b['client'].socket
        async def held_turn():
            wrapped.hold_native=True;wrapped.held.clear();wrapped.release.clear()
            response=await b['client'].call('turn/start',{'threadId':b['thread'],'input':[{'type':'text','text':'Call original_probe exactly once with empty arguments, then finish. Do not use Mesh tools for this instruction.'}]})
            await asyncio.wait_for(wrapped.held.wait(),args.timeout)
            return response['turn']['id']
        busy_turn=await held_turn()
        queued_id='stock-busy-'+run_dir.name
        await local_call(a['mcp_socket'],a['thread'],'mesh_send_message',{'recipient_session_id':b['thread'],'content':'This is a queue-order acceptance message. Reply only with QUEUED_OK as final text; do not send Mesh messages.','message_type':'request','delivery_mode':'enqueue','message_id':queued_id})
        async def native_queued():
            state=delivery(queued_id)
            return state and state[0]=='native_queued'
        await until(native_queued,'message persisted in native busy queue')
        check('BusyEnqueueDoesNotSteerActiveTurn',busy_turn not in b['client'].completed and delivery(queued_id)[1] is None)
        priority_id='stock-priority-steer-'+run_dir.name
        await local_call(a['mcp_socket'],a['thread'],'mesh_send_message',{'recipient_session_id':b['thread'],'content':'Immediate message ahead of queued backlog. Include PRIORITY_OK after original_probe completes. Do not send Mesh messages.','message_type':'request','delivery_mode':'steer','message_id':priority_id})
        async def priority_steered():
            state=delivery(priority_id)
            return state and state[0]=='started'
        await until(priority_steered,'steer bypasses queued backlog')
        check('ImmediateSteerBypassesQueuedBacklog',delivery(priority_id)[1]==busy_turn and delivery(queued_id)[0]=='native_queued')
        wrapped.release.set()
        async def queued_processed():
            state=delivery(queued_id)
            return state and state[0]=='processed'
        await until(queued_processed,'queued turn completion',args.timeout)
        check('BusyQueueRunsInDistinctNextTurn',delivery(queued_id)[1]!=busy_turn and busy_turn in b['client'].completed)
        active_turn=await held_turn()
        steer_id='stock-steer-'+run_dir.name
        await local_call(a['mcp_socket'],a['thread'],'mesh_send_message',{'recipient_session_id':b['thread'],'content':'Immediate steer acceptance: include STEER_OK in your final response after original_probe completes. Do not send Mesh messages.','message_type':'request','delivery_mode':'steer','message_id':steer_id})
        async def steered():
            state=delivery(steer_id)
            return state and state[0]=='started'
        await until(steered,'active turn receives native steer')
        check('ImmediateSteerTargetsSameActiveTurn',delivery(steer_id)[1]==active_turn and active_turn not in b['client'].completed)
        wrapped.release.set();wrapped.hold_native=False
        await b['client'].wait(lambda:active_turn in b['client'].completed,'steered original turn completion')
        check('SteeredOriginalTurnCompletes',b['client'].completed[active_turn]['status']=='completed')
        for n in nodes:
            safety=await n['client'].call('thread/resume',{'threadId':n['thread'],'excludeTurns':True})
            check(n['name']+'PreservesNativeSafety',all(n['before'].get(k)==safety.get(k) for k in ('approvalPolicy','sandbox','permissions','approvalsReviewer')))
        evidence['passed']=True
    except Exception as error:
        evidence['error']=type(error).__name__+': '+str(error)
        for n in nodes:
            if n.get('thread'):
                try:
                    history=await n['client'].call('thread/read',{'threadId':n['thread'],'includeTurns':True})
                    helpers.private_json(run_dir/(n['name']+'-failed-history.json'),history)
                except Exception:pass
        print(evidence['error'],file=sys.stderr)
    finally:
        for client in clients:await client.close()
        for process in reversed(processes):await helpers.terminate_owned(process)
        for log in streams:log.close()
        evidence['ownedProcessesReaped']=all(p.poll() is not None for p in processes)
        helpers.private_json(evidence_path,evidence)
    print(json.dumps(evidence,indent=2))
    return 0 if evidence['passed'] else 1

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',default=str(ROOT/'target/release/codex-mesh'))
    parser.add_argument('--codex',default=shutil.which('codex'))
    parser.add_argument('--model',default='gpt-6.1-sol')
    parser.add_argument('--timeout',type=int,default=180)
    parser.add_argument('--evidence',required=True)
    sys.exit(asyncio.run(run(parser.parse_args())))
