'use strict';
(() => {
  const byId = id => document.getElementById(id);
  let credential = '', agents = [], busy = false, epoch = 0;
  const status = text => { byId('status').textContent = text; };
  const text = value => typeof value === 'string' ? value : '—';
  function cell(row, value, className) {
    const td = document.createElement('td');
    td.textContent = text(value);
    if (className) td.className = className;
    row.append(td);
    return td;
  }
  function labelCell(row, name, id) {
    const td = cell(row, name), sub = document.createElement('span');
    sub.className = 'sub'; sub.textContent = text(id); td.append(sub);
  }
  function stateCell(row, state) {
    const td = document.createElement('td'), span = document.createElement('span');
    span.className = state === 'online' ? 'state online' : 'state';
    span.textContent = text(state); td.append(span); row.append(td);
  }
  function renderAgents() {
    const query = byId('search').value.trim().toLowerCase();
    const rows = agents.filter(a => [a.name, a.session_id, a.node_name, a.hostname].some(v => text(v).toLowerCase().includes(query)));
    byId('agents').replaceChildren();
    for (const a of rows) {
      const tr = document.createElement('tr');
      labelCell(tr, a.name, a.session_id); cell(tr, a.node_name); stateCell(tr, a.task_status);
      stateCell(tr, a.connection_status); cell(tr, a.cwd, 'path'); byId('agents').append(tr);
    }
    byId('agents-empty').hidden = rows.length !== 0;
  }
  function renderNodes(nodes) {
    byId('nodes').replaceChildren();
    for (const n of nodes) {
      const tr = document.createElement('tr');
      labelCell(tr, n.node_name, n.node_id); cell(tr, n.hostname); stateCell(tr, n.connection_status);
      cell(tr, Number.isFinite(n.last_seen_at) ? new Date(n.last_seen_at * 1000).toLocaleString() : '—');
      byId('nodes').append(tr);
    }
    byId('nodes-empty').hidden = nodes.length !== 0;
    byId('node-count').textContent = String(nodes.length);
    byId('online-count').textContent = String(nodes.filter(n => n.connection_status === 'online').length);
  }
  async function rpc(method, params, token) {
    // This dashboard has no write actions; requests use only these two metadata methods.
    if (!['mesh.list_agents', 'mesh.list_nodes'].includes(method)) throw new Error('不支持的管理操作');
    const response = await fetch('/v1/rpc', {
      method: 'POST', credentials: 'omit', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000),
      headers: {'Content-Type': 'application/json', Authorization: 'Bearer ' + token},
      body: JSON.stringify({id: 'web-overview', method, params})
    });
    if (response.status === 401 || response.status === 403) throw new Error('认证失败：请使用管理凭据，而非节点凭据。');
    if (!response.ok) throw new Error('Hub 请求失败（HTTP ' + response.status + '）');
    const data = await response.json();
    if (data.error) throw new Error('Hub 拒绝查询：请检查管理凭据的读取权限。');
    return data.result;
  }
  async function listAgents(token) {
    const all = new Map(); let offset = 0;
    while (true) {
      const page = await rpc('mesh.list_agents', {offset, limit: 500}, token);
      if (!Array.isArray(page?.agents) || !Number.isInteger(page.total) || page.total < 0) throw new Error('Hub 返回了无效的 Agent 列表');
      for (const agent of page.agents) {
        if (typeof agent.session_id !== 'string') throw new Error('Agent 缺少原生 Thread ID');
        all.set(agent.session_id, agent);
      }
      offset += page.agents.length;
      if (offset >= page.total || !page.agents.length) return [...all.values()];
      if (offset >= 100000) throw new Error('列表过大或持续变化，请稍后重新刷新');
    }
  }
  async function refresh() {
    if (!credential || busy) return;
    busy = true; const currentEpoch = epoch, token = credential;
    byId('refresh').disabled = true; byId('connect').disabled = true;
    try {
      const [nextAgents, nodes] = await Promise.all([listAgents(token), rpc('mesh.list_nodes', {}, token)]);
      if (currentEpoch !== epoch) return;
      if (!Array.isArray(nodes)) throw new Error('Hub 返回了无效的节点列表');
      agents = nextAgents; renderAgents(); renderNodes(nodes);
      byId('agent-count').textContent = String(agents.length);
      byId('updated').textContent = '更新于 ' + new Date().toLocaleTimeString();
      byId('login-panel').hidden = true; byId('dashboard').hidden = false;
      byId('connection').textContent = '已连接 · ' + location.host; status('');
    } catch (error) {
      if (currentEpoch === epoch) status(error.name === 'TimeoutError' ? 'Hub 响应超时，请检查连接后重试。' : error.message || '连接失败，请重试。');
    } finally {
      busy = false; byId('refresh').disabled = false; byId('connect').disabled = false;
    }
  }
  byId('login-form').addEventListener('submit', event => {
    event.preventDefault();
    const token = byId('token').value.trim(); byId('token').value = '';
    if (token.length < 32 || token.length > 256 || /[\r\n]/.test(token)) { status('管理凭据格式不正确。'); return; }
    credential = token; epoch++; refresh();
  });
  byId('disconnect').addEventListener('click', () => {
    credential = ''; epoch++; agents = []; byId('token').value = ''; byId('search').value = '';
    byId('agents').replaceChildren(); byId('nodes').replaceChildren();
    byId('login-panel').hidden = false; byId('dashboard').hidden = true;
    byId('connection').textContent = '未连接'; status('');
  });
  byId('refresh').addEventListener('click', refresh);
  byId('search').addEventListener('input', renderAgents);
  setInterval(() => { if (byId('auto-refresh').checked && !document.hidden) refresh(); }, 10000);
})();
