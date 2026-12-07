import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';

const script = fs.readFileSync(new URL('../../crates/mesh/src/web/dashboard.js', import.meta.url), 'utf8');
const flush = async () => { for (let i = 0; i < 6; i++) await new Promise(resolve => setImmediate(resolve)); };
const response = (status, value = {}) => ({ok: status >= 200 && status < 300, status, json: async () => value});

function fixture({count = 2} = {}) {
  const state = {
    cookie: true, calls: [], deletions: [], redirect: '',
    account: {account_id: 'legacy', username: 'owner', is_admin: false, disabled: false},
    accounts: [], invitations: [],
    nodes: [{node_id: 'node-1', node_name: 'host', hostname: 'machine', connection_status: 'online', last_seen_at: 1}],
    agents: Array.from({length: count}, (_, i) => ({
      session_id: 'thread-' + i, name: i === 0 ? '<img src=x onerror=alert(1)>' : 'agent-' + i,
      cwd: '/native/path', node_id: 'node-1', node_name: 'host', task_status: 'idle', connection_status: 'online'
    }))
  };
  state.fetch = async (url, options = {}) => {
    assert.equal(options.redirect, 'error'); assert.equal(options.credentials, 'same-origin'); assert.equal(options.cache, 'no-store');
    if (url === '/v1/web/session') {
      if (options.method === 'POST') {
        if (options.headers.Authorization !== 'Bearer ' + 'a'.repeat(40)) return response(401);
        state.cookie = true; return response(200, {authenticated: true});
      }
      if (options.method === 'DELETE') { state.cookie = false; return response(200, {authenticated: false}); }
      return response(state.cookie ? 200 : 401, {authenticated: state.cookie, account: state.account});
    }
    if (url === '/v1/invitations') {
      if (options.method === 'POST') return response(200, {code: 'a'.repeat(64), invite_id: 'invite-1', status: 'active'});
      return response(200, {invitations: state.invitations});
    }
    assert.equal(url, '/v1/rpc');
    if (!state.cookie) return response(401);
    const request = JSON.parse(options.body); state.calls.push(request);
    if (request.method === 'mesh.list_nodes') return response(200, {result: state.nodes});
    if (request.method === 'mesh.list_agents') {
      const offset = request.params.offset, page = state.agents.slice(offset, offset + request.params.limit);
      return response(200, {result: {total: state.agents.length, agents: page}});
    }
    if (request.method === 'mesh.delete_agent') {
      state.deletions.push(request); state.agents = state.agents.filter(agent => agent.session_id !== request.params.session_id);
      return response(200, {result: {membership_status: 'left'}});
    }
    if (request.method === 'mesh.delete_node') {
      state.deletions.push(request); state.nodes = state.nodes.filter(node => node.node_id !== request.params.node_id);
      state.agents = state.agents.filter(agent => agent.node_id !== request.params.node_id);
      return response(200, {result: {deleted: true}});
    }
    assert.fail(request.method);
  };
  return state;
}

function page(state) {
  class Element {
    constructor(tag = '') { this.tag = tag; this.children = []; this.listeners = {}; this.value = ''; this.hidden = false; this.checked = true; this.textContent = ''; this.disabled = false; this.className = ''; this.attributes = {}; }
    append(...children) { this.children.push(...children); }
    replaceChildren(...children) { this.children = children; }
    addEventListener(name, callback) { this.listeners[name] = callback; }
    setAttribute(name, value) { this.attributes[name] = value; }
  }
  const elements = new Map(), created = [];
  const get = id => { if (!elements.has(id)) elements.set(id, new Element('#' + id)); return elements.get(id); };
  get('dashboard').hidden = true;
  const context = vm.createContext({
    document: {getElementById: get, createElement: tag => { const item = new Element(tag); created.push(item); return item; }, hidden: false},
    window: {confirm: () => true, addEventListener() {}},
    location: {host: 'mesh.example.test', pathname: '/', replace: url => { state.redirect = url; }}, AbortSignal,
    setInterval: callback => { context.timer = callback; }, fetch: state.fetch
  });
  const current = () => {
    const items = [], visit = item => { for (const child of item.children) { items.push(child); visit(child); } };
    visit(get('node-list')); return items;
  };
  const rows = () => current().filter(item => item.tag === 'tbody').flatMap(body => body.children);
  const buttons = label => current().filter(item => item.tag === 'button' && item.textContent === label);
  return {
    state, context, get, rows, buttons,
    async start() { vm.runInContext(script, context); await flush(); },
    async login() { await flush(); }
  };
}

test('dashboard uses an HttpOnly session flow, restores on reload, paginates and groups agents', async () => {
  const state = fixture({count: 501}), first = page(state);
  await first.start();
  assert.equal(first.get('dashboard').hidden, false);
  await first.login();
  assert.equal(first.get('status').textContent, '');
  assert.equal(first.get('agent-count').textContent, '501');
  assert.equal(first.rows().length, 501);
  assert.equal(first.rows()[0].children[0].textContent, '<img src=x onerror=alert(1)>');
  assert.equal(first.rows()[0].children[3].textContent, '/native/path');
  assert.deepEqual(state.calls.filter(call => call.method === 'mesh.list_agents').map(call => call.params.offset), [0, 500]);
  assert.equal(first.get('node-list').children.length, 1);
  first.get('search').value = 'thread-500'; first.get('search').listeners.input();
  assert.equal(first.rows().length, 1);
  first.get('search').value = ''; first.get('search').listeners.input();
  first.buttons('收起').at(-1).listeners.click();
  assert.equal(first.get('node-list').children[0].children.length, 1);

  const second = page(state); await second.start();
  assert.equal(second.get('dashboard').hidden, false);
  assert.equal(second.get('account-name').textContent, 'owner');
  assert.equal(state.calls.some(call => call.method === 'web.login'), false);
  second.get('disconnect').listeners.click(); await flush();
  assert.equal(state.cookie, false);
  assert.equal(second.get('node-list').children.length, 0);
  assert.equal(second.get('dashboard').hidden, true);
  const before = state.calls.length; second.context.timer(); await flush();
  assert.equal(state.calls.length, before);
});

test('agent and node buttons issue authenticated deletion RPCs and rerender containment', async () => {
  const state = fixture({count: 1}), current = page(state);
  await current.start(); await current.login();
  assert.equal(current.rows().length, 1);
  current.buttons('删除').at(-1).listeners.click(); await flush();
  assert.equal(state.deletions[0].method, 'mesh.delete_agent');
  assert.equal(state.deletions[0].params.session_id, 'thread-0');
  assert.equal(current.get('agent-count').textContent, '0');
  assert.equal(current.rows().length, 0);
  assert.equal(current.get('node-list').children.length, 1);
  current.buttons('删除节点').at(-1).listeners.click(); await flush();
  assert.equal(state.deletions[1].method, 'mesh.delete_node');
  assert.equal(state.deletions[1].params.node_id, 'node-1');
  assert.equal(current.get('node-count').textContent, '0');
  assert.equal(current.get('node-list').children.length, 0);
});


test('unauthenticated dashboard leaves Mesh data hidden and returns to login', async () => {
  const state = fixture(); state.cookie = false;
  const current = page(state); await current.start();
  assert.equal(current.get('dashboard').hidden, true);
  assert.equal(state.redirect, '/login');
  assert.equal(current.get('node-list').children.length, 0);
  assert.equal(state.calls.length, 0);
});

test('missing or invalid node activity never renders the Unix epoch or an invalid date', async () => {
  for (const timestamp of [0, -1, null, undefined, '0', 1e20]) {
    const state = fixture({count: 0}); state.nodes[0].last_seen_at = timestamp;
    const current = page(state); await current.start();
    const metadata = current.get('node-list').children[0].children[0].children[1];
    assert.equal(metadata.children[3].textContent, '最近活动：—');
  }
});
