// Browser approval only provisions a node credential. It never enrolls a Codex thread.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import crypto from 'node:crypto';
import {spawn} from 'node:child_process';

const pendingName='enrollment.json';
const digest=value=>crypto.createHash('sha256').update(value).digest('hex');
function checkFile(file) {
  const stat=fs.lstatSync(file);
  if(!stat.isFile()||stat.isSymbolicLink()||stat.uid!==process.getuid()||(stat.mode&0o077))throw new Error(`Private owned regular file required (chmod 600): ${file}`);
}
function write(file,value) {
  if(fs.existsSync(file))checkFile(file);
  const temporary=file+'.new-'+crypto.randomUUID();
  const fd=fs.openSync(temporary,'wx',0o600);
  try{fs.writeFileSync(fd,JSON.stringify(value,null,2)+'\n');fs.fsyncSync(fd);}finally{fs.closeSync(fd);}
  fs.renameSync(temporary,file);
}
export function pendingEnrollment(root) {
  const file=path.join(root,pendingName);
  if(!fs.existsSync(file))return null;
  checkFile(file);
  const state=JSON.parse(fs.readFileSync(file,'utf8'));
  if(typeof state.hub!=='string'||typeof state.token!=='string'||! /^[a-f0-9]{64}$/.test(state.token)||! /^[a-f0-9]{64}$/.test(state.claim))throw new Error('Invalid saved browser authorization; preserve private state and rerun setup with a token file');
  return state;
}
function verificationUrl(value,hub,id) {
  const url=new URL(value);
  if(!['https:','http:'].includes(url.protocol)||url.username||url.password||url.search||url.hash||url.origin!==new URL(hub.replace(/^ws:/,'http:').replace(/^wss:/,'https:')).origin||url.pathname!=='/activate/'+id)throw new Error('Hub returned an unsafe authorization URL; check its --public-url configuration.');
  return url.href;
}
function browser(url) {
  if(!process.env.DISPLAY&&!process.env.WAYLAND_DISPLAY)return;
  try {
    const child=spawn('xdg-open',[url],{detached:true,stdio:'ignore'});
    child.on('error',()=>{});child.unref();
  } catch {}
}
const pause=(ms,signal)=>new Promise((resolve,reject)=>{
  if(signal?.aborted){reject(new Error('Authorization interrupted; rerun setup to resume.'));return;}
  const aborted=()=>{clearTimeout(timer);reject(new Error('Authorization interrupted; rerun setup to resume.'));};
  const timer=setTimeout(()=>{signal?.removeEventListener('abort',aborted);resolve();},ms);
  signal?.addEventListener('abort',aborted,{once:true});
});
function terminalState(state) {
  if(['denied','cancelled','expired'].includes(state))throw new Error(`Browser authorization ${state}; rerun setup to request authorization again.`);
}
export async function browserEnrollment({root,hub,nodeName,version,request,validateGrant,signal,deferActivation=false,log=console.log,openBrowser=browser,sleep=pause,now=()=>Date.now()}) {
  const file=path.join(root,pendingName);
  let state=pendingEnrollment(root);
  if(state&&state.hub!==hub)throw new Error('Pending browser authorization belongs to a different Hub; resume it with that Hub or explicitly use --node-token-file.');
  if(state&&nodeName&&nodeName!==state.node_name)throw new Error(`Pending browser authorization uses node name "${state.node_name}"; resume it with that name.`);
  if(!state) {
    state={hub,version,node_name:nodeName||os.hostname(),hostname:os.hostname(),token:crypto.randomBytes(32).toString('hex'),claim:crypto.randomBytes(32).toString('hex')};
    write(file,state);
  }
  if(!state.request_id) {
    let started;
    try {started=await request(hub,'/v1/enrollment/start',null,{node_name:state.node_name,hostname:state.hostname,token_sha256:digest(state.token),claim_sha256:digest(state.claim)});}
    catch(error) {
      if([404,405].includes(error.status))throw new Error('This Hub does not support browser authorization. Upgrade the Hub to 0.4.0 or use setup --node-token-file FILE.');
      if(error.status===503)throw new Error('Browser authorization is unavailable. Configure the Hub --public-url, or use setup --node-token-file FILE.');
      throw error;
    }
    const verification=verificationUrl(started.verification_uri,hub,started.request_id);
    if(!/^[0-9a-f-]{36}$/.test(started.request_id)||!/^[0-9a-f-]{36}$/.test(started.node_id)||typeof started.user_code!=='string'||!/^[A-Z0-9-]{4,32}$/.test(started.user_code)||!Number.isFinite(started.expires_at))throw new Error('Hub returned an invalid browser authorization response.');
    state={...state,...{request_id:started.request_id,node_id:started.node_id,user_code:started.user_code,verification_uri:verification,expires_at:started.expires_at,interval:3}};
    write(file,state);
  }
  verificationUrl(state.verification_uri,hub,state.request_id);
  if(!state.authorized) {
    log(`Open this link to authorize this machine:\n${state.verification_uri}\nConfirmation code: ${state.user_code}\nEnter your management token in the browser only. Waiting for authorization…`);
    openBrowser(state.verification_uri);
  }
  const endpoint='/v1/enrollment/'+state.request_id;
  for(;;) {
    if(signal?.aborted)throw new Error('Authorization interrupted; rerun setup to resume.');
    let result;
    try{result=await request(hub,endpoint+'/poll',state.claim,{});}
    catch(error){
      if([401,404,410].includes(error.status)&&state.expires_at*1000<=now()){fs.rmSync(file);throw new Error('Browser authorization expired or unavailable; rerun setup to request a new link.');}
      throw new Error(`Authorization status unavailable; rerun setup to resume. ${error.message}`);
    }
    if(['denied','cancelled','expired'].includes(result.status)){fs.rmSync(file);terminalState(result.status);}
    if(['approved','completed'].includes(result.status)) {
      const grant=await request(hub,'/v1/node/check',state.token);
      if(grant.node_id!==state.node_id)throw new Error('Authorized node identity does not match this authorization request.');
      if(validateGrant)validateGrant(grant);
      if(!deferActivation) {
        const tokenFile=path.join(root,'node.token');
        if(fs.existsSync(tokenFile))checkFile(tokenFile);
        const temporary=tokenFile+'.new-'+crypto.randomUUID();
        const fd=fs.openSync(temporary,'wx',0o600);
        try{fs.writeFileSync(fd,state.token+'\n');fs.fsyncSync(fd);}finally{fs.closeSync(fd);}
        fs.renameSync(temporary,tokenFile);
      }
      await request(hub,endpoint+'/complete',state.claim,{});
      if(deferActivation){state.authorized=true;write(file,state);}
      else fs.rmSync(file);
      log(deferActivation?'Machine authorized. Node credential staged privately until setup can switch safely; no Codex session enrolled.':'Machine authorized. Node credential saved privately; no Codex session enrolled.');
      return {token:state.token,grant};
    }
    if(result.status!=='pending')throw new Error('Hub returned an invalid authorization status.');
    if(result.expires_at!==undefined&&result.expires_at*1000<=now()){fs.rmSync(file);terminalState('expired');}
    if(state.expires_at*1000<=now()){fs.rmSync(file);terminalState('expired');}
    await sleep(3000,signal);
  }
}
