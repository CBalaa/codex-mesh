import test from 'node:test';
import assert from 'node:assert/strict';
import {main} from '../lib/onboarding.mjs';

test('setup help uses enrolled session projects instead of manual directories',async()=>{
  const original=console.log;const output=[];
  console.log=value=>output.push(value);
  try{await main(['setup','--help'],{version:'0.7.0'});}finally{console.log=original;}
  const help=output.join('\n');
  assert.doesNotMatch(help,/--allow-dir|Allowed project directory|default to your home/);
  assert.match(help,/explicitly joined native sessions/);
  assert.match(help,/leave Mesh sessions/);
});

test('removed manual directory option fails before setup side effects',async()=>{
  await assert.rejects(main(['setup','--allow-dir','/absent/project'],{version:'0.7.0'}),/Unknown or missing option --allow-dir/);
});
