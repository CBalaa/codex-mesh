import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import net from 'node:net';
import http from 'node:http';
import https from 'node:https';
import crypto from 'node:crypto';
import {spawn, spawnSync, execFileSync} from 'node:child_process';
import {createInterface} from 'node:readline/promises';
import {browserEnrollment, pendingEnrollment} from './enrollment.mjs';
import {daemonCapabilities, validateHubCompatibility} from './compatibility.mjs';
import {readStockInstall, backupStockInstall, verifyStockUnit, isStockSkill, matchesStockMcp} from './stock-install.mjs';

const marker='Managed by codex-mesh npm setup';
const home=()=>path.resolve(process.env.CODEX_MESH_HOME || path.join(os.homedir(),'.local/share/codex-mesh/npm'));
const json=p=>JSON.parse(fs.readFileSync(p,'utf8'));
const hash=p=>crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
function privateDir(p) {
  if(/[\r\n\0]/.test(p))throw new Error('Control characters are not allowed in managed paths');
  fs.mkdirSync(p,{recursive:true,mode:0o700});
  const s=fs.lstatSync(p);
  if(!s.isDirectory() || s.isSymbolicLink() || s.uid!==process.getuid() || (s.mode&0o077)) throw new Error(`Private owned directory required (chmod 700): ${p}`);
}
function privateFile(p) {
  const s=fs.lstatSync(p);
  if(!s.isFile() || s.isSymbolicLink() || s.uid!==process.getuid() || (s.mode&0o077)) throw new Error(`Private owned regular file required (chmod 600): ${p}`);
}
function write(p,value) {
  if(fs.existsSync(p) && fs.lstatSync(p).isSymbolicLink()) throw new Error(`Refusing symlink: ${p}`);
  const tmp=p+'.new-'+crypto.randomUUID();
  fs.writeFileSync(tmp,typeof value==='string'?value:JSON.stringify(value,null,2)+'\n',{mode:0o600,flag:'wx'});fs.renameSync(tmp,p);
}
function readToken(p) {
  privateFile(p);const t=fs.readFileSync(p,'utf8').trim();
  if(t.length<32 || t.length>256 || /[\r\n]/.test(t)) throw new Error(`Invalid credential file: ${p}`);
  return t;
}
function hubUrl(value) {
  const u=new URL(value);
  if(u.username || u.password || u.search || u.hash || (u.pathname!=='/' && u.pathname!=='')) throw new Error('Hub URL must be an origin without credentials/query/path');
  if(!['https:','wss:'].includes(u.protocol) && !(['http:','ws:'].includes(u.protocol) && ['localhost','127.0.0.1','[::1]'].includes(u.hostname))) throw new Error('Use verified HTTPS/WSS or loopback HTTP/WS through an authenticated SSH tunnel');
  return u.origin;
}
function httpHub(hub) {return hub.replace(/^ws:/,'http:').replace(/^wss:/,'https:');}
async function request(hub,endpoint,token,body) {
  // Direct core HTTP(S) sockets never send credentials to ambient proxy variables.
  const url=new URL(httpHub(hub)+endpoint);
  const response=await new Promise((resolve,reject)=>{
    const transport=url.protocol==='https:'?https:http;
    const directAgent=new transport.Agent({keepAlive:false,proxyEnv:{}});
    const req=transport.request(url,{agent:directAgent,method:body?'POST':'GET',headers:{...(token?{authorization:'Bearer '+token}:{}),...(body?{'content-type':'application/json'}:{})}},res=>{
      let bytes=0,text='';res.setEncoding('utf8');res.on('data',chunk=>{bytes+=Buffer.byteLength(chunk);if(bytes>1024*1024){req.destroy(new Error('Hub response exceeds limit'));return;}text+=chunk;});res.on('end',()=>resolve({status:res.statusCode,text}));res.on('error',reject);
    });
    req.setTimeout(10000,()=>req.destroy(new Error('Hub request timed out')));req.on('error',()=>reject(new Error('Hub connection failed; check URL, tunnel and certificate')));
    req.end(body?JSON.stringify(body):undefined);
  });
  if(response.status<200||response.status>=300) {const error=new Error(`Hub authentication/connectivity failed (HTTP ${response.status}); check tunnel, Hub and credential role`);error.status=response.status;throw error;}
  const result=JSON.parse(response.text);if(result.error) throw new Error('Hub rejected operation; check credential role/grants');return result;
}
export function shouldOfferReauthorization(error,o) {
  return error.status===401&&!o.nonInteractive&&!o.tokenFile;
}
async function managementHubCheck(hub,token,version,id) {
  validateHubCompatibility(await request(hub,'/health'),version);
  await request(hub,'/v1/rpc',token,{id,method:'mesh.list_agents',params:{limit:1}});
}
function command(program,args,options={}) {
  const r=spawnSync(program,args,{encoding:'utf8',timeout:15000,...options});
  if(r.error || r.status!==0) throw new Error(`Command failed: ${path.basename(program)} ${args.slice(0,2).join(' ')}; check program/service configuration`);
  return r.stdout.trim();
}
function absoluteProgram(program) {
  if(program.includes('/')) return fs.realpathSync(program);
  for(const dir of (process.env.PATH||'').split(path.delimiter)) {
    const p=path.join(dir,program);try{fs.accessSync(p,fs.constants.X_OK);return fs.realpathSync(p);}catch{}
  }throw new Error(`Cannot find ${program}; install ordinary Codex and place it on PATH`);
}
export function daemon(codex,socketOverride) {
  const d=JSON.parse(command(codex,['app-server','daemon','version']));
  if(!socketOverride && (d.status!=='running' || !d.socketPath)) throw new Error('Codex owning daemon is not running; start it with your normal Codex workflow, then rerun setup');
  const socket=path.resolve(socketOverride||d.socketPath);
  const advertised=fs.lstatSync(socket),resolved=fs.realpathSync(socket),s=fs.statSync(resolved);
  const parents=[path.dirname(socket),path.dirname(resolved)].map(p=>fs.statSync(p));
  if(advertised.uid!==process.getuid() || !s.isSocket() || s.uid!==process.getuid() || (s.mode&0o077) || parents.some(p=>!p.isDirectory()||p.uid!==process.getuid()||(p.mode&0o077))) throw new Error('Owning daemon socket/rendezvous directories must be private and owned by this user');
  const v=d.appServerVersion||d.managedCodexVersion||'';
  return {socket,version:v,cli:command(codex,['--version'])};
}
export function localHealth(socket) {
  return new Promise((resolve,reject)=>{
    const c=net.createConnection(socket);let text='';
    c.setTimeout(3000);c.on('connect',()=>c.write(JSON.stringify({op:'health'})+'\n'));
    c.on('data',b=>{text+=b;if(text.length>65536){c.destroy();reject(new Error('Invalid Node health response'));}else if(text.includes('\n')){c.end();try{const r=JSON.parse(text.split('\n')[0]);if(r.error){const error=new Error('Node health rejected');if(r.error==='native thread ID required')error.code='MESH_HEALTH_UNSUPPORTED';throw error;}resolve(r.result);}catch(e){reject(e);}}});
    c.on('timeout',()=>{c.destroy();reject(new Error('Node health timeout'));});c.on('error',reject);c.on('end',()=>{if(!text)reject(new Error('Node health response missing'));});
  });
}
function localMembership(state,context,flag) {
  return JSON.parse(command(context.binary,['node-state','--config',state.nodeConfig,...(flag?[flag]:[])],{timeout:20000}));
}
export function verifyUpgrade(health,membership,resetNode=false) {
  if(health.node_id!==membership.node_id||!Number.isSafeInteger(health.active_count)||health.active_count<0||!Number.isSafeInteger(membership.enrolled_count)||membership.enrolled_count<0||!Array.isArray(membership.sessions)||membership.sessions.length!==membership.enrolled_count)throw new Error('Cannot verify local Node membership; the running Node was not restarted.');
  if(health.active_count||membership.enrolled_count&&!resetNode) {
    const sessions=membership.sessions.map(session=>session.session_id).join(', ');
    throw new Error(`Upgrade/configuration deferred: ${membership.enrolled_count} enrolled session(s), ${health.active_count} active session(s) on the local Node.${sessions?' Enrolled native thread IDs: '+sessions+'.':''} Leave Mesh in those original sessions, then rerun setup. Deleting the Node on the website or leaving a new session does not clear local membership. To deliberately detach all old memberships, run setup --reset-node; it requires idle native sessions and preserves a Mesh state backup. The running Node was not restarted.`);
  }
}
function procInfo(pid) {
  try {
    const stat=fs.readFileSync(`/proc/${pid}/stat`,'utf8');
    return {exe:fs.readlinkSync(`/proc/${pid}/exe`),start:stat.slice(stat.lastIndexOf(')')+2).split(' ')[19],cmd:fs.readFileSync(`/proc/${pid}/cmdline`,'utf8').split('\0')};
  } catch {return null;}
}
function ownedProcess(saved) {
  if(!saved?.pid)return false;const current=procInfo(saved.pid);
  return current && current.exe===saved.binary && current.start===saved.start && current.cmd.includes(saved.configPath);
}
function managedUnitPath(state) {return path.join(os.homedir(),'.config/systemd/user',state.unit);}
function serviceAlive(state) {
  if(state.service==='process')return !!ownedProcess(state.process);
  return spawnSync('systemctl',['--user','is-active','--quiet',state.unit],{timeout:5000}).status===0;
}
async function stopService(state) {
  if(state.service==='systemd') {
    const unit=managedUnitPath(state);
    if(state.stockSource) {
      verifyStockUnit(state.stockMigration);
      const pid=Number(command('systemctl',['--user','show',state.unit,'--property=MainPID','--value']));
      const current=pid&&procInfo(pid);
      if(pid&&(!current||current.exe!==fs.realpathSync(state.binary)||!current.cmd.includes(state.nodeConfig)))throw new Error('Legacy Node process ownership does not match; refusing to stop it');
    } else if(!fs.readFileSync(unit,'utf8').startsWith('# '+marker))throw new Error('Refusing to stop an unmanaged service');
    command('systemctl',['--user','stop',state.unit]);
  } else if(ownedProcess(state.process)) {
    process.kill(state.process.pid,'SIGTERM');
    for(let i=0;i<30&&ownedProcess(state.process);i++)await pause(100);
    if(ownedProcess(state.process))throw new Error('Managed Node did not stop; no force kill attempted');
  }
}
async function startService(state) {
  if(state.service==='systemd') {
    const unitPath=managedUnitPath(state);fs.mkdirSync(path.dirname(unitPath),{recursive:true});
    if(fs.existsSync(unitPath)&&!fs.readFileSync(unitPath,'utf8').startsWith('# '+marker))throw new Error('Refusing unmanaged service unit');
    const q=s=>'"'+s.replace(/%/g,'%%').replace(/\\/g,'\\\\').replace(/"/g,'\\"')+'"';
    write(unitPath,`# ${marker}\n[Unit]\nDescription=Codex Mesh ordinary daemon bridge\n[Service]\nType=simple\nUMask=0077\nEnvironment=${q('PATH='+process.env.PATH)}\nExecStart=${q(state.binary)} node --config ${q(state.nodeConfig)}\nRestart=on-failure\nRestartSec=3\nStandardOutput=append:${state.root}/node.log\nStandardError=append:${state.root}/node.log\n[Install]\nWantedBy=default.target\n`);
    command('systemctl',['--user','daemon-reload']);command('systemctl',['--user','enable','--now',state.unit]);
  } else {
    const log=fs.openSync(path.join(state.root,'node.log'),'a',0o600);
    const child=spawn(state.binary,['node','--config',state.nodeConfig],{detached:true,stdio:['ignore',log,log]});
    await new Promise((resolve,reject)=>{child.once('spawn',resolve);child.once('error',reject);});child.unref();fs.closeSync(log);
    let info;for(let i=0;i<20;i++){info=procInfo(child.pid);if(info?.exe===state.binary)break;await pause(50);}
    if(info?.exe!==state.binary)throw new Error('Managed Node failed to launch; inspect private node.log');
    state.process={pid:child.pid,binary:state.binary,start:info.start,configPath:state.nodeConfig};
    write(path.join(state.root,'installation.json'),state);
  }
  for(let i=0;i<100;i++) {
    try{const h=await localHealth(state.socket);if(h.node_id===state.nodeId&&h.hub_connected&&h.version===state.version)return;}catch{}
    if(!serviceAlive(state))throw new Error('Managed Node exited; inspect private node.log, fix configuration and rerun setup');
    await pause(200);
  }throw new Error('Node not connected after startup; inspect private node.log and rerun setup');
}
function options(args) {
  const o={};
  const names={'--hub':'hub','--token-file':'tokenFile','--node-token-file':'tokenFile','--admin-token-file':'adminTokenFile','--node-id':'nodeId','--node-name':'nodeName','--codex':'codex','--daemon-socket':'daemonSocket','--service':'service','--skills-dir':'skillsDir'};
  for(let i=0;i<args.length;i++){
    const a=args[i];if(a==='--skip-daemon-version-check'||a==='--check-daemon-version'){if(o.skipDaemonVersionCheck!==undefined)throw new Error('Choose only one daemon version policy flag');o.skipDaemonVersionCheck=a==='--skip-daemon-version-check';continue;}if(['--non-interactive','--manager','--help','--json','--reset-node','--migrate-stock'].includes(a)){o[a.slice(2).replace(/-([a-z])/g,(_,c)=>c.toUpperCase())]=true;continue;}
    if(!names[a]||!args[i+1]||args[i+1].startsWith('--'))throw new Error(`Unknown or missing option ${a}; see codex-mesh setup --help`);
    o[names[a]]=args[++i];
  }return o;
}
function safeManagedSkill(state,source) {
  const target=path.join(state.skillsDir,'codex-mesh');
  if(fs.existsSync(target) && (fs.lstatSync(target).isSymbolicLink() || !fs.existsSync(path.join(target,'.codex-mesh-npm'))))throw new Error(`Refusing to replace an unmanaged Skill: ${target}; move it aside explicitly then rerun setup`);
  fs.mkdirSync(state.skillsDir,{recursive:true});fs.mkdirSync(target,{recursive:true});
  fs.cpSync(source,target,{recursive:true});write(path.join(target,'.codex-mesh-npm'),marker+'\n');
}
function mcp(codex) {
  const r=spawnSync(codex,['mcp','get','mesh','--json'],{encoding:'utf8',timeout:10000});
  if(r.status!==0)return null;try{return JSON.parse(r.stdout);}catch{throw new Error('Cannot parse existing Mesh MCP registration');}
}
function matchesMcp(m,state) {return m?.enabled!==false&&m?.transport?.type==='stdio'&&m.transport.command===state.binary&&JSON.stringify(m.transport.args)===JSON.stringify(['mcp','--socket',state.socket]);}
async function setup(o,context) {
  const root=home();privateDir(root);
  const lock=path.join(root,'setup.lock');let fd;
  try{fd=fs.openSync(lock,'wx',0o600);fs.writeFileSync(fd,JSON.stringify({pid:process.pid,start:procInfo(process.pid)?.start}));}
  catch{
    let prior;try{prior=json(lock);}catch{}
    if(prior?.pid&&procInfo(prior.pid)?.start===prior.start)throw new Error('Another setup is running');
    throw new Error(`Interrupted setup lock; verify no setup is running, remove ${lock}, and rerun (pending state is repairable)`);
  }
  try {
    const file=path.join(root,'installation.json');let old=fs.existsSync(file)?json(file):null;
    if(o.migrateStock&&(o.manager||old&&!old.stockMigration))throw new Error('--migrate-stock requires a verified legacy stock Node or its saved npm migration');
    if(o.nonInteractive&&!o.manager&&!o.migrateStock&&!o.tokenFile&&!fs.existsSync(path.join(root,'node.token'))&&!pendingEnrollment(root)?.authorized)throw new Error('Non-interactive setup requires --node-token-file FILE or a saved credential. Run interactive setup to authorize this machine in a browser.');
    const codex=o.manager?null:absoluteProgram(o.codex||old?.codex||'codex');
    const current=o.manager?null:mcp(codex);
    if(o.migrateStock&&!old) {
      old=readStockInstall(current,{skillsDir:o.skillsDir||process.env.CODEX_MESH_SKILLS_DIR});
      if(path.resolve(old.root)===root)throw new Error('Legacy and npm installation directories must be separate');
    } else if(!old&&current)throw new Error('Existing mesh MCP registration is not managed by npm setup. Updating npm alone does not update its running Node, MCP or Skill. For a verified legacy stock installation run setup --migrate-stock; otherwise preserve or explicitly remove the existing registration. No Node was changed.');
    if(o.resetNode&&(!old||o.manager))throw new Error('--reset-node requires an existing Node installation and cannot be used with --manager');
    const managerFile=path.join(root,'management.json');const managerSaved=fs.existsSync(managerFile)?json(managerFile):null;
    const pending=o.nonInteractive||o.manager?null:pendingEnrollment(root);
    if(pending&&o.nodeName&&o.nodeName!==pending.node_name)throw new Error(`Saved browser authorization uses node name "${pending.node_name}"; resume it with that name or explicitly use --node-token-file`);
    if(!o.nonInteractive && !process.stdin.isTTY)throw new Error('No interactive terminal; use setup --non-interactive with explicit options');
    if(!o.nonInteractive) {
      const rl=createInterface({input:process.stdin,output:process.stdout});
      try{
        o.hub=o.hub||await rl.question(`Hub URL [${old?.hub||'http://127.0.0.1:19010'}]: `)||old?.hub||'http://127.0.0.1:19010';
        if(o.manager)o.adminTokenFile=o.adminTokenFile||await rl.question('Management token FILE path (not the token): ');
        else if(!o.nodeName){const defaultName=pending?.node_name||old?.nodeName||os.hostname();o.nodeName=await rl.question(`Node display name [${defaultName}]: `)||defaultName;}
      }finally{rl.close();}
    }
    if(!o.manager&&(o.nodeName!==undefined)&&(typeof o.nodeName!=='string'||!o.nodeName.length||o.nodeName.length>128||/[\p{Cc}]/u.test(o.nodeName)))throw new Error('Node display name must be 1-128 characters without control characters');
    const hub=hubUrl(o.hub||old?.hub||managerSaved?.hub||'');
    if(o.manager) {
      if(!o.adminTokenFile && !managerSaved?.tokenFile)throw new Error('Manager setup requires --admin-token-file');
      const token=readToken(path.resolve(o.adminTokenFile||managerSaved.tokenFile));
      await managementHubCheck(hub,token,context.version,'setup-manager');
      write(path.join(root,'admin.token'),token+'\n');write(path.join(root,'management.json'),{version:context.version,hub,tokenFile:path.join(root,'admin.token')});
      console.log('Management configuration saved. Run codex-mesh agents. No session enrolled.');return;
    }
    const tokenFile=path.resolve(o.tokenFile||old?.stockTokenFile||path.join(root,'node.token'));
    const validateGrant=grant=>validateHubCompatibility(grant,context.version);
    let token,grant;
    const authorize=async()=>{
      if(o.nonInteractive&&!pendingEnrollment(root)?.authorized)throw new Error('Non-interactive setup requires --node-token-file FILE or a saved credential. Run interactive setup to authorize this machine in a browser.');
      const controller=new AbortController();const interrupt=()=>controller.abort();process.on('SIGINT',interrupt);
      try {({token,grant}=await browserEnrollment({root,hub,nodeName:o.nodeName,version:context.version,request,validateGrant,signal:controller.signal,deferActivation:true}));}
      finally {process.removeListener('SIGINT',interrupt);}
    };
    if(!o.tokenFile&&((pendingEnrollment(root)&&(!o.nonInteractive||pendingEnrollment(root).authorized))||!fs.existsSync(tokenFile))) await authorize();
    else {
      token=readToken(tokenFile);
      try {grant=await request(hub,'/v1/node/check',token);validateGrant(grant);}
      catch(error) {
        if(!shouldOfferReauthorization(error,o))throw error;
        const rl=createInterface({input:process.stdin,output:process.stdout});
        let answer;
        try{answer=await rl.question('Saved node token was rejected by this Hub (HTTP 401). Reauthorize this machine in the browser? [y/N]: ');}finally{rl.close();}
        if(!/^y(es)?$/i.test(answer.trim()))throw new Error('Saved node token was left unchanged; rerun setup and accept browser reauthorization, or explicitly use --node-token-file FILE.');
        await authorize();
      }
    }
    const nodeId=o.nodeId||grant.node_id;
    if(nodeId!==grant.node_id)throw new Error('Node UUID does not match this node credential (management tokens cannot join)');
    const d=daemon(codex,o.daemonSocket);
    await daemonCapabilities(context.binary,d.socket);
    const service=o.service||old?.service||'systemd';if(!['systemd','process'].includes(service))throw new Error('--service must be systemd or process');
    if(service==='systemd')command('systemctl',['--user','show-environment']);
    const release=path.join(root,'releases',context.version+'-'+hash(context.binary).slice(0,16));privateDir(release);
    const binary=path.join(release,'codex-mesh');
    if(!fs.existsSync(binary)){fs.copyFileSync(context.binary,binary,fs.constants.COPYFILE_EXCL);fs.chmodSync(binary,0o700);}
    if(hash(binary)!==hash(context.binary))throw new Error('Stable binary checksum mismatch');
    const skillsDir=path.resolve(o.skillsDir||old?.skillsDir||process.env.CODEX_MESH_SKILLS_DIR||path.join(os.homedir(),'.agents/skills'));
    const previousNode=old&&fs.existsSync(old.nodeConfig)?json(old.nodeConfig):null;
    const replaceState=o.resetNode||old&&old.nodeId!==nodeId;
    const stateDir=replaceState?path.join(root,'state-'+crypto.randomUUID()):old?.stateDir||previousNode?.state_dir||path.join(root,'state');
    const state={root,version:context.version,packageName:JSON.parse(fs.readFileSync(path.join(context.packageRoot,'package.json'))).name,status:'pending',hub,nodeId,nodeName:o.nodeName||old?.nodeName||os.hostname(),codex,daemonSocket:d.socket,projectScope:'enrolled_session_cwd',service,skillsDir,binary,stateDir,socket:path.join(root,'mcp.sock'),nodeConfig:path.join(root,'node.json'),unit:'codex-mesh-'+crypto.createHash('sha256').update(root).digest('hex').slice(0,12)+'.service'};
    if(current&&!matchesMcp(current,old||state)) {
      if(old?.status!=='pending'||!matchesStockMcp(current,old.stockMigration))throw new Error('Existing mesh MCP registration is unmanaged; preserve it or explicitly remove it before setup');
      if(serviceAlive({service:'systemd',unit:old.stockMigration.unit}))throw new Error('Legacy Node became active during interrupted migration; preserve it and finish its work before resuming. No service was changed.');
    }
    const target=path.join(skillsDir,'codex-mesh');
    const stockSkill=(old?.stockSource||old?.stockMigration?.backup&&old.stockMigration.skill===target)&&isStockSkill(target);
    if(fs.existsSync(target)&&(!fs.existsSync(path.join(target,'.codex-mesh-npm'))||fs.lstatSync(target).isSymbolicLink())&&!stockSkill)throw new Error('Existing codex-mesh Skill is unmanaged; move it aside explicitly before setup');
    const node={node_id:nodeId,node_name:state.nodeName,hub_url:hub.replace(/^http:/,'ws:').replace(/^https:/,'wss:'),token_file:path.join(root,'node.token'),state_dir:stateDir,codex,app_server_endpoint:'unix://'+d.socket,stock_message_input:true,local_mcp_socket:state.socket,auto_wake:true,max_auto_wakes:20};
    const different=o.resetNode||!old||old.binary!==binary||!fs.existsSync(state.nodeConfig)||JSON.stringify(json(state.nodeConfig))!==JSON.stringify(node)||readToken(path.join(root,'node.token'))!==token||old.service!==service;
    let running=old&&serviceAlive(old);
    if(old&&(old.stockSource||running&&different||o.resetNode||old.nodeId!==nodeId)) {
      let membership=localMembership(old,context);
      let health={node_id:old.nodeId,active_count:0};
      if(running) {
        try {health=await localHealth(old.socket);}
        catch(error) {
          if(!old.stockSource||error.code!=='MESH_HEALTH_UNSUPPORTED')throw error;
          const verified=localMembership(old,context,'--check-idle');
          if(verified.node_id!==old.nodeId||verified.idle!==true)throw new Error('Migration deferred: legacy Node has no health interface and its enrolled native sessions are active or could not be verified idle. The running Node was not restarted.');
          membership=verified;
        }
      }
      if(membership.node_id!==old.nodeId)throw new Error('Saved Node identity does not match local state; refusing to restart it');
      verifyUpgrade(health,membership,o.resetNode);
      if(o.resetNode) {
        const verified=localMembership(old,context,'--check-idle');
        if(verified.idle!==true)throw new Error('Reset deferred: enrolled native sessions are active or could not be verified idle. Finish their work, then rerun setup --reset-node; the running Node was not restarted.');
      }
      if(old.stockSource)state.stockMigration=backupStockInstall(old,root);
      if(running){await stopService(old);running=false;}
      if(old.stockSource){verifyStockUnit(old.stockMigration);command('systemctl',['--user','disable',old.unit]);}
      if(replaceState) {
        const resetToken=path.join(root,'reset.token');
        write(resetToken,token+'\n');
        try {command(context.binary,['node-reset-hub','--config',old.nodeConfig,'--hub',hub,'--token-file',resetToken,'--node-id',nodeId],{timeout:30000});}
        finally {fs.rmSync(resetToken,{force:true});}
        console.log(`Previous local Mesh state preserved at ${membership.state_dir}. Setup will use fresh Mesh state; explicitly join desired native sessions afterward.`);
      }
    }
    if(old?.stockMigration&&!state.stockMigration)state.stockMigration=old.stockMigration;
    if(old?.process&&!running&&old.service==='process'&&procInfo(old.process.pid)&&!ownedProcess(old.process))throw new Error('Saved Node PID ownership does not match; refusing to control another process');
    if(running&&old.process)state.process=old.process;
    write(file,state); // Pending until actual Node/MCP/Skill checks pass.
    write(path.join(root,'node.token'),token+'\n');write(state.nodeConfig,node);
    fs.rmSync(path.join(root,'enrollment.json'),{force:true});
    if(stockSkill)write(path.join(target,'.codex-mesh-npm'),marker+'\n');
    if(!running)await startService(state);
    safeManagedSkill(state,path.join(context.packageRoot,'skills/codex-mesh'));
    if(stockSkill)fs.rmSync(path.join(target,'.codex-mesh-installed'),{force:true});
    command(codex,['mcp','add','mesh','--',state.binary,'mcp','--socket',state.socket]);
    if(o.adminTokenFile) {
      const admin=readToken(path.resolve(o.adminTokenFile));await managementHubCheck(hub,admin,context.version,'setup-admin');
      write(path.join(root,'admin.token'),admin+'\n');write(path.join(root,'management.json'),{version:context.version,hub,tokenFile:path.join(root,'admin.token')});
    }
    const checks=await inspect(state,context,false);
    const failures=checks.filter(c=>!c.ok);if(failures.length)throw new Error('Setup incomplete: '+failures.map(c=>c.name+': '+c.fix).join('; '));
    state.status='ready';write(file,state);
    console.log(`Mesh ${context.version} setup ready (${service}). No Codex session enrolled.\nOpen or reload ordinary codex in your project, then: $codex-mesh 加入 Mesh\nRun codex-mesh doctor to check readiness.`);
  }finally{fs.closeSync(fd);fs.rmSync(lock,{force:true});}
}
async function inspect(state,context,requireReady=true) {
  const checks=[];
  async function check(name,fn,fix){try{const details=await fn();checks.push({name,ok:true,...(details?{details}:{})});}catch(error){checks.push({name,ok:false,fix:error.message?error.message+'; '+fix:fix});}}
  await check('configuration',()=>{privateDir(state.root);privateFile(path.join(state.root,'installation.json'));privateFile(state.nodeConfig);const node=json(state.nodeConfig);if(node.node_id!==state.nodeId||node.local_mcp_socket!==state.socket||state.stateDir&&node.state_dir!==state.stateDir||state.projectScope!=='enrolled_session_cwd')throw Error();if(requireReady&&state.status!=='ready')throw Error();if(state.version!==context.version)throw Error();},'Run codex-mesh setup again with this version; incomplete setup is not ready.');
  await check('binary/Skill version',()=>{if(command(state.binary,['--version'])!==`codex-mesh ${context.version}`||hash(state.binary)!==hash(context.binary))throw Error();const text=fs.readFileSync(path.join(state.skillsDir,'codex-mesh/SKILL.md'),'utf8');if(!text.includes(`version: "${context.version}"`)||text!==fs.readFileSync(path.join(context.packageRoot,'skills/codex-mesh/SKILL.md'),'utf8'))throw Error();},'Run setup to refresh stable binary and managed Skill; leave enrolled sessions before upgrading.');
  await check('node credential/Hub',async()=>{const grant=await request(hubUrl(state.hub),'/v1/node/check',readToken(path.join(state.root,'node.token')));validateHubCompatibility(grant,context.version);if(grant.node_id!==state.nodeId)throw Error();},'Check private node token (chmod 600), SSH tunnel/Hub URL, node UUID, Mesh protocol and Hub major version.');
  await check('owning Codex daemon interfaces',async()=>{const d=daemon(state.codex,state.daemonSocket);if(d.socket!==state.daemonSocket)throw Error();await daemonCapabilities(context.binary,d.socket);},'Start a reachable owning ordinary Codex daemon with the required interfaces; rerun setup if its socket changed.');
  await check('Node service',async()=>{if(!serviceAlive(state))throw Error();const h=await localHealth(state.socket);if(h.node_id!==state.nodeId||h.version!==context.version||!h.hub_connected)throw Error();},'Inspect private node.log and rerun setup. Never restart the user Codex daemon for a Mesh upgrade.');
  await check('local Mesh membership',()=>{const membership=localMembership(state,context);if(membership.node_id!==state.nodeId)throw new Error('Local Node identity mismatch');return {enrolled_count:membership.enrolled_count,archived_count:membership.archived_count,left_count:membership.left_count,sessions:membership.sessions};},'Inspect the known local Mesh memberships; website deletion does not clear them. Use setup --reset-node only to deliberately detach idle enrolled sessions.');
  await check('MCP registration',()=>{if(!matchesMcp(mcp(state.codex),state))throw Error();},'Run setup in the same CODEX_HOME used by your ordinary Codex.');
  await check('MCP initialize/tools',()=>{const messages=[{jsonrpc:'2.0',id:1,method:'initialize',params:{protocolVersion:'2024-11-05',capabilities:{},clientInfo:{name:'mesh-doctor',version:context.version}}},{jsonrpc:'2.0',id:2,method:'tools/list',params:{}}];const output=command(state.binary,['mcp','--socket',state.socket],{input:messages.map(m=>JSON.stringify(m)+'\n').join('')});const replies=output.split('\n').map(JSON.parse);if(!replies.find(r=>r.id===1&&r.result)||replies.find(r=>r.id===2)?.result?.tools?.length!==8)throw Error();},'Repair the managed Node/socket and rerun setup; doctor never calls mesh_join.');
  await check('Skill installation',()=>{const target=path.join(state.skillsDir,'codex-mesh');if(!fs.existsSync(path.join(target,'.codex-mesh-npm'))||fs.lstatSync(target).isSymbolicLink())throw Error();},'Run setup with the intended --skills-dir and open/reload a Codex session.');
  if(fs.existsSync(path.join(state.root,'management.json')))await check('management credential/Hub',async()=>{privateFile(path.join(state.root,'management.json'));const m=json(path.join(state.root,'management.json'));await managementHubCheck(hubUrl(m.hub),readToken(m.tokenFile),context.version,'doctor-manager');},'Repair the separately saved management token with setup --manager.');
  return checks;
}
export function savedAgentArgs(args) {
  if(args.includes('--help')||args.includes('-h'))return args;
  const has=name=>args.some(a=>a===name||a.startsWith(name+'='));
  const explicit=has('--hub')&&has('--token-file');if(explicit)return args;
  const file=path.join(home(),'management.json');
  if(!fs.existsSync(file))throw new Error('Management configuration missing. Run setup --manager --hub URL --admin-token-file FILE, or pass agents --hub URL --token-file FILE');
  privateFile(file);const saved=json(file);hubUrl(saved.hub);readToken(saved.tokenFile);
  return [...args,...(!has('--hub')?['--hub',saved.hub]:[]),...(!has('--token-file')?['--token-file',saved.tokenFile]:[])];
}
export async function main(args,context) {
  const [action,...rest]=args;const o=options(rest);
  if(o.help&&action==='setup')console.log('Legacy stock installation: setup --migrate-stock verifies and migrates its Node, MCP and Skill, reuses its credential, and privately backs up the old configuration/Skill. It never restarts Codex. Enrolled or active sessions still block migration; add --reset-node only to deliberately detach verified-idle memberships. Updating npm alone does not update an old stock MCP/Node. Reload existing Codex clients after changing MCP registration.');
  if(o.help){console.log(`codex-mesh ${action}\nsetup [--non-interactive] --hub URL [--node-token-file FILE] [--node-id UUID]\n      [--node-name NAME] [--codex PATH] [--daemon-socket PATH] [--service systemd|process]\n      [--skills-dir DIR] [--admin-token-file FILE] [--reset-node]\nsetup --manager [--non-interactive] --hub URL --admin-token-file FILE\ndoctor [--json]\nFirst interactive setup asks for a node display name (default: hostname), then prints a browser authorization link; use your existing authorized management token in the browser. If the saved node token receives HTTP 401, interactive setup offers browser reauthorization; declining preserves the old token.\nScripted setup requires a saved credential or --node-token-file FILE; --node-name defaults to the hostname; never pass token values. CODEX_MESH_HOME isolates Mesh state.\nProject access follows explicitly joined native sessions and their canonical working directories. Setup does not ask for or validate project directories; remote creates require an already joined project on the destination. Native sandbox and approval policies remain unchanged.\nDefault systemd user service survives terminals; process backend is explicitly opt-in and needs setup after reboot.\nSetup and doctor probe required daemon interfaces without session access or inference; daemon versions are informational. Deprecated --skip-daemon-version-check and --check-daemon-version are accepted but cannot bypass interface checks.\nHub compatibility requires the same major version and Mesh protocol 1, including for 0.x releases.\nUpgrade: install new npm version, leave Mesh sessions, rerun setup; compatible Hub releases do not need an upgrade. No install hooks restart services.\nRecovery: setup --reset-node deliberately detaches all old local memberships after verifying their native sessions are idle using metadata only. Previous Mesh state stays in its original private directory; new state starts empty and requires explicit rejoin. Active or unverified sessions still block reset. Deleting a Node on the website does not clear local membership. Doctor --json reports local enrolled, archived and left counts.`);return;}
  if(o.skipDaemonVersionCheck!==undefined)console.error('Daemon version flags are deprecated; required daemon interface checks always run.');
  if(action==='setup')return setup(o,context);
  const root=home();const file=path.join(root,'installation.json');let checks;
  if(fs.existsSync(file)){try{checks=await inspect(json(file),context);}catch{checks=[{name:'configuration',ok:false,fix:'Saved installation configuration is incomplete/invalid; rerun setup with explicit options after preserving its private runtime state.'}];}}
  else if(fs.existsSync(path.join(root,'management.json'))){
    try{const s=json(path.join(root,'management.json'));privateDir(root);privateFile(path.join(root,'management.json'));await managementHubCheck(hubUrl(s.hub),readToken(s.tokenFile),context.version,'doctor');checks=[{name:'management config/Hub',ok:true}];}catch(error){checks=[{name:'management config/Hub',ok:false,fix:error.message+'; Run setup --manager with a private management token and reachable Hub of the same major version and Mesh protocol.'}];}
  }else if(fs.existsSync(path.join(root,'enrollment.json'))) {
    try {const enrollment=pendingEnrollment(root);checks=[{name:'browser authorization',ok:false,fix:`Authorization is incomplete${enrollment.expires_at&&enrollment.expires_at*1000<Date.now()?' (approval deadline passed)':''}; rerun interactive codex-mesh setup --hub ${hubUrl(enrollment.hub)} to resume or request approval again.`}];}
    catch {checks=[{name:'browser authorization',ok:false,fix:'Saved authorization is invalid or has unsafe permissions; inspect private enrollment.json and rerun setup.'}];}
  }else {
    checks=[{name:'configuration',ok:false,fix:'Run codex-mesh setup (or setup --manager for management-only use).'}];
  }
  if(!fs.existsSync(file)&&!fs.existsSync(path.join(root,'management.json'))) {
    try {
      const current=mcp(absoluteProgram('codex'));
      if(current) {
        const legacy=readStockInstall(current,{skillsDir:process.env.CODEX_MESH_SKILLS_DIR});
        checks.push({name:'legacy MCP/Node',ok:false,details:{cli_version:context.version,adapter_version:command(legacy.binary,['--version']),binary:legacy.binary,socket:legacy.socket},fix:'The npm CLI and legacy MCP/Node are separate installations; the old Node can still enforce its manual directory allowlist. Run setup --migrate-stock to migrate safely, then reload Codex. Enrolled/active native sessions are preserved unless you explicitly request a verified-idle --reset-node.'});
      }
    } catch(error) {checks.push({name:'existing MCP inspection',ok:false,fix:error.message+'; Preserve unmanaged registrations/Skills; no service was changed.'});}
  }
  if(o.json)console.log(JSON.stringify({version:context.version,ok:checks.every(c=>c.ok),checks},null,2));
  else for(const c of checks)console.log(`${c.ok?'OK':'FAIL'} ${c.name}${c.details?' — '+JSON.stringify(c.details):''}${c.fix?' — '+c.fix:''}`);
  if(checks.some(c=>!c.ok))process.exitCode=1;
}
