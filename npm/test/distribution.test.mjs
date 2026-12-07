import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {choosePlatform} from '../lib/platform.mjs';
import {savedAgentArgs} from '../lib/onboarding.mjs';

test('unsupported platforms fail before any download or command',()=>{
  assert.equal(choosePlatform('linux','x64','2.35'),'linux-x64-gnu');
  for(const [p,a,g] of [['darwin','arm64',null],['win32','x64',null],['linux','arm64','2.35'],['linux','x64',null],['linux','x64','2.34']]) assert.throws(()=>choosePlatform(p,a,g),/Unsupported platform/);
});
test('management configuration stays separate and explicit overrides win',()=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'mesh-npm-agent-test-'));const prior=process.env.CODEX_MESH_HOME;process.env.CODEX_MESH_HOME=dir;
  try{
    assert.throws(()=>savedAgentArgs(['agents']),/Management configuration missing/);
    assert.deepEqual(savedAgentArgs(['agents','--help']),['agents','--help']);
    assert.deepEqual(savedAgentArgs(['agents','--hub=http://localhost:1234','--token-file=/explicit']),['agents','--hub=http://localhost:1234','--token-file=/explicit']);
    const token=path.join(dir,'admin.token');fs.writeFileSync(token,'a'.repeat(48),{mode:0o600});
    fs.writeFileSync(path.join(dir,'management.json'),JSON.stringify({hub:'http://127.0.0.1:19010',tokenFile:token}),{mode:0o600});
    assert.deepEqual(savedAgentArgs(['agents','--json']),['agents','--json','--hub','http://127.0.0.1:19010','--token-file',token]);
    assert.deepEqual(savedAgentArgs(['agents','--hub','http://localhost:1234','--token-file','/explicit']),['agents','--hub','http://localhost:1234','--token-file','/explicit']);
    fs.chmodSync(token,0o644);assert.throws(()=>savedAgentArgs(['agents']),/Private owned/);
  }finally{if(prior===undefined)delete process.env.CODEX_MESH_HOME;else process.env.CODEX_MESH_HOME=prior;fs.rmSync(dir,{recursive:true,force:true});}
});
test('package has no install hook/dependencies that compile or fetch binaries',()=>{
  const p=JSON.parse(fs.readFileSync(new URL('../../package.json',import.meta.url)));
  assert.equal(p.version,'0.7.3');assert.equal(p.scripts.install,undefined);assert.equal(p.scripts.postinstall,undefined);assert.equal(p.dependencies,undefined);
});

test('doctor authenticates directly even when Node environment proxies are enabled',async()=>{
  const {createServer}=await import('node:http');
  const {spawn}=await import('node:child_process');
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'mesh-no-proxy-'));let proxyHits=0,hubHits=0;
  const token='private-test-token-'.repeat(3);
  const hub=createServer((req,res)=>{hubHits++;req.resume();res.setHeader('content-type','application/json');if(req.url==='/health'){assert.equal(req.headers.authorization,undefined);res.end(JSON.stringify({version:'0.5.1',protocol_version:1}));}else{assert.equal(req.headers.authorization,'Bearer '+token);res.end(JSON.stringify({result:{agents:[],total:0}}));}});
  const proxy=createServer((req,res)=>{proxyHits++;req.resume();res.writeHead(502);res.end();});
  await Promise.all([new Promise(r=>hub.listen(0,'127.0.0.1',r)),new Promise(r=>proxy.listen(0,'127.0.0.1',r))]);
  try {
    const tokenFile=path.join(dir,'admin.token');fs.writeFileSync(tokenFile,token,{mode:0o600});
    fs.writeFileSync(path.join(dir,'management.json'),JSON.stringify({version:'0.5.0',hub:`http://127.0.0.1:${hub.address().port}`,tokenFile}),{mode:0o600});
    const proxyUrl=`http://127.0.0.1:${proxy.address().port}`;
    const source=`import {main} from ${JSON.stringify(new URL('../lib/onboarding.mjs',import.meta.url).href)}; await main(['doctor','--json'],{version:'0.6.0'});`;
    const child=spawn(process.execPath,['--input-type=module','-e',source],{env:{...process.env,CODEX_MESH_HOME:dir,NODE_USE_ENV_PROXY:'1',HTTP_PROXY:proxyUrl,http_proxy:proxyUrl,HTTPS_PROXY:proxyUrl,https_proxy:proxyUrl,NO_PROXY:'',no_proxy:''},stdio:['ignore','pipe','pipe']});
    let output='';child.stdout.on('data',b=>{output+=b;});
    const code=await new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',resolve);});
    assert.equal(code,0);assert.equal(JSON.parse(output).ok,true);assert.equal(hubHits,2);assert.equal(proxyHits,0);
  } finally {
    await Promise.all([new Promise(r=>hub.close(r)),new Promise(r=>proxy.close(r))]);fs.rmSync(dir,{recursive:true,force:true});
  }
});
