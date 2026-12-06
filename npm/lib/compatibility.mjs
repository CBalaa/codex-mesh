import {execFile} from 'node:child_process';
import {promisify} from 'node:util';

const execute=promisify(execFile);
function major(version) {
  if(typeof version!=='string')return null;
  const match=/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/.exec(version);
  if(!match||match[0]!==version||match[4]?.split('.').some(part=>/^0\d+$/.test(part)))return null;
  return match[1];
}

export function validateHubCompatibility(grant,version) {
  if(grant?.protocol_version!==1)throw new Error(`Hub Mesh protocol ${grant?.protocol_version??'unknown'} is incompatible; this package requires protocol 1`);
  const packageMajor=major(version),hubMajor=major(grant.version);
  if(packageMajor===null||hubMajor===null||packageMajor!==hubMajor)throw new Error(`Hub ${grant.version??'unknown'} is not compatible with package ${version}; Hub and package must have the same major version`);
}

export async function daemonCapabilities(binary,socket) {
  let output,failed=false;
  try {({stdout:output}=await execute(binary,['daemon-check','--socket',socket],{encoding:'utf8',timeout:20000,maxBuffer:65536}));}
  catch(error) {
    if(error.code!==1||error.killed||!error.stdout)throw new Error('Cannot probe owning Codex daemon interfaces; check its socket/connectivity and the Mesh binary');
    output=error.stdout;failed=true;
  }
  let report;
  try {report=JSON.parse(output);}catch{throw new Error('Invalid Codex daemon capability report; rerun setup with the packaged Mesh binary');}
  if(!Array.isArray(report.checks)||!report.checks.length)throw new Error('Incomplete Codex daemon capability report');
  const failures=report.checks.filter(check=>check.ok!==true);
  if(report.ok!==true||failures.length)throw new Error('Required Codex daemon interface checks failed: '+(failures.map(check=>`${check.method} (${check.status})`).join(', ')||'incomplete report'));
  if(failed)throw new Error('Codex daemon capability probe exited unsuccessfully despite a successful report');
  return report;
}
