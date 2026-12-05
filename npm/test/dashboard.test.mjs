import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';

// Exercise the shipped script against a minimal DOM and real fetch-shaped RPC
// responses. The fixture includes peer text that must remain text, never markup.
test('dashboard paginates joined metadata, keeps credential in memory and clears on disconnect', async () => {
  class Element {
    children = []; listeners = {}; value = ''; hidden = false; checked = true;
    textContent = ''; disabled = false; className = '';
    append(child) { this.children.push(child); }
    replaceChildren(...children) { this.children = children; }
    addEventListener(name, callback) { this.listeners[name] = callback; }
  }
  const elements = new Map();
  const get = id => {
    if (!elements.has(id)) elements.set(id, new Element());
    return elements.get(id);
  };
  let timer;
  const calls = [];
  const context = vm.createContext({
    document: {getElementById: get, createElement: () => new Element(), hidden: false},
    location: {host: 'mesh.example.test'},
    AbortSignal,
    setInterval: callback => { timer = callback; },
    fetch: async (url, options) => {
      assert.equal(url, '/v1/rpc');
      assert.equal(options.redirect, 'error');
      assert.equal(options.credentials, 'omit');
      assert.equal(options.cache, 'no-store');
      assert.equal(options.headers.Authorization, 'Bearer ' + 'a'.repeat(40));
      const request = JSON.parse(options.body); calls.push(request);
      assert.ok(['mesh.list_nodes', 'mesh.list_agents'].includes(request.method));
      let result;
      if (request.method === 'mesh.list_nodes') {
        result = [{node_id: 'node-1', node_name: 'host', hostname: 'host', connection_status: 'online', last_seen_at: 1}];
      } else {
        const offset = request.params.offset;
        assert.equal(request.params.limit, 500);
        const count = offset === 0 ? 500 : 1;
        result = {total: 501, agents: Array.from({length: count}, (_, i) => ({
          session_id: 'thread-' + (offset + i), name: '<img src=x onerror=alert(1)>',
          cwd: '/native/path', node_name: 'host', task_status: 'idle', connection_status: 'online'
        }))};
      }
      return {ok: true, status: 200, json: async () => ({result})};
    }
  });
  vm.runInContext(fs.readFileSync(new URL('../../crates/mesh/src/web/dashboard.js', import.meta.url), 'utf8'), context);
  get('token').value = 'a'.repeat(40);
  get('login-form').listeners.submit({preventDefault() {}});
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(get('token').value, '');
  assert.equal(get('status').textContent, '');
  assert.equal(get('agent-count').textContent, '501');
  assert.equal(get('agents').children.length, 501);
  assert.equal(get('agents').children[0].children[0].textContent, '<img src=x onerror=alert(1)>');
  assert.equal(get('agents').children[0].children[4].textContent, '/native/path');
  assert.deepEqual(calls.filter(c => c.method === 'mesh.list_agents').map(c => c.params.offset), [0, 500]);
  assert.equal(get('node-count').textContent, '1');
  assert.equal(get('online-count').textContent, '1');
  get('search').value = 'thread-500'; get('search').listeners.input();
  assert.equal(get('agents').children.length, 1);
  get('disconnect').listeners.click();
  assert.equal(get('agents').children.length, 0);
  assert.equal(get('nodes').children.length, 0);
  assert.equal(get('dashboard').hidden, true);
  const before = calls.length; timer();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(calls.length, before);
});
