#!/usr/bin/env node
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawn,spawnSync} from 'node:child_process';
import {loadBinary} from '../lib/platform.mjs';
try {
  const context=loadBinary(path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..'));
  let args=process.argv.slice(2);
  if(args[0]==='help'&&['setup','doctor'].includes(args[1]))args=[args[1],'--help'];
  if(!args.length||['--help','-h'].includes(args[0])) {
    const result=spawnSync(context.binary,['--help'],{stdio:'inherit'});
    console.log('\nPackaged user commands:\n  setup    Configure ordinary Codex, Node, MCP and Skill (setup --help)\n  doctor   Check installation without enrollment or inference (doctor --json)');
    process.exit(result.status??1);
  }
  if (['setup','doctor'].includes(args[0])) {
    const {main}=await import('../lib/onboarding.mjs');
    await main(args,context);
  } else {
    if (args[0] === 'agents') {
      const {savedAgentArgs}=await import('../lib/onboarding.mjs');
      args=savedAgentArgs(args);
    }
    const child=spawn(context.binary,args,{stdio:'inherit'});
    child.on('error',()=>{console.error('codex-mesh: unable to start packaged binary');process.exitCode=1;});
    for (const signal of ['SIGINT','SIGTERM','SIGHUP']) process.on(signal,()=>child.kill(signal));
    child.on('exit',(code,signal)=>{process.exitCode=code ?? (signal==='SIGINT'?130:1);});
  }
} catch(error) { console.error(`codex-mesh: ${error.message}`);process.exitCode=1; }
