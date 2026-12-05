#!/usr/bin/env node
// Read-only operator acceptance against an already running Hub. No joins or inference.
import fs from 'node:fs';
import {createRequire} from 'node:module';
const require=createRequire(import.meta.url);
const {chromium}=require(process.env.CODEX_MESH_PLAYWRIGHT_MODULE||'playwright');
const [url,tokenFile]=process.argv.slice(2);
if(!url||!tokenFile)throw new Error('Usage: probe-hub-web.mjs <trusted Hub origin> <private management token file>');
const origin=new URL(url);
if(origin.protocol!=='https:'&&!['127.0.0.1','localhost','[::1]'].includes(origin.hostname))throw new Error('Use trusted HTTPS or loopback');
const info=fs.lstatSync(tokenFile);
if(!info.isFile()||info.isSymbolicLink()||info.uid!==process.getuid()||(info.mode&0o077))throw new Error('Management token must be a private owned regular file');
const token=fs.readFileSync(tokenFile,'utf8').trim();
const browser=await chromium.launch({headless:true});
const checks={};
try {
 const context=await browser.newContext();const page=await context.newPage();
 const methods=[];const pageErrors=[];
 page.on('pageerror',e=>pageErrors.push(e.message));
 page.on('request',r=>{if(r.url()===new URL('/v1/rpc',origin).href)methods.push(r.postDataJSON()?.method);});
 const response=await page.goto(origin.href);checks.assets=response.ok();
 checks.securityHeaders=response.headers()['content-security-policy']?.includes("connect-src 'self'")&&response.headers()['cache-control']==='no-store';
 const noAuth=await context.request.post(new URL('/v1/rpc',origin).href,{data:{id:'web-probe',method:'mesh.list_agents',params:{limit:1}}});
 checks.unauthenticatedRejected=noAuth.status()===401;
 await page.locator('#token').fill('invalid-test-management-credential-0000');
 await page.locator('#connect').click();
 await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('认证失败'));
 checks.invalidCredentialRejected=true;
 await page.locator('#token').fill(token);await page.locator('#connect').click();
 await page.locator('#dashboard').waitFor({state:'visible'});
 checks.authenticatedMetadata=Number.isInteger(Number(await page.locator('#agent-count').textContent()));
 checks.credentialInputCleared=await page.locator('#token').inputValue()==='';
 const cookies=await context.cookies();const session=cookies.find(cookie=>cookie.name==='codex_mesh_session');
 checks.httpOnlySessionCookie=!!session?.httpOnly&&session.sameSite==='Strict'&&!session.value.includes(token);
 checks.noPersistentBrowserToken=await page.evaluate(()=>localStorage.length===0&&sessionStorage.length===0&&document.cookie==='');
 await page.reload();await page.locator('#dashboard').waitFor({state:'visible'});
 checks.reloadRestoresSession=await page.locator('#token').inputValue()==='';
 checks.onlyReadMetadata=methods.every(m=>['mesh.list_agents','mesh.list_nodes'].includes(m));
 checks.noPageErrors=pageErrors.length===0;
 const counts={agents:await page.locator('#agent-count').textContent(),nodes:await page.locator('#node-count').textContent()};
 if(Number(counts.nodes)>0){
  checks.nodesContainAgents=await page.locator('.node-group').count()===Number(counts.nodes);
  await page.locator('.node-group').first.getByRole('button',{name:'收起',exact:true}).click();
  checks.nodeCollapses=await page.locator('.node-group').first.locator('.node-agents').count()===0;
  await page.locator('.node-group').first.getByRole('button',{name:'展开',exact:true}).click();
 }
 await page.setViewportSize({width:390,height:844});
 checks.mobileLayout=await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth);
 if(process.env.CODEX_MESH_WEB_SCREENSHOT)await page.screenshot({path:process.env.CODEX_MESH_WEB_SCREENSHOT,fullPage:true});
 await page.locator('#disconnect').click();await page.locator('#login-panel').waitFor({state:'visible'});
 checks.disconnectClearsRows=await page.locator('#node-list').evaluate(element=>element.childElementCount===0)&&await page.locator('#dashboard').isHidden();
 checks.logoutClearsCookie=(await context.cookies()).every(cookie=>cookie.name!=='codex_mesh_session');
 console.log(JSON.stringify({checks,counts,passed:Object.values(checks).every(Boolean)},null,2));
 if(!Object.values(checks).every(Boolean))process.exitCode=1;
} finally {await browser.close();}
