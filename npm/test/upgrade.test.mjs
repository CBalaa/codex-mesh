import test from 'node:test';
import assert from 'node:assert/strict';
import {verifyUpgrade} from '../lib/onboarding.mjs';

const nodeId='11111111-1111-4111-8111-111111111111';
const sessionId='22222222-2222-4222-8222-222222222222';
const health={node_id:nodeId,enrolled_count:3,active_count:0};
const membership={node_id:nodeId,enrolled_count:0,left_count:2,archived_count:1,sessions:[]};

test('legacy health counts including left and archived sessions do not permanently block setup',()=>{
  assert.doesNotThrow(()=>verifyUpgrade(health,membership));
});

test('actual enrollment defers setup with original thread IDs and explicit recovery instructions',()=>{
  const joined={...membership,enrolled_count:1,sessions:[{session_id:sessionId}]};
  assert.throws(()=>verifyUpgrade(health,joined),error=>{
    assert.match(error.message,/1 enrolled session\(s\), 0 active/);
    assert.ok(error.message.includes(sessionId));
    assert.match(error.message,/website|new session/);
    assert.match(error.message,/setup --reset-node/);
    return true;
  });
  assert.doesNotThrow(()=>verifyUpgrade(health,joined,true));
});

test('active work still defers setup even when explicit reset is requested or membership was left',()=>{
  for(const reset of [false,true])assert.throws(()=>verifyUpgrade({...health,active_count:1},membership,reset),/1 active session/);
});

test('invalid health, identity mismatch or incomplete membership fail closed',()=>{
  for(const invalid of [{active_count:undefined},{active_count:-1},{node_id:'other'}])assert.throws(()=>verifyUpgrade({...health,...invalid},membership,true),/Cannot verify/);
  for(const invalid of [{enrolled_count:undefined},{enrolled_count:-1},{enrolled_count:1},{sessions:null}])assert.throws(()=>verifyUpgrade(health,{...membership,...invalid},true),/Cannot verify/);
});
