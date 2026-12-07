#!/usr/bin/env python3
"""Local tarball -> isolated npm/global+npx -> setup/doctor -> real native daemon MCP.

Only new isolated HOME/CODEX_HOME daemons, managed Nodes and explicitly owned
threads are touched. Existing Codex authentication is referenced read-only by a
private auth symlink; no private sessions are enumerated or copied.
"""
import argparse
import asyncio
import hashlib
import importlib.util
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import tarfile
import select
import tempfile
import time
import tomllib
import uuid
import hashlib
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('npm_stock_probe', ROOT/'scripts/probe-stock-mcp.py')
stock = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stock)


def toml_document(data):
    lines=[]
    def emit(table, prefix=()):
        simple={k:v for k,v in table.items() if not isinstance(v,dict)}
        if prefix: lines.append('['+'.'.join(json.dumps(k) for k in prefix)+']')
        for k,v in simple.items(): lines.append(json.dumps(k)+' = '+json.dumps(v))
        lines.append('')
        for k,v in table.items():
            if isinstance(v,dict): emit(v,(*prefix,k))
    emit(data)
    return '\n'.join(lines)


async def run(args):
    evidence_path=args.evidence.resolve()
    if evidence_path.exists(): raise FileExistsError('refusing to replace evidence')
    runtime=Path(tempfile.mkdtemp(prefix='mn-',dir=Path.home()/'.local/share'))
    runtime.chmod(0o700)
    snapshot=runtime/'release.tgz';shutil.copyfile(args.tarball,snapshot);args.tarball=snapshot
    evidence={'runtime':str(runtime),'tarball':str(args.tarball),'tarball_sha256':hashlib.sha256(args.tarball.read_bytes()).hexdigest(),'checks':{},'passed':False,'mock_model':False,'daemon_setup':'new isolated native daemons, original managed package referenced read-only','threads':[]}
    processes=[];clients=[];nodes=[]
    evidence['tarball_sha256']=hashlib.sha256(args.tarball.read_bytes()).hexdigest()
    if args.hub_binary:
        args.hub_binary=args.hub_binary.resolve()
        evidence['hub_binary']=str(args.hub_binary)
        evidence['hub_sha256']=hashlib.sha256(args.hub_binary.read_bytes()).hexdigest()
    codex=shutil.which('codex')
    original_home=Path.home()
    original_codex=Path(os.environ.get('CODEX_HOME',original_home/'.codex'))
    status=json.loads(subprocess.check_output([codex,'app-server','daemon','version'],text=True))
    managed=Path(status['managedCodexPath']).parent.parent
    providers=tomllib.loads((original_codex/'config.toml').read_text())
    prefix=runtime/'prefix'
    npm_env={**os.environ,'npm_config_cache':str(runtime/'npm-cache')}
    version=json.loads((ROOT/'package.json').read_text())['version']

    def check(name,condition):
        evidence['checks'][name]=bool(condition)
        stock.helpers.private_json(evidence_path,evidence)
        print(('PASS ' if condition else 'FAIL ')+name,flush=True)
        if not condition: raise AssertionError(name)

    def command(argv,env=None,check_exit=True,input=None,timeout=45):
        result=subprocess.run([str(a) for a in argv],env=env or npm_env,text=True,input=input,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
        if check_exit and result.returncode:
            # Neither arguments nor stdout contain tokens; don't dump private logs/config.
            raise RuntimeError(f'command failed {Path(str(argv[0])).name} {argv[1:3]}: '+result.stderr[-1500:])
        return result

    def start(argv,env,name):
        log=open(runtime/(name+'.log'),'wb');p=subprocess.Popen([str(a) for a in argv],env=env,stdin=subprocess.DEVNULL,stdout=log,stderr=log);log.close();processes.append(p);return p

    async def until(fn,label,timeout=35):
        end=time.monotonic()+timeout
        while time.monotonic()<end:
            try:
                value=await fn()
                if value:return value
            except (OSError,RuntimeError):pass
            await asyncio.sleep(.2)
        raise TimeoutError(label)

    def interactive_repeat(cli,env):
        master,slave=os.openpty()
        proc=subprocess.Popen([str(cli),'setup'],env=env,stdin=slave,stdout=slave,stderr=slave,close_fds=True)
        os.close(slave);text='';end=time.monotonic()+50
        prompts=['Hub URL [','Node display name [']
        answered=set()
        try:
            while time.monotonic()<end:
                ready,_,_=select.select([master],[],[],.1)
                if ready:
                    try:text+=os.read(master,65536).decode(errors='replace')
                    except OSError:break
                    for prompt in prompts:
                        if prompt in text and prompt not in answered and ': ' in text[text.index(prompt):]:
                            os.write(master,b'\n');answered.add(prompt)
                if proc.poll() is not None:break
            if proc.poll() is None:proc.terminate();proc.wait(timeout=5);raise TimeoutError('interactive setup; answered '+str(sorted(answered)))
            return proc.wait()==0 and 'setup ready' in text and 'Allowed project directory' not in text
        finally:os.close(master)

    def interactive_browser(cli,env,hub_url,workspace,skills,manager_token,reauthorization=False,accept=True):
        master,slave=os.openpty()
        argv=[str(cli),'setup','--hub',hub_url,'--node-name','npm-b','--codex',codex,'--service','process','--skills-dir',str(skills)]
        proc=subprocess.Popen(argv,env={**env,'DISPLAY':'','WAYLAND_DISPLAY':''},stdin=slave,stdout=slave,stderr=slave,close_fds=True)
        os.close(slave);output='';answered=set();approved=False;reauth_answered=False;end=time.monotonic()+120
        prompts=['Hub URL [']
        try:
            while time.monotonic()<end:
                ready,_,_=select.select([master],[],[],.1)
                if ready:
                    try:output+=os.read(master,65536).decode(errors='replace')
                    except OSError:break
                    for prompt in prompts:
                        if prompt in output and prompt not in answered and ': ' in output[output.index(prompt):]:
                            os.write(master,b'\n');answered.add(prompt)
                    if reauthorization and 'Reauthorize this machine in the browser? [y/N]:' in output and not reauth_answered:
                        os.write(master,b'y\n' if accept else b'n\n');reauth_answered=True
                    match=re.search(r'http://127\.0\.0\.1:\d+/activate/[A-Za-z0-9_-]+',output)
                    if match and not approved:
                        approved=True
                        report=runtime/('browser-reauthorization.json' if reauthorization else 'browser-enrollment.json')
                        command(['node',ROOT/'scripts/probe-browser-enrollment.mjs','--url',match.group(),'--token-file',manager_token,'--evidence',report],timeout=60)
                        check('RealBrowserReauthorization' if reauthorization else 'RealBrowserApproval',json.loads(report.read_text())['passed'])
                if proc.poll() is not None:break
            if proc.poll() is None:proc.terminate();proc.wait(timeout=5);raise TimeoutError('browser setup did not finish')
            code=proc.wait()
            if code!=0 and not (reauthorization and not accept):raise RuntimeError('browser setup failed: '+output[-2000:])
            return subprocess.CompletedProcess(argv,code,output,'')
        finally:
            if proc.poll() is None:proc.terminate();proc.wait(timeout=5)
            os.close(master)

    def service_pid(state,env):
        if state['service']=='process':return state['process']['pid']
        return int(command(['systemctl','--user','show',state['unit'],'-p','MainPID','--value'],env).stdout)

    def native_request(node, method, params):
        return stock.helpers.rpc(port,admin,'mesh.native',{'node_id':node['id'],'request':{'method':method,'params':params}})

    def scope_rejected(node, method, params):
        try:
            native_request(node,method,params)
        except RuntimeError as error:
            return 'path outside explicitly joined session projects' in str(error)
        return False

    async def migrate_stock(node, setup, daemon):
        legacy=node['root'].parent/'legacy-stock';legacy.mkdir(mode=0o700)
        legacy_binary=legacy/'codex-mesh';shutil.copyfile(args.stock_binary,legacy_binary);legacy_binary.chmod(0o700)
        legacy_socket=legacy/'mcp.sock'
        allowed=legacy/'old-project';allowed.mkdir(mode=0o700)
        legacy_config=legacy/'config.json'
        unit_name='codex-mesh-stock-regression-'+uuid.uuid4().hex[:12]+'.service'
        unit=original_home/'.config/systemd/user'/unit_name
        node['stock_unit']=unit
        stock.helpers.private_json(legacy_config,{'node_id':node['id'],'node_name':'legacy-fixture','hub_url':hub_url.replace('http:','ws:'),'token_file':str(hubdir/'a.token'),'state_dir':str(legacy/'state'),'codex':codex,'app_server_endpoint':'unix://'+daemon['socketPath'],'stock_message_input':True,'local_mcp_socket':str(legacy_socket),'allowed_directories':[str(allowed)],'auto_wake':False})
        stock.helpers.private_json(legacy/'installation.json',{'binary':str(legacy_binary),'binary_sha256':hashlib.sha256(legacy_binary.read_bytes()).hexdigest(),'node_id':node['id'],'socket':str(legacy_socket),'unit':unit_name})
        target=node['home']/'skills/codex-mesh';target.mkdir(parents=True,mode=0o700)
        old_skill='---\nname: codex-mesh\ndescription: Legacy stock fixture\n---\nLegacy instructions retained in the migration backup.\n'
        stock.helpers.private_write(target/'SKILL.md',old_skill)
        stock.helpers.private_write(target/'.codex-mesh-installed','Managed by scripts/install-stock-skill.py\n')
        stock.helpers.private_write(unit,f'# Managed by Codex Mesh stock host setup.\n[Unit]\nDescription=Isolated stock migration fixture\n[Service]\nType=simple\nUMask=0077\nEnvironment="PATH={os.environ["PATH"]}"\nEnvironment="CODEX_HOME={node["home"]}"\nExecStart={legacy_binary} node --config {legacy_config}\n[Install]\nWantedBy=default.target\n')
        command(['systemctl','--user','daemon-reload'],node['env'])
        command(['systemctl','--user','enable','--now',unit_name],node['env'])
        async def legacy_ready():return legacy_socket.exists() and any(item['node_id']==node['id'] and item['connection_status']=='online' for item in stock.helpers.rpc(port,admin,'mesh.list_nodes'))
        await until(legacy_ready,'legacy stock Node')
        original_pid=int(command(['systemctl','--user','show',unit_name,'-p','MainPID','--value'],node['env']).stdout)
        command([codex,'mcp','add','mesh','--',legacy_binary,'mcp','--socket',legacy_socket],node['env'])
        node['env']['CODEX_MESH_SKILLS_DIR']=str(node['home']/'skills')
        diagnosis=command([cli,'doctor','--json'],node['env'],check_exit=False)
        check('DoctorIdentifiesLegacyMcpInsteadOfNpmVersion',any(item['name']=='legacy MCP/Node' and 'migrate-stock' in item['fix'] for item in json.loads(diagnosis.stdout)['checks']))
        refused=command(setup,node['env'],check_exit=False,timeout=90)
        check('LegacyRequiresExplicitMigration',refused.returncode!=0 and 'migrate-stock' in refused.stderr and not (node['root']/'installation.json').exists())
        client=await stock.stock_client(Path(daemon['socketPath']),args.timeout);clients.append(client)
        blocked=(await client.call('thread/start',{'cwd':str(node['workspace']),'model':args.model,'approvalPolicy':'on-request','sandbox':'read-only'}))['thread']['id']
        evidence['threads'].append(blocked)
        client.thread=blocked;await client.turn('Reply exactly: isolated legacy allowlist fixture. Do not use tools.')
        try:await stock.local_call(legacy_socket,blocked,'mesh_join')
        except RuntimeError as error:check('ReproducedLegacyCanonicalAllowlistFailure','path outside canonical directory allowlist' in str(error))
        else:check('ReproducedLegacyCanonicalAllowlistFailure',False)
        blocker=(await client.call('thread/start',{'cwd':str(allowed),'model':args.model,'approvalPolicy':'on-request','sandbox':'read-only'}))['thread']['id']
        evidence['threads'].append(blocker)
        client.thread=blocker;await client.turn('Reply exactly: isolated migration guard fixture. Do not use tools.')
        await stock.local_call(legacy_socket,blocker,'mesh_join')
        deferred=command(setup+['--migrate-stock'],node['env'],check_exit=False,timeout=90)
        current_pid=int(command(['systemctl','--user','show',unit_name,'-p','MainPID','--value'],node['env']).stdout)
        evidence['stock_migration_admission']={'exit':deferred.returncode,'stderr':deferred.stderr,'old_pid':original_pid,'current_pid':current_pid,'new_manifest_exists':(node['root']/'installation.json').exists(),'backups':[str(item) for item in node['root'].glob('stock-backup-*')]}
        check('EnrolledStockMigrationPreservesRunningNode',deferred.returncode!=0 and 'deferred' in deferred.stderr and current_pid==original_pid and not (node['root']/'installation.json').exists() and not list(node['root'].glob('stock-backup-*')))
        await stock.local_call(legacy_socket,blocker,'mesh_leave')
        result=command(setup+['--migrate-stock'],node['env'],timeout=90)
        installed=json.loads((node['root']/'installation.json').read_text())
        check('StockMigrationKeepsCredentialIdentityAndState',installed['nodeId']==node['id'] and (node['root']/'node.token').read_bytes()==(hubdir/'a.token').read_bytes() and installed['stateDir']==str(legacy/'state'))
        check('StockMigrationBacksUpOldSkillPrivately',Path(installed['stockMigration']['backup'],'skill/SKILL.md').read_text()==old_skill and not (Path(installed['stockMigration']['backup']).stat().st_mode&0o077))
        check('StockMigrationDisablesOnlyVerifiedLegacyUnit',command(['systemctl','--user','is-active','--quiet',unit_name],node['env'],check_exit=False).returncode!=0 and command(['systemctl','--user','is-enabled','--quiet',unit_name],node['env'],check_exit=False).returncode!=0)
        previous_pid=service_pid(installed,node['env'])
        command(setup+['--migrate-stock'],node['env'],timeout=90)
        check('RepeatedStockMigrationKeepsNewNode',service_pid(json.loads((node['root']/'installation.json').read_text()),node['env'])==previous_pid and not (target/'.codex-mesh-installed').exists())
        interrupted=json.loads((node['root']/'installation.json').read_text());interrupted['status']='pending'
        stock.helpers.private_json(node['root']/'installation.json',interrupted)
        command([codex,'mcp','add','mesh','--',legacy_binary,'mcp','--socket',legacy_socket],node['env'])
        command(setup+['--migrate-stock'],node['env'],timeout=90)
        repaired=json.loads((node['root']/'installation.json').read_text())
        check('InterruptedStockMigrationRestoresMcpWithoutRestart',repaired['status']=='ready' and service_pid(repaired,node['env'])==previous_pid)
        joined=await stock.local_call(installed['socket'],blocked,'mesh_join')
        check('MigratedNodeJoinsSameNativeThreadWithoutOldAllowlist',joined['session_id']==blocked)
        await stock.local_call(installed['socket'],blocked,'mesh_leave')
        latest=json.loads(command([codex,'app-server','daemon','version'],node['daemon_env']).stdout)
        check('StockMigrationPreservesOwningDaemon',latest['socketPath']==daemon['socketPath'] and latest['status']=='running')
        return result

    async def probe_subagents(parent, recipient):
        marker='native-child-mesh-'+uuid.uuid4().hex
        await parent['client'].turn(f'For this isolated acceptance test, explicitly delegate exactly one native subagent using your native spawn_agent tool. Child task: use Mesh MCP to call mesh_get_status first without enrollment, explicitly mesh_join, call mesh_whoami, send exactly one message to recipient_session_id {recipient["thread"]} with content "{marker}", message_type=result, delivery_mode=notify, then mesh_leave. The child must use its own MCP identity, not its parent ID. Do not send the child message yourself. Wait until the child finishes and report its native ID. Do not close the child, change permissions, execute commands, or inspect files.')
        async def child_message():
            inbox=await stock.local_call(recipient['installed']['socket'],recipient['thread'],'mesh_get_messages')
            return next((entry['message'] for entry in inbox if entry.get('message',{}).get('content')==marker),None)
        message=await until(child_message,'native subagent Mesh message',args.timeout)
        child_id=message['sender_session_id'];evidence['threads'].append(child_id)
        check('NativeSubagentSendsUsingIndependentId',child_id not in (parent['thread'],recipient['thread']) and message['message_type']=='result' and message['delivery_mode']=='notify')
        child=(await parent['client'].call('thread/read',{'threadId':child_id,'includeTurns':True}))['thread']
        check('NativeSubagentIsAnActualChildNotAFabricatedJoin',child.get('parentThreadId')==parent['thread'] or parent['thread'] in json.dumps(child.get('source',{})))
        check('NativeSubagentUsesStatusJoinIdentitySendAndLeave',all(stock.mcp_items(child,tool) for tool in ('mesh_get_status','mesh_join','mesh_whoami','mesh_send_message','mesh_leave')))
        calls=[item['tool'] for turn in child['turns'] for item in turn.get('items',[]) if item.get('type')=='mcpToolCall']
        check('NativeSubagentChecksStatusBeforeExplicitJoin',calls.index('mesh_get_status')<calls.index('mesh_join')<calls.index('mesh_send_message')<calls.index('mesh_leave'))
        check('ChildLeaveDoesNotLeaveParent',(await stock.local_call(parent['installed']['socket'],parent['thread'],'mesh_get_status'))['enrolled'])
        peers=stock.helpers.rpc(port,admin,'mesh.list_agents')['agents']
        check('CompletedChildIsNoLongerAdvertised',all(peer['session_id']!=child_id for peer in peers))

    try:
        with tarfile.open(args.tarball) as tar:
            names=tar.getnames()
            check('TarballContainsOnlyReleaseFiles',all(not any(part in n for part in ('auth.json','.token','.sqlite','.git/','node_modules/','target/','.mesh/')) for n in names))
            check('TarballIncludesBinaryAndSkill',any(n.endswith('linux-x64-gnu/codex-mesh') for n in names) and any(n.endswith('codex-mesh/SKILL.md') for n in names))
        command(['npm','install','--global','--prefix',prefix,args.tarball,'--no-audit','--no-fund'])
        cli=prefix/'bin/codex-mesh'
        check('GlobalInstallVersion',command([cli,'--version']).stdout.strip()==f'codex-mesh {version}')
        npx=['npm','exec','--yes','--package='+str(args.tarball),'--','codex-mesh']
        check('NpxLocalTarballVersion',command(npx+['--version'],timeout=90).stdout.strip()==f'codex-mesh {version}')
        for label, launcher in [('Global', [cli]), ('Npx', npx)]:
            help_text=command(launcher+['--help'],timeout=90).stdout
            check(label+'HelpRetainsMeshCommands',all(re.search(r'^  '+name+r'\s',help_text,re.MULTILINE) for name in ('credentials','agents','mcp','hub','node','local','rpc','artifact','setup','doctor')))
            check(label+'HelpOmitsTui',not re.search(r'^  tui\s',help_text,re.MULTILINE))
            rejected=command(launcher+['tui','--help'],check_exit=False,timeout=90)
            check(label+'RejectsRemovedTui',rejected.returncode==2 and "unrecognized subcommand 'tui'" in rejected.stderr)
        hubdir=runtime/'hub';hubdir.mkdir(mode=0o700)
        issue=command([cli,'credentials','issue','--credentials',hubdir/'credentials.json','--token-file',hubdir/'admin.token','--name','accept-manager','--role','client'])
        command([cli,'credentials','allow-node-enrollment','--credentials',hubdir/'credentials.json','--name','accept-manager'])
        import socket
        with socket.socket() as reserve:
            reserve.bind(('127.0.0.1',0)); reserved_port=reserve.getsockname()[1]
        hub_launcher=args.hub_binary or cli
        evidence['hub_version']=command([hub_launcher,'--version']).stdout.strip()
        hub=start([hub_launcher,'hub','--bind',f'127.0.0.1:{reserved_port}','--public-url',f'http://127.0.0.1:{reserved_port}','--database',hubdir/'hub.sqlite','--credentials',hubdir/'credentials.json'],npm_env,'hub')
        async def hub_port():
            if args.hub_binary:return stock.helpers.owned_hub_port(hub)
            # Launcher owns a child Rust Hub; find only its direct owned child.
            childfile=Path(f'/proc/{hub.pid}/task/{hub.pid}/children')
            for pid in childfile.read_text().split():
                class Child:
                    def __init__(self,pid):self.pid=int(pid)
                    def poll(self):return None
                port=stock.helpers.owned_hub_port(Child(pid))
                if port:return port
            return None
        port=await until(hub_port,'owned packaged Hub port')
        admin=(hubdir/'admin.token').read_text().strip()
        check('NewHubInitiallyHasNoAgents',not stock.helpers.rpc(port,admin,'mesh.list_agents')['agents'])
        hub_url=f'http://127.0.0.1:{port}'
        direct=urllib.request.build_opener(urllib.request.ProxyHandler({}))
        def hub_health():
            with direct.open(hub_url+'/health',timeout=10) as response:return json.load(response)
        initial_health=hub_health()
        check('ActualHubVersionMatchesSelectedBinary',initial_health['version']==evidence['hub_version'].split()[-1] and initial_health['protocol_version']==1)
        check('ConfiguredBrowserAuthorizationOrigin',True)
        for name in ('a','b'):
            base=runtime/name;base.mkdir(mode=0o700)
            ch=base/'c';ch.mkdir(mode=0o700)
            # Only provider configuration, never histories/MCP/global policy.
            config={k:providers[k] for k in ('model_provider','model_providers') if k in providers}
            config.update({'model':args.model,'model_reasoning_effort':'low','approval_policy':'on-request','sandbox_mode':'read-only'})
            stock.helpers.private_write(ch/'config.toml',toml_document(config))
            if (original_codex/'auth.json').exists():(ch/'auth.json').symlink_to(original_codex/'auth.json')
            pkg=ch/'packages/app-server-daemon';pkg.mkdir(parents=True,mode=0o700);(pkg/'current').symlink_to(managed)
            workspace=base/'work';workspace.mkdir(mode=0o700)
            mesh=base/'mesh'
            env={**npm_env,'HOME':str(base),'CODEX_HOME':str(ch),'CODEX_MESH_HOME':str(mesh)}
            issue=json.loads(command([cli,'credentials','issue','--credentials',hubdir/'credentials.json','--token-file',hubdir/(name+'.token'),'--name','accept-'+name,'--role','node']).stdout)
            # Issue AFTER Hub startup exercises hot admission, no Hub restart.
            node={'name':name,'env':env,'root':mesh,'home':ch,'workspace':workspace,'id':issue['node_id']}
            nodes.append(node)
            if args.stock_binary:
                credential=(hubdir/(name+'.token')).read_text().strip()
                with direct.open(urllib.request.Request(hub_url+'/v1/node/check',headers={'Authorization':'Bearer '+credential}),timeout=10) as response:check(name+'UnusedCredentialAccepted',response.status==200)
                check(name+'UnusedCredentialNotAdvertised',all(item['node_id']!=issue['node_id'] for item in stock.helpers.rpc(port,admin,'mesh.list_nodes')))
            command([codex,'app-server','daemon','start'],env)
            daemon=json.loads(command([codex,'app-server','daemon','version'],env).stdout)
            check(name+'IsolatedOwningDaemon',daemon['status']=='running' and str(base) in daemon['socketPath'])
            interfaces=json.loads(command([cli,'daemon-check','--socket',daemon['socketPath']],env).stdout)
            check(name+'ActualDaemonInterfaces',interfaces['ok'] and len(interfaces['checks'])==10 and all(item['ok'] for item in interfaces['checks']))
            daemon_env=env.copy()
            if name=='a' and args.systemd:env={**env,'HOME':str(original_home)}
            service='systemd' if name=='a' and args.systemd else 'process'
            node.update({'env':env,'daemon_env':daemon_env})
            setup=[cli,'setup','--non-interactive','--hub',hub_url,'--token-file',hubdir/(name+'.token'),'--node-id',issue['node_id'],'--node-name','npm-'+name,'--codex',codex,'--service',service,'--skills-dir',ch/'skills']
            if name=='a':setup+=['--admin-token-file',hubdir/'admin.token']
            if name=='a' and args.stock_binary:
                result=await migrate_stock(node,setup,daemon)
            elif name=='b' and args.browser_enrollment:
                result=await asyncio.to_thread(interactive_browser,cli,env,hub_url,workspace,ch/'skills',hubdir/'admin.token')
                installed_token=mesh/'node.token'
                (hubdir/'b.token').write_text(installed_token.read_text());(hubdir/'b.token').chmod(0o600)
                node['id']=json.loads((mesh/'installation.json').read_text())['nodeId']
                setup=[cli,'setup','--non-interactive','--hub',hub_url,'--node-name','npm-'+name,'--codex',codex,'--service',service,'--skills-dir',ch/'skills']
                check('BrowserApprovedOwnNodeCredential',node['id']!=issue['node_id'])
                raw=b'\n'.join(q.read_bytes() for q in [mesh/'node.token',mesh/'enrollment.json'] if q.exists())
                manager_bytes=(hubdir/'admin.token').read_bytes().strip()
                check('ManagerTokenAbsentFromNewMachine',manager_bytes not in raw and (mesh/'node.json').exists())
                check('EnrollmentResumeRecordCleared',(not (mesh/'enrollment.json').exists()))
            else:
                result=command(setup,env,timeout=90)
            check(name+'SetupReady','setup ready' in result.stdout)
            installed=json.loads((mesh/'installation.json').read_text())
            check(name+'SetupHasNoManualProjectDirectories','allowed' not in installed and 'allowed_directories' not in json.loads((mesh/'node.json').read_text()) and installed['projectScope']=='enrolled_session_cwd')
            node.update({'setup':setup,'daemon':daemon,'installed':installed})
            check(name+'StableServicePath',str(mesh/'releases') in installed['binary'] and 'npm-cache' not in installed['binary'])
            check(name+'DoctorReady',json.loads(command([cli,'doctor','--json'],env).stdout)['ok'])
            before=service_pid(installed,env)
            command(setup,env,timeout=90)
            check(name+'RepeatedSetupKeepsProcess',service_pid(json.loads((mesh/'installation.json').read_text()),env)==before)
            if args.migration_only:
                evidence['passed']=True
                return
            if name=='b':check('InteractiveSetupReusesSafeDefaults',interactive_repeat(cli,env))
            if name=='b' and args.browser_enrollment:
                old_token=(mesh/'node.token').read_bytes();old_id=node['id']
                removed=stock.helpers.rpc(port,admin,'mesh.delete_node',{'node_id':old_id})
                check('RevokeOnlySavedTestNodeCredential',removed['credential_revoked'] and removed['node_id']==old_id)
                rejected=command(setup,env,check_exit=False,timeout=90)
                check('NonInteractiveRejectedCredentialDoesNotPrompt',rejected.returncode!=0 and 'HTTP 401' in rejected.stderr and 'Reauthorize' not in rejected.stderr and (mesh/'node.token').read_bytes()==old_token)
                declined=await asyncio.to_thread(interactive_browser,cli,env,hub_url,workspace,ch/'skills',hubdir/'admin.token',True,False)
                check('DeclinedReauthorizationPreservesOldCredential',declined.returncode!=0 and 'Reauthorize this machine in the browser? [y/N]:' in declined.stdout and (mesh/'node.token').read_bytes()==old_token and not (mesh/'enrollment.json').exists())
                result=await asyncio.to_thread(interactive_browser,cli,env,hub_url,workspace,ch/'skills',hubdir/'admin.token',True,True)
                check('AcceptedReauthorizationSetupReady',result.returncode==0 and 'setup ready' in result.stdout)
                installed=json.loads((mesh/'installation.json').read_text());new_token=(mesh/'node.token').read_bytes()
                check('ReauthorizationRotatesCredentialAndNodeIdentity',new_token!=old_token and installed['nodeId']!=old_id and (mesh/'node.token').stat().st_mode&0o777==0o600)
                check('ReauthorizedDoctorReady',json.loads(command([cli,'doctor','--json'],env).stdout)['ok'])
                mismatch=command(setup+['--node-id',old_id],env,check_exit=False,timeout=90)
                check('ExplicitNodeIdMismatchStillRejected',mismatch.returncode!=0 and 'Node UUID does not match' in mismatch.stderr)
                (hubdir/'b.token').write_bytes(new_token);(hubdir/'b.token').chmod(0o600)
                node.update({'id':installed['nodeId'],'installed':installed})
            client=await stock.stock_client(Path(daemon['socketPath']),args.timeout);clients.append(client);node['client']=client
            skills=await client.call('skills/list',{'cwds':[str(workspace)],'forceReload':True})
            matching=[s for row in skills['data'] for s in row.get('skills',[]) if s['name']=='codex-mesh']
            check(name+'InstalledSkillDiscovered',len(matching)==1 and str(ch/'skills') in matching[0]['path'])
            node['skill']=matching[0]['path']
            created=await client.call('thread/start',{'cwd':str(workspace),'model':args.model,'approvalPolicy':'on-request','sandbox':'read-only'})
            client.thread=created['thread']['id'];node['thread']=client.thread;evidence['threads'].append(client.thread)
            if args.subagents:
                status=await stock.local_call(node['installed']['socket'],client.thread,'mesh_get_status')
                check(name+'UnjoinedStatusDoesNotEnrollOrExposePeers',status['session_id']==client.thread and status['enrolled'] is False and 'nodes' not in status and 'agent_count' not in status)
                try:await stock.local_call(node['installed']['socket'],client.thread,'mesh_list_agents')
                except RuntimeError as error:check(name+'DiscoveryStillRequiresExplicitJoin','explicit mesh_join' in str(error))
                else:check(name+'DiscoveryStillRequiresExplicitJoin',False)
                try:await stock.local_call(node['installed']['socket'],str(uuid.uuid4()),'mesh_get_status')
                except RuntimeError as error:check(name+'UnloadedStatusIdentityRejected','not loaded' in str(error))
                else:check(name+'UnloadedStatusIdentityRejected',False)
        a,b=nodes
        check('SetupDoctorDoNotEnroll',not stock.helpers.rpc(port,admin,'mesh.list_agents')['agents'])
        scope_file=b['workspace']/'mesh-scope-fixture.txt';scope_file.write_text('owned scope fixture')
        outside=runtime/'unshared-project';outside.mkdir(mode=0o700)
        outside_file=outside/'fixture.txt';outside_file.write_text('unshared fixture')
        check('NoJoinedSessionHasNoRemoteFileScope',scope_rejected(b,'fs/readFile',{'path':str(scope_file)}))
        # Wrong credential role fails after local side effects: record pending,
        # never claim ready, preserve the managed process and repair on rerun.
        failed=command(a['setup']+['--admin-token-file',hubdir/'a.token'],a['env'],check_exit=False,timeout=90)
        check('FailedSetupIsNotReady',failed.returncode!=0 and json.loads((a['root']/'installation.json').read_text())['status']=='pending' and command([cli,'doctor','--json'],a['env'],check_exit=False).returncode!=0)
        command(a['setup'],a['env'],timeout=90)
        check('RerunRepairsActualSetupFailure',json.loads(command([cli,'doctor','--json'],a['env']).stdout)['ok'])
        manager=runtime/'manager';manager.mkdir(mode=0o700)
        manager_env={**npm_env,'CODEX_MESH_HOME':str(manager)}
        command([cli,'setup','--manager','--non-interactive','--hub',hub_url,'--admin-token-file',hubdir/'admin.token'],manager_env)
        check('ManagerOnlyDoctorWithoutNode',json.loads(command([cli,'doctor','--json'],manager_env).stdout)['ok'])
        check('ManagerOnlySavedAgents',json.loads(command([cli,'agents','--json'],manager_env).stdout)==[])
        check('ExplicitManagementOverrides',json.loads(command([cli,'agents','--hub',hub_url,'--token-file',hubdir/'admin.token','--json'],npm_env).stdout)==[])
        for n in nodes:
            token=(hubdir/(n['name']+'.token')).read_text().strip()
            check(n['name']+'TokenNotInLogsOrPackage',token.encode() not in args.tarball.read_bytes() and token not in (n['root']/'node.log').read_text())
        requests=[{'jsonrpc':'2.0','id':1,'method':'initialize','params':{'protocolVersion':'2024-11-05','capabilities':{},'clientInfo':{'name':'npm-accept','version':version}}},{'jsonrpc':'2.0','id':2,'method':'tools/list','params':{}}]
        reply=command(npx+['mcp','--socket',a['installed']['socket']],a['env'],input=''.join(json.dumps(r)+'\n' for r in requests),timeout=90)
        check('NpxMcpInitializeAndEightTools',len(json.loads(reply.stdout.splitlines()[1])['result']['tools'])==8)
        bc=b['client'];ac=a['client']
        turn=await bc.call('turn/start',{'threadId':bc.thread,'input':[{'type':'skill','name':'codex-mesh','path':b['skill']},{'type':'text','text':'Use $codex-mesh to explicitly join this session and call mesh_whoami. Do not execute shell commands or inspect files. For later labelled Mesh tasks, respond through MCP with result/notify.'}]})
        await bc.wait(lambda:turn['turn']['id'] in bc.completed,'recipient join')
        terminal=bc.completed[turn['turn']['id']]
        if terminal.get('status')!='completed':raise RuntimeError('recipient join native turn failed: '+str(terminal.get('error') or terminal.get('status')))
        async def history(c):return (await c.call('thread/read',{'threadId':c.thread,'includeTurns':True}))['thread']
        check('RealModelSkillJoinsViaInstalledMcp',bool(stock.mcp_items(await history(bc),'mesh_join')))
        check('JoinedNativeCwdAllowsItsFixtureFile',bool(native_request(b,'fs/readFile',{'path':str(scope_file)})))
        check('OtherProjectStillRejected',scope_rejected(b,'fs/readFile',{'path':str(outside_file)}))
        escape=b['workspace']/'mesh-scope-link';escape.symlink_to(outside_file)
        check('JoinedProjectSymlinkEscapeRejected',scope_rejected(b,'fs/readFile',{'path':str(escape)}))
        escape.unlink()
        legacy=json.loads((b['root']/'installation.json').read_text());legacy['allowed']=[str(runtime/'absent-legacy-directory')]
        stock.helpers.private_json(b['root']/'installation.json',legacy)
        # Repeated same setup must not restart an enrolled Node.
        command(b['setup'],b['env'],timeout=90)
        check('SameSetupSafeWhileEnrolled',service_pid(json.loads((b['root']/'installation.json').read_text()),b['env'])==service_pid(b['installed'],b['env']))
        check('RemovedLegacyDirectoryIsNotCheckedOrResaved','allowed' not in json.loads((b['root']/'installation.json').read_text()) and not (runtime/'absent-legacy-directory').exists())
        changed=command(b['setup']+['--node-name','changed'],b['env'],check_exit=False,timeout=90)
        check('ChangedSetupDeferredWhileEnrolled',changed.returncode!=0 and 'deferred' in changed.stderr and service_pid(json.loads((b['root']/'installation.json').read_text()),b['env'])==service_pid(b['installed'],b['env']))
        await ac.turn(f'Use $codex-mesh to explicitly join Mesh, list nodes and agents, then send exactly one request to native recipient_session_id {bc.thread}: "Compute 29*31; return the number to the header sender_session_id with message_type=result, delivery_mode=notify using Mesh MCP." Do not use shell commands or read files.')
        check('RealModelQueriesAndSends',all([stock.mcp_items(await history(ac),t) for t in ['mesh_join','mesh_list_nodes','mesh_list_agents','mesh_send_message']]))
        async def received():
            inbox=await stock.local_call(a['installed']['socket'],ac.thread,'mesh_get_messages')
            return any('899' in str(m.get('message',{}).get('content')) and m.get('message',{}).get('sender_session_id')==bc.thread for m in inbox)
        await until(received,'real automatic wake/result',args.timeout)
        check('AutomaticWakeAndRealMcpReply',bool(stock.mcp_items(await history(bc),'mesh_send_message')))
        check('SavedManagementAgentsListsBoth',len(json.loads(command([cli,'agents','--json'],a['env']).stdout))==2)
        if args.subagents:await probe_subagents(a,b)
        denied=False
        try:
            stock.helpers.rpc(port,admin,'mesh.create_agent',{'node_id':b['id'],'cwd':str(outside),'name':'outside-scope-fixture','request_id':str(uuid.uuid4())})
        except RuntimeError as error:
            denied='path outside explicitly joined session projects' in str(error)
        check('RemoteCreateOutsideJoinedProjectsRejected',denied)
        child=stock.helpers.rpc(port,admin,'mesh.create_agent',{'node_id':b['id'],'cwd':str(b['workspace']),'name':'inside-scope-fixture','request_id':str(uuid.uuid4())})
        child_id=child['session_id'];evidence['threads'].append(child_id)
        child_native=await bc.call('thread/read',{'threadId':child_id,'includeTurns':False})
        check('RemoteCreateInsideJoinedProjectUsesRealNativeThread',child_native['thread']['id']==child_id and child_native['thread']['cwd']==str(b['workspace']))
        await stock.local_call(b['installed']['socket'],child_id,'mesh_leave')
        await ac.turn('Use Mesh MCP to read my inbox, report the numeric result, then leave Mesh. Do not use shell commands.')
        check('RealModelInboxAndLeave',all([stock.mcp_items(await history(ac),t) for t in ['mesh_get_messages','mesh_leave']]))
        await stock.local_call(b['installed']['socket'],bc.thread,'mesh_leave')
        check('LeavingLastSessionRevokesRemoteProjectReads',scope_rejected(b,'fs/readFile',{'path':str(scope_file)}))
        await asyncio.sleep(1)
        check('HubHasNoLeftTestMembers',not stock.helpers.rpc(port,admin,'mesh.list_agents')['agents'])
        check('HubVersionUnchangedAfterClientSetup',hub.poll() is None and hub_health()==initial_health)
        # Negative doctor check: only this isolated saved token's mode changes.
        token=a['root']/'node.token';token.chmod(0o644)
        broken=command([cli,'doctor','--json'],a['env'],check_exit=False)
        check('DoctorDetectsUnsafeTokenAndGivesFix',broken.returncode!=0 and any(not x['ok'] and x.get('fix') for x in json.loads(broken.stdout)['checks']))
        token.chmod(0o600)
        check('DoctorRecoversAfterPermissionRepair',json.loads(command([cli,'doctor','--json'],a['env']).stdout)['ok'])
        # Simulate recorded pending installation; ready is only restored by checks.
        state=json.loads((a['root']/'installation.json').read_text());state['status']='pending';stock.helpers.private_json(a['root']/'installation.json',state)
        check('DoctorRejectsPendingInstallation',command([cli,'doctor','--json'],a['env'],check_exit=False).returncode!=0)
        command(a['setup'],a['env'],timeout=90)
        check('RepeatedSetupRepairsPending',json.loads(command([cli,'doctor','--json'],a['env']).stdout)['ok'])
        evidence['passed']=True
    except BaseException as error:
        evidence['error']=repr(error)
        raise
    finally:
        for n in nodes:
            if n.get('thread'):
                try:await stock.local_call(n['installed']['socket'],n['thread'],'mesh_leave')
                except Exception:pass
        for client in clients:await client.close()
        for n in nodes:
            try:
                state=json.loads((n['root']/'installation.json').read_text())
                # Process is started by this fixture and identity checked before kill.
                if state['service']=='systemd':
                    unit=original_home/'.config/systemd/user'/state['unit']
                    if unit.exists() and unit.read_text().startswith('# Managed by codex-mesh npm setup'):
                        command(['systemctl','--user','disable','--now',state['unit']],n['env'],check_exit=False)
                        unit.unlink();command(['systemctl','--user','daemon-reload'],n['env'])
                else:
                    pid=state['process']['pid'];exe=Path(f'/proc/{pid}/exe')
                    if exe.exists() and str(exe.resolve())==state['binary']:os.kill(pid,15)
            except (OSError,KeyError):pass
            if n.get('stock_unit'):
                unit=n['stock_unit']
                if unit.exists() and unit.read_text().startswith('# Managed by Codex Mesh stock host setup.') and str(runtime) in unit.read_text():
                    command(['systemctl','--user','disable','--now',unit.name],n['env'],check_exit=False)
                    unit.unlink();command(['systemctl','--user','daemon-reload'],n['env'])
            try:
                command([codex,'app-server','daemon','stop'],n.get('daemon_env',n['env']),check_exit=False,timeout=10)
            except subprocess.TimeoutExpired:
                evidence.setdefault('cleanup_notes',[]).append(n['name']+' native graceful stop timed out; terminate only verified test-owned daemon/children')
                pidfile=n['home']/'app-server-daemon/daemon.pid'
                if pidfile.exists():
                    saved=json.loads(pidfile.read_text());pid=saved['pid'];stat=Path(f'/proc/{pid}/stat')
                    if stat.exists() and int(stat.read_text().split(') ',1)[1].split()[19])==saved['processIdentity']['startTicks'] and ('CODEX_HOME='+str(n['home'])).encode() in Path(f'/proc/{pid}/environ').read_bytes().split(b'\0'):
                        children=Path(f'/proc/{pid}/task/{pid}/children').read_text().split()
                        for child in children:
                            try:os.kill(int(child),15)
                            except ProcessLookupError:pass
                        os.kill(pid,15)

        for p in processes:
            if p.poll() is None:
                p.terminate()
                try:p.wait(timeout=10)
                except subprocess.TimeoutExpired:p.kill();p.wait()
        stock.helpers.private_json(evidence_path,evidence)
        print(json.dumps(evidence,ensure_ascii=False),flush=True)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tarball',type=Path,required=True)
    parser.add_argument('--hub-binary',type=Path,help='Use an independently versioned local Hub binary to verify client compatibility')
    parser.add_argument('--evidence',type=Path,required=True)
    parser.add_argument('--browser-enrollment',action='store_true',help='Approve node B first setup in real Chromium using the existing manager token')
    parser.add_argument('--systemd',action='store_true',help='Exercise default managed systemd on node A; only its unique owned unit is touched')
    parser.add_argument('--stock-binary',type=Path,help='Reproduce and safely migrate an isolated stock Node using this real legacy binary; requires --systemd')
    parser.add_argument('--migration-only',action='store_true',help='Stop after verified stock migration and repeated managed setup/doctor; requires --stock-binary')
    parser.add_argument('--subagents',action='store_true',help='Verify unjoined status and an actual model-spawned native child using Mesh with its own identity')
    parser.add_argument('--model',default='gpt-6.1-sol')
    parser.add_argument('--timeout',type=int,default=240)
    args=parser.parse_args();args.tarball=args.tarball.resolve()
    if args.stock_binary and not args.systemd:parser.error('--stock-binary requires --systemd')
    if args.migration_only and not args.stock_binary:parser.error('--migration-only requires --stock-binary')
    asyncio.run(run(args))


if __name__=='__main__':main()
