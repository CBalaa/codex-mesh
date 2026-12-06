#!/usr/bin/env node
// Real browser approval of one test-owned enrollment; secrets only from a private file.
import fs from 'node:fs';
import {parseArgs} from 'node:util';
import {createRequire} from 'node:module';
const {values}=parseArgs({options:{url:{type:'string'},'token-file':{type:'string'},evidence:{type:'string'}}});
if(!values.url||!values['token-file']||!values.evidence)throw new Error('Use --url URL --token-file PRIVATE_FILE --evidence NEW_FILE');
if(fs.existsSync(values.evidence))throw new Error('Refusing to overwrite evidence');
const url=new URL(values.url);
if(url.protocol!=='https:'&&!(url.protocol==='http:'&&['127.0.0.1','localhost','[::1]'].includes(url.hostname)))throw new Error('Use verified HTTPS or loopback HTTP');
const stat=fs.lstatSync(values['token-file']);
if(!stat.isFile()||stat.isSymbolicLink()||stat.uid!==process.getuid()||(stat.mode&0o077))throw new Error('Token file must be private and owned');
const token=fs.readFileSync(values['token-file'],'utf8').trim();
const require=createRequire(import.meta.url);
const {chromium}=require(process.env.CODEX_MESH_PLAYWRIGHT_MODULE||'playwright');
const browser=await chromium.launch({headless:true});
const result={checks:{},passed:false};
try {
  const context=await browser.newContext();const page=await context.newPage();const errors=[];const outgoing=[];
  page.on('pageerror',()=>errors.push('page error'));
  page.on('request',r=>outgoing.push({url:r.url(),body:r.postData()||''}));
  const response=await page.goto(url.href);
  result.checks.assets=response.ok();
  result.checks.securityHeaders=response.headers()['cache-control']==='no-store'&&response.headers()['content-security-policy']?.includes("connect-src 'self'");
  await page.locator('#login-form').waitFor({state:'visible'});
  result.checks.officialLoginTemplate=await page.locator('main.container article.login-card').count()===1;
  result.checks.loginReturnsToActivation=new URL(page.url()).pathname==='/login'&&new URL(page.url()).searchParams.get('next')===url.pathname;
  await page.locator('.token-login summary').click();
  await page.locator('#token').fill(token);
  await page.locator('#token-connect').click();
  await page.locator('#request-panel').waitFor({state:'visible'});
  result.checks.machineAndCode=!!(await page.locator('#node-name').textContent())&&/^[A-Z0-9-]{4,32}$/.test(await page.locator('#user-code').textContent());
  result.checks.confirmationRequired=await page.locator('#approve').isDisabled();
  await page.locator('#confirm-code').check();
  await page.locator('#approve').click();
  await page.waitForFunction(()=>['approved','completed'].includes(document.querySelector('#status').dataset.state),{},{timeout:20000});
  result.checks.approved=true;
  result.checks.noSeparateTokenPrompt=await page.locator('#token').count()===0;
  result.checks.noBrowserTokenStorage=await page.evaluate(()=>localStorage.length===0&&sessionStorage.length===0&&document.cookie==='');
  const cookies=await context.cookies(),session=cookies.find(cookie=>cookie.name==='codex_mesh_session');
  result.checks.httpOnlyManagementSession=!!session?.httpOnly&&session.sameSite==='Strict'&&!session.value.includes(token);
  result.checks.noTokenInUrlOrBody=outgoing.every(r=>!r.url.includes(token)&&!r.body.includes(token));
  result.checks.sameOriginRequests=outgoing.every(r=>new URL(r.url).origin===url.origin);
  await page.reload();
  await page.waitForFunction(()=>['approved','completed'].includes(document.querySelector('#status').dataset.state));
  result.checks.reloadShowsTerminalStatus=true;
  await page.setViewportSize({width:390,height:844});
  result.checks.mobileLayout=await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth);
  result.checks.noPageErrors=errors.length===0;
  result.passed=Object.values(result.checks).every(Boolean);
} catch(error) {result.error=error.message;}
finally {await browser.close();fs.writeFileSync(values.evidence,JSON.stringify(result,null,2)+'\n',{mode:0o600,flag:'wx'});}
console.log(JSON.stringify(result));
if(!result.passed)process.exitCode=1;
