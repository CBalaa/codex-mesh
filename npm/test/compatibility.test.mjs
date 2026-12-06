import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {createServer} from 'node:http';
import {daemonCapabilities, validateHubCompatibility} from '../lib/compatibility.mjs';
import {main} from '../lib/onboarding.mjs';
import {browserEnrollment} from '../lib/enrollment.mjs';

test('Hub compatibility follows major version and wire protocol, including 0.x releases',()=>{
  for(const [hub,client] of [['0.5.1','0.6.0'],['0.6.0','0.7.0'],['0.8.2','0.6.0'],['0.6.1','0.6.0'],['0.6.0+build.7','0.6.0'],['1.9.4','1.0.0']]) {
    assert.doesNotThrow(()=>validateHubCompatibility({version:hub,protocol_version:1},client));
  }
  for(const [hub,client] of [['1.0.0','0.6.0'],['0.6.0','1.0.0'],['10.0.0','1.0.0']]) {
    assert.throws(()=>validateHubCompatibility({version:hub,protocol_version:1},client),/same major version/);
  }
  for(const version of [undefined,null,0,'','0','0.6','0.6.0extra','v0.6.0','00.6.0','0.06.0','0.6.0-01','0.6.0\n']) {
    assert.throws(()=>validateHubCompatibility({version,protocol_version:1},'0.6.0'),/same major version/);
  }
  for(const protocol_version of [undefined,0,2,'1']) {
    assert.throws(()=>validateHubCompatibility({version:'0.6.0',protocol_version},'0.6.0'),/requires protocol 1/);
  }
});

test('daemon capability failures identify unsupported methods and reject incomplete reports',async()=>{
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'mesh-capabilities-'));
  const binary=path.join(root,'codex-mesh'),socket=path.join(root,'daemon.sock');
  const write=(report,code=0)=>fs.writeFileSync(binary,'#!/usr/bin/env node\n'+
    'if(JSON.stringify(process.argv.slice(2))!==JSON.stringify('+JSON.stringify(['daemon-check','--socket',socket])+')) process.exit(2);\n'+
    'console.log('+JSON.stringify(JSON.stringify(report))+');process.exit('+code+');\n',{mode:0o700});
  try {
    const success={ok:true,user_agent:'codex/0.172.0',checks:[{method:'thread/queue/add',ok:true,status:'supported'}]};
    write(success);assert.deepEqual(await daemonCapabilities(binary,socket),success);
    write(success,1);await assert.rejects(daemonCapabilities(binary,socket),/exited unsuccessfully/);
    write({ok:false,checks:[{method:'thread/queue/add',ok:false,status:'unsupported'}]},1);
    await assert.rejects(daemonCapabilities(binary,socket),/thread\/queue\/add \(unsupported\)/);
    write({ok:false,checks:[{method:'turn/steer',ok:false,status:'unverified'}]},1);
    await assert.rejects(daemonCapabilities(binary,socket),/turn\/steer \(unverified\)/);
    write({ok:true,checks:[]});await assert.rejects(daemonCapabilities(binary,socket),/Incomplete/);
    write({ok:true,checks:[{method:'turn/steer',ok:false,status:'unsupported'}]});await assert.rejects(daemonCapabilities(binary,socket),/turn\/steer/);
    fs.writeFileSync(binary,'#!/usr/bin/env node\nprocess.exit(1);\n');
    await assert.rejects(daemonCapabilities(binary,socket),/Cannot probe/);
  } finally {fs.rmSync(root,{recursive:true,force:true});}
});

test('browser grants share the Hub compatibility policy and preserve saved tokens on rejection',async()=>{
  for(const [version,protocol,accepted] of [['0.5.1',1,true],['0.8.0',1,true],['1.0.0',1,false],['0.6.0',2,false]]) {
    const root=fs.mkdtempSync(path.join(os.tmpdir(),'mesh-browser-compatibility-'));
    const hub='http://127.0.0.1:19010',requestId='11111111-1111-4111-8111-111111111111',nodeId='22222222-2222-4222-8222-222222222222';
    const tokenFile=path.join(root,'node.token'),oldToken='t'.repeat(48);let completions=0;
    fs.writeFileSync(tokenFile,oldToken,{mode:0o600});
    const request=async(_hub,endpoint)=>{
      if(endpoint.endsWith('/start'))return {request_id:requestId,node_id:nodeId,verification_uri:hub+'/activate/'+requestId,user_code:'ABCD-1234',expires_at:Math.floor(Date.now()/1000)+600};
      if(endpoint.endsWith('/poll'))return {status:'approved'};
      if(endpoint==='/v1/node/check')return {node_id:nodeId,version,protocol_version:protocol};
      if(endpoint.endsWith('/complete')){completions++;return {status:'completed'};}
      assert.fail(endpoint);
    };
    try {
      const pending=browserEnrollment({root,hub,version:'0.6.0',request,validateGrant:grant=>validateHubCompatibility(grant,'0.6.0'),log:()=>{},openBrowser:()=>{}});
      if(accepted) {
        const result=await pending;
        assert.equal(result.grant.version,version);assert.notEqual(fs.readFileSync(tokenFile,'utf8'),oldToken);assert.equal(completions,1);
      } else {
        await assert.rejects(pending,/same major version|requires protocol 1/);
        assert.equal(fs.readFileSync(tokenFile,'utf8'),oldToken);assert.equal(completions,0);
      }
    } finally {fs.rmSync(root,{recursive:true,force:true});}
  }
});

test('setup rejects missing daemon interfaces before changing services even with legacy opt-out',async()=>{
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'mesh-setup-capabilities-'));
  fs.chmodSync(root,0o700);
  const saved=process.env.CODEX_MESH_HOME;
  process.env.CODEX_MESH_HOME=root;
  const {createServer:unixServer}=await import('node:net');
  const socket=path.join(root,'daemon.sock');
  const daemon=unixServer(connection=>connection.end());
  await new Promise(resolve=>daemon.listen(socket,resolve));fs.chmodSync(socket,0o600);
  const hub=createServer((request,response)=>{
    assert.equal(request.url,'/v1/node/check');
    response.setHeader('content-type','application/json');
    response.end(JSON.stringify({node_id:'11111111-1111-4111-8111-111111111111',version:'0.5.1',protocol_version:1}));
  });
  await new Promise(resolve=>hub.listen(0,'127.0.0.1',resolve));
  try {
    const codex=path.join(root,'codex'),binary=path.join(root,'codex-mesh'),tokenFile=path.join(root,'input.token');
    const installation=JSON.stringify({skipDaemonVersionCheck:true});
    fs.writeFileSync(path.join(root,'installation.json'),installation,{mode:0o600});
    fs.writeFileSync(tokenFile,'t'.repeat(48),{mode:0o600});
    fs.writeFileSync(codex,'#!/usr/bin/env node\nconsole.log(process.argv[2]==="--version"?"codex-cli 0.174.0":'+JSON.stringify(JSON.stringify({status:'running',socketPath:socket,appServerVersion:'0.174.0'}))+');\n',{mode:0o700});
    fs.writeFileSync(binary,'#!/usr/bin/env node\nconsole.log(JSON.stringify({ok:false,checks:[{method:"thread/queue/start",ok:false,status:"unsupported"}]}));process.exit(1);\n',{mode:0o700});
    await assert.rejects(main(['setup','--non-interactive','--hub',`http://127.0.0.1:${hub.address().port}`,'--token-file',tokenFile,'--codex',codex,'--service','process','--skip-daemon-version-check'],{binary,version:'0.6.0'}),/thread\/queue\/start \(unsupported\)/);
    assert.equal(fs.readFileSync(path.join(root,'installation.json'),'utf8'),installation);
    for(const file of ['setup.lock','node.json','node.token','releases'])assert.equal(fs.existsSync(path.join(root,file)),false);
    fs.writeFileSync(path.join(root,'installation.json'),JSON.stringify({root,version:'0.6.0',hub:`http://127.0.0.1:${hub.address().port}`,codex,binary,daemonSocket:socket,skipDaemonVersionCheck:true,nodeConfig:path.join(root,'node.json'),service:'process',skillsDir:path.join(root,'skills'),nodeId:'11111111-1111-4111-8111-111111111111'}));
    fs.writeFileSync(path.join(root,'node.token'),'t'.repeat(48),{mode:0o600});
    const priorLog=console.log,priorExit=process.exitCode;let output='';console.log=text=>output+=text;
    try {
      await main(['doctor','--json'],{binary,version:'0.6.0'});
      const checks=JSON.parse(output).checks;
      assert.equal(checks.find(check=>check.name==='node credential/Hub').ok,true);
      const daemonCheck=checks.find(check=>check.name==='owning Codex daemon interfaces');
      assert.equal(daemonCheck.ok,false);assert.match(daemonCheck.fix,/thread\/queue\/start \(unsupported\)/);
    } finally {console.log=priorLog;process.exitCode=priorExit;}
  } finally {
    if(saved===undefined)delete process.env.CODEX_MESH_HOME;else process.env.CODEX_MESH_HOME=saved;
    await Promise.all([new Promise(resolve=>hub.close(resolve)),new Promise(resolve=>daemon.close(resolve))]);
    fs.rmSync(root,{recursive:true,force:true});
  }
});
