import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import http from 'node:http';
import {browserEnrollment,pendingEnrollment} from '../lib/enrollment.mjs';
import {shouldOfferReauthorization} from '../lib/onboarding.mjs';

async function fixture(run) {
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'mesh-browser-enroll-'));fs.chmodSync(root,0o700);
  const requests=[];let handler;
  const server=http.createServer(async(req,res)=>{
    let text='';for await(const part of req)text+=part;
    const input={url:req.url,token:req.headers.authorization?.replace(/^Bearer /,''),body:text?JSON.parse(text):null};requests.push(input);
    try{const result=await handler(input);res.setHeader('content-type','application/json');res.end(JSON.stringify(result));}
    catch(error){res.writeHead(error.status||500);res.end('{}');}
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const hub=`http://127.0.0.1:${server.address().port}`;
  const request=async(hub,endpoint,token,body)=>{
    const result=await fetch(hub+endpoint,{method:body?'POST':'GET',headers:{...(token?{authorization:'Bearer '+token}:{}),'content-type':'application/json'},body:body?JSON.stringify(body):undefined});
    if(!result.ok){const error=new Error('HTTP '+result.status);error.status=result.status;throw error;}return result.json();
  };
  const initial={request_id:crypto.randomUUID(),node_id:crypto.randomUUID(),user_code:'ABCD-1234',verification_uri:hub+'/activate/one',expires_at:Math.floor(Date.now()/1000)+600};
  initial.verification_uri=hub+'/activate/'+initial.request_id;
  try {await run({root,hub,request,requests,initial,setHandler:fn=>handler=fn});}
  finally{await new Promise(resolve=>server.close(resolve));fs.rmSync(root,{recursive:true,force:true});}
}

test('browser approval transmits hashes, privately stores node credential and completes once',async()=>fixture(async f=>{
  let polls=0;const logs=[],opened=[];
  f.setHandler(input=>{
    if(input.url.endsWith('/start'))return f.initial;
    if(input.url.endsWith('/poll'))return {status:++polls===1?'pending':'approved'};
    if(input.url==='/v1/node/check')return {node_id:f.initial.node_id,version:'0.6.0',protocol_version:1};
    if(input.url.endsWith('/complete'))return {status:'completed'};
    assert.fail(input.url);
  });
  const result=await browserEnrollment({...f,version:'0.6.0',nodeName:'a100',sleep:async()=>{},log:x=>logs.push(x),openBrowser:x=>opened.push(x)});
  assert.equal(fs.readFileSync(path.join(f.root,'node.token'),'utf8').trim(),result.token);
  assert.equal(fs.statSync(path.join(f.root,'node.token')).mode&0o777,0o600);
  assert.equal(fs.existsSync(path.join(f.root,'enrollment.json')),false);
  assert.equal(f.requests[0].body.node_name,'a100');
  assert.equal(f.requests[0].body.token_sha256,crypto.createHash('sha256').update(result.token).digest('hex'));
  assert.equal(f.requests[0].token,undefined);
  assert.equal(f.requests.filter(x=>x.url.endsWith('/complete')).length,1);
  assert.equal(opened[0],f.initial.verification_uri);
  assert.equal(logs.join('').includes(result.token),false);
  assert.equal(JSON.stringify(f.requests[0]).includes(result.token),false);
}));

test('browser enrollment defaults node display name to the machine hostname',async()=>fixture(async f=>{
  f.setHandler(input=>{
    if(input.url.endsWith('/start'))return f.initial;
    if(input.url.endsWith('/poll'))return {status:'approved'};
    if(input.url==='/v1/node/check')return {node_id:f.initial.node_id};
    return {status:'completed'};
  });
  await browserEnrollment({...f,log:()=>{},openBrowser:()=>{}});
  assert.equal(f.requests[0].body.node_name,os.hostname());
  assert.equal(f.requests[0].body.hostname,os.hostname());
}));

test('interrupted authorization resumes same request and secret after approved Hub restart',async()=>fixture(async f=>{
  const controller=new AbortController();let polls=0;
  f.setHandler(input=>{
    if(input.url.endsWith('/start'))return f.initial;
    if(input.url.endsWith('/poll'))return {status:++polls===1?'pending':'approved'};
    if(input.url==='/v1/node/check')return {node_id:f.initial.node_id};
    return {status:'completed'};
  });
  await assert.rejects(browserEnrollment({...f,signal:controller.signal,log:()=>{},openBrowser:()=>{},sleep:async()=>controller.abort()}),/interrupted/);
  const saved=pendingEnrollment(f.root);
  assert.equal(fs.statSync(path.join(f.root,'enrollment.json')).mode&0o777,0o600);
  const result=await browserEnrollment({...f,log:()=>{},openBrowser:()=>{}});
  assert.equal(result.token,saved.token);
  assert.equal(f.requests.filter(x=>x.url.endsWith('/start')).length,1);
}));

test('completion failure preserves recoverable token and pending record',async()=>fixture(async f=>{
  let fail=true;
  f.setHandler(input=>{
    if(input.url.endsWith('/start'))return f.initial;
    if(input.url.endsWith('/poll'))return {status:fail?'approved':'completed'};
    if(input.url==='/v1/node/check')return {node_id:f.initial.node_id};
    if(fail)throw new Error('temporary outage');return {status:'completed'};
  });
  await assert.rejects(browserEnrollment({...f,log:()=>{},openBrowser:()=>{}}),/500/);
  const saved=pendingEnrollment(f.root);assert.equal(fs.existsSync(path.join(f.root,'node.token')),true);fail=false;
  const result=await browserEnrollment({...f,log:()=>{},openBrowser:()=>{}});
  assert.equal(result.token,saved.token);assert.equal(f.requests.filter(x=>x.url.endsWith('/start')).length,1);
}));

test('denied authorization does not save a credential and old Hub explains file fallback',async()=>fixture(async f=>{
  f.setHandler(input=>input.url.endsWith('/start')?f.initial:{status:'denied'});
  await assert.rejects(browserEnrollment({...f,log:()=>{},openBrowser:()=>{}}),/denied/);
  assert.equal(fs.existsSync(path.join(f.root,'node.token')),false);
  assert.equal(pendingEnrollment(f.root),null);
  f.setHandler(()=>{const error=new Error();error.status=404;throw error;});
  await assert.rejects(browserEnrollment({...f,log:()=>{},openBrowser:()=>{}}),/Upgrade the Hub.*--node-token-file/);
}));

test('unsafe verification origin and unsafe pending permissions are rejected',async()=>fixture(async f=>{
  f.setHandler(()=>({...f.initial,verification_uri:'https://attacker.invalid/activate'}));
  await assert.rejects(browserEnrollment({...f,log:()=>{},openBrowser:()=>assert.fail('must not open')}),/unsafe authorization URL/);
  fs.chmodSync(path.join(f.root,'enrollment.json'),0o644);
  assert.throws(()=>pendingEnrollment(f.root),/Private owned/);
}));

test('approved authorization remains recoverable after its original approval deadline',async()=>fixture(async f=>{
  f.setHandler(input=>input.url.endsWith('/start')?f.initial:{status:'pending'});
  const controller=new AbortController();
  await assert.rejects(browserEnrollment({...f,signal:controller.signal,log:()=>{},openBrowser:()=>{},sleep:async()=>controller.abort()}),/interrupted/);
  const file=path.join(f.root,'enrollment.json'),saved=pendingEnrollment(f.root);saved.expires_at=1;fs.writeFileSync(file,JSON.stringify(saved));
  f.setHandler(input=>input.url.endsWith('/poll')?{status:'approved'}:input.url==='/v1/node/check'?{node_id:f.initial.node_id}:{status:'completed'});
  const result=await browserEnrollment({...f,log:()=>{},openBrowser:()=>{}});
  assert.equal(result.token,saved.token);assert.equal(f.requests.filter(x=>x.url.endsWith('/start')).length,1);
}));

test('non-interactive setup with no credential fails promptly without enrollment request',async()=>fixture(async f=>{
  const {main}=await import('../lib/onboarding.mjs');
  const before=process.env.CODEX_MESH_HOME;process.env.CODEX_MESH_HOME=f.root;
  try{await assert.rejects(main(['setup','--non-interactive','--hub',f.hub],{version:'0.6.0'}),/requires --node-token-file/);assert.equal(f.requests.length,0);assert.equal(fs.existsSync(path.join(f.root,'setup.lock')),false);}
  finally{if(before===undefined)delete process.env.CODEX_MESH_HOME;else process.env.CODEX_MESH_HOME=before;}
}));

test('doctor reports incomplete authorization without calling Hub or joining a session',async()=>fixture(async f=>{
  const {main}=await import('../lib/onboarding.mjs');
  f.setHandler(input=>input.url.endsWith('/start')?f.initial:{status:'pending'});
  const controller=new AbortController();
  await assert.rejects(browserEnrollment({...f,signal:controller.signal,log:()=>{},openBrowser:()=>{},sleep:async()=>controller.abort()}),/interrupted/);
  const count=f.requests.length,before=process.env.CODEX_MESH_HOME,exitCode=process.exitCode,log=console.log;let output='';
  process.env.CODEX_MESH_HOME=f.root;console.log=text=>output+=text;
  try{await main(['doctor','--json'],{version:'0.6.0'});assert.equal(JSON.parse(output).checks[0].name,'browser authorization');assert.equal(f.requests.length,count);}
  finally{console.log=log;process.exitCode=exitCode;if(before===undefined)delete process.env.CODEX_MESH_HOME;else process.env.CODEX_MESH_HOME=before;}
}));

test('lost start response retries same local hashes and completes original request',async()=>fixture(async f=>{
  let lost=true;
  f.setHandler(input=>{
    if(input.url.endsWith('/start')){if(lost){lost=false;throw new Error('lost response');}return f.initial;}
    if(input.url.endsWith('/poll'))return {status:'approved'};
    if(input.url==='/v1/node/check')return {node_id:f.initial.node_id};
    return {status:'completed'};
  });
  await assert.rejects(browserEnrollment({...f,log:()=>{},openBrowser:()=>{}}),/500/);
  await browserEnrollment({...f,log:()=>{},openBrowser:()=>{}});
  const starts=f.requests.filter(x=>x.url.endsWith('/start'));
  assert.equal(starts.length,2);assert.deepEqual(starts[0].body,starts[1].body);
}));

test('cached authorization link is revalidated before opening or polling',async()=>fixture(async f=>{
  f.setHandler(input=>input.url.endsWith('/start')?f.initial:{status:'pending'});
  const controller=new AbortController();
  await assert.rejects(browserEnrollment({...f,signal:controller.signal,log:()=>{},openBrowser:()=>{},sleep:async()=>controller.abort()}),/interrupted/);
  const file=path.join(f.root,'enrollment.json'),saved=pendingEnrollment(f.root);
  saved.verification_uri='https://attacker.invalid/activate/'+saved.request_id;fs.writeFileSync(file,JSON.stringify(saved));
  const count=f.requests.length;
  await assert.rejects(browserEnrollment({...f,log:()=>{},openBrowser:()=>assert.fail('unsafe URL opened')}),/unsafe authorization URL/);
  assert.equal(f.requests.length,count);
}));

test('expired recovered request is cleared without losing an approved credential',async()=>fixture(async f=>{
  f.initial.expires_at=1;
  f.setHandler(input=>input.url.endsWith('/start')?f.initial:{status:'expired'});
  await assert.rejects(browserEnrollment({...f,log:()=>{},openBrowser:()=>{}}),/expired/);
  assert.equal(pendingEnrollment(f.root),null);assert.equal(fs.existsSync(path.join(f.root,'node.token')),false);
}));

test('only a rejected saved interactive credential offers browser reauthorization',()=>{
  const rejected=Object.assign(new Error('unauthorized'),{status:401});
  assert.equal(shouldOfferReauthorization(rejected,{}),true);
  assert.equal(shouldOfferReauthorization(rejected,{nonInteractive:true}),false);
  assert.equal(shouldOfferReauthorization(rejected,{tokenFile:'/private/node.token'}),false);
  for(const status of [400,403,404,500,undefined])assert.equal(shouldOfferReauthorization({status},{}),false);
});

test('setup can stage approved credentials without changing the running Node token and resume without opening a browser',async()=>fixture(async f=>{
  const tokenFile=path.join(f.root,'node.token'),oldToken='t'.repeat(48);
  fs.writeFileSync(tokenFile,oldToken+'\n',{mode:0o600});
  f.setHandler(input=>{
    if(input.url.endsWith('/start'))return f.initial;
    if(input.url.endsWith('/poll'))return {status:'approved'};
    if(input.url==='/v1/node/check')return {node_id:f.initial.node_id};
    return {status:'completed'};
  });
  const approved=await browserEnrollment({...f,deferActivation:true,log:()=>{},openBrowser:()=>{}});
  assert.equal(fs.readFileSync(tokenFile,'utf8'),oldToken+'\n');
  assert.equal(pendingEnrollment(f.root).authorized,true);
  const resumed=await browserEnrollment({...f,deferActivation:true,log:()=>{},openBrowser:()=>assert.fail('approved credential should not reopen browser')});
  assert.equal(resumed.token,approved.token);
  assert.equal(fs.readFileSync(tokenFile,'utf8'),oldToken+'\n');
  assert.equal(f.requests.filter(input=>input.url.endsWith('/start')).length,1);
}));
