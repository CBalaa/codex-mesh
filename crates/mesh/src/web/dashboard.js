'use strict';
(() => {
  const byId = id => document.getElementById(id);
  const methods = ['mesh.list_agents', 'mesh.list_nodes', 'mesh.delete_agent', 'mesh.delete_node'];
  let agents = [], nodes = [], busy = false, connected = false, epoch = 0;
  const collapsed = new Set();
  const status = text => { byId('status').textContent = text; };
  const text = value => typeof value === 'string' && value ? value : '—';
  function element(tag, className, value) {
    const item = document.createElement(tag);
    if (className) item.className = className;
    if (value !== undefined) item.textContent = value;
    return item;
  }
  function cell(row, value, className) {
    const td = element('td', className, text(value)); row.append(td); return td;
  }
  function labelCell(row, name, id) {
    const td = cell(row, name || '未命名 Agent');
    td.append(element('span', 'sub', text(id)));
  }
  function stateCell(row, state) {
    const td = document.createElement('td');
    td.append(element('span', state === 'online' ? 'state online' : 'state', text(state)));
    row.append(td);
  }
  function actionCell(row, label, action) {
    const td = document.createElement('td'), button = element('button', 'danger', label);
    button.type = 'button'; button.addEventListener('click', action); td.append(button); row.append(td);
  }
  function matchesAgent(agent, query) {
    return [agent.name, agent.session_id, agent.cwd].some(value => text(value).toLowerCase().includes(query));
  }
  function matchesNode(node, query) {
    return [node.node_name, node.node_id, node.hostname].some(value => text(value).toLowerCase().includes(query));
  }
  function agentTable(rows) {
    const table = document.createElement('table'), thead = document.createElement('thead');
    const header = document.createElement('tr');
    for (const label of ['Agent / 原生 Thread ID', '任务状态', '连接', '原生工作目录', '操作']) {
      header.append(element('th', '', label));
    }
    thead.append(header); table.append(thead);
    const body = document.createElement('tbody');
    for (const agent of rows) {
      const tr = document.createElement('tr');
      labelCell(tr, agent.name, agent.session_id); stateCell(tr, agent.task_status);
      stateCell(tr, agent.connection_status); cell(tr, agent.cwd, 'path');
      actionCell(tr, '删除', () => {
        const name = agent.name || agent.session_id;
        if (window.confirm(`确认从 Mesh 移除 Agent“${name}”？\n原生 Codex 会话和历史不会删除。`)) {
          void mutate('mesh.delete_agent', {session_id: agent.session_id}, 'Agent 已从 Mesh 移除。');
        }
      });
      body.append(tr);
    }
    table.append(body);
    return table;
  }
  function renderOverview() {
    const query = byId('search').value.trim().toLowerCase(), list = byId('node-list');
    list.replaceChildren(); let visible = 0;
    for (const node of nodes) {
      const owned = agents.filter(agent => agent.node_id === node.node_id);
      const nodeMatch = matchesNode(node, query);
      if (query && !nodeMatch && !owned.some(agent => matchesAgent(agent, query))) continue;
      const rows = !query || nodeMatch ? owned : owned.filter(agent => matchesAgent(agent, query));
      const group = element('section', 'node-group'), head = element('div', 'node-head');
      const identity = element('div', 'node-identity');
      identity.append(element('strong', '', text(node.node_name)), element('span', 'sub', text(node.node_id)));
      head.append(identity);
      const metadata = element('div', 'node-meta');
      metadata.append(element('span', '', '主机：' + text(node.hostname)));
      metadata.append(element('span', node.connection_status === 'online' ? 'state online' : 'state', text(node.connection_status)));
      metadata.append(element('span', '', `${owned.length} 个 Agent`));
      metadata.append(element('span', '', '最近活动：' + (Number.isFinite(node.last_seen_at) ? new Date(node.last_seen_at * 1000).toLocaleString() : '—')));
      head.append(metadata);
      const actions = element('div', 'row node-actions'), toggle = element('button', 'secondary', collapsed.has(node.node_id) ? '展开' : '收起');
      toggle.type = 'button'; toggle.setAttribute('aria-expanded', String(!collapsed.has(node.node_id)));
      toggle.addEventListener('click', () => {
        if (collapsed.has(node.node_id)) collapsed.delete(node.node_id); else collapsed.add(node.node_id);
        renderOverview();
      });
      actions.append(toggle);
      const remove = element('button', 'danger', '删除节点'); remove.type = 'button';
      remove.addEventListener('click', () => {
        if (window.confirm(`确认删除节点“${text(node.node_name)}”？\n将撤销该节点的服务端凭据，并移除其 Hub 节点及 ${owned.length} 个 Agent 记录。\n不会删除机器上的原生 Codex 历史。`)) {
          void mutate('mesh.delete_node', {node_id: node.node_id}, '节点凭据及 Hub 记录已删除。');
        }
      });
      actions.append(remove); head.append(actions); group.append(head);
      if (!collapsed.has(node.node_id)) {
        const content = element('div', 'node-agents');
        if (rows.length) {
          const wrap = element('div', 'table-wrap'); wrap.append(agentTable(rows)); content.append(wrap);
        } else content.append(element('p', 'empty', query ? '此节点没有匹配的 Agent。' : '此节点暂无已加入的 Agent。'));
        group.append(content);
      }
      list.append(group); visible++;
    }
    byId('nodes-empty').hidden = visible !== 0;
  }
  async function rpc(method, params) {
    if (!methods.includes(method)) throw new Error('不支持的管理操作');
    const response = await fetch('/v1/rpc', {
      method: 'POST', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000),
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({id: 'web-management', method, params})
    });
    if (response.status === 401 || response.status === 403) {
      const error = new Error('管理会话已失效，请重新输入管理凭据。'); error.auth = true; throw error;
    }
    if (!response.ok) throw new Error('Hub 请求失败（HTTP ' + response.status + '）');
    const data = await response.json();
    if (data.error) throw new Error(data.error.message || 'Hub 拒绝了此操作，请检查管理凭据权限。');
    return data.result;
  }
  async function listAgents() {
    const all = new Map(); let offset = 0;
    while (true) {
      const page = await rpc('mesh.list_agents', {offset, limit: 500});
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
  function clearView() {
    agents = []; nodes = []; byId('token').value = ''; byId('search').value = '';
    byId('node-list').replaceChildren(); byId('agent-count').textContent = '0';
    byId('node-count').textContent = '0'; byId('online-count').textContent = '0';
    byId('login-panel').hidden = false; byId('dashboard').hidden = true;
    byId('connection').textContent = '未连接';
  }
  async function refresh(initial = false) {
    if (busy || (!connected && !initial)) return false;
    busy = true; const currentEpoch = epoch;
    byId('refresh').disabled = true; byId('connect').disabled = true;
    try {
      const [nextAgents, nextNodes] = await Promise.all([listAgents(), rpc('mesh.list_nodes', {})]);
      if (currentEpoch !== epoch) return false;
      if (!Array.isArray(nextNodes)) throw new Error('Hub 返回了无效的节点列表');
      agents = nextAgents; nodes = nextNodes; connected = true; renderOverview();
      byId('agent-count').textContent = String(agents.length);
      byId('node-count').textContent = String(nodes.length);
      byId('online-count').textContent = String(nodes.filter(node => node.connection_status === 'online').length);
      byId('updated').textContent = '更新于 ' + new Date().toLocaleTimeString();
      byId('login-panel').hidden = true; byId('dashboard').hidden = false;
      byId('connection').textContent = '已连接 · ' + location.host; status('');
      return true;
    } catch (error) {
      if (currentEpoch === epoch) {
        if (error.auth) {
          connected = false; epoch++; clearView(); status(initial ? '' : '管理会话已过期，请重新登录。');
        } else status(error.name === 'TimeoutError' ? 'Hub 响应超时，请检查连接后重试。' : error.message || '连接失败，请重试。');
      }
      return false;
    } finally {
      busy = false; byId('refresh').disabled = false; byId('connect').disabled = false;
    }
  }
  async function mutate(method, params, success) {
    if (busy || !connected) return;
    busy = true; byId('refresh').disabled = true;
    try {
      await rpc(method, params);
      busy = false;
      if (await refresh()) status(success);
    } catch (error) {
      status(error.message || '删除失败，请重试。');
      if (error.auth) { connected = false; epoch++; clearView(); }
    } finally {
      busy = false; byId('refresh').disabled = false;
    }
  }
  byId('login-form').addEventListener('submit', event => {
    event.preventDefault(); if (busy) return;
    const token = byId('token').value.trim(); byId('token').value = '';
    if (token.length < 32 || token.length > 256 || /[\r\n]/.test(token)) { status('管理凭据格式不正确。'); return; }
    busy = true; byId('connect').disabled = true;
    void fetch('/v1/web/session', {
      method: 'POST', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000), headers: {Authorization: 'Bearer ' + token}
    }).then(async response => {
      if (!response.ok) {
        const error = new Error(response.status === 403 ? '认证失败：请使用管理凭据，而非节点凭据。' : '认证失败：管理凭据无效或已撤销。');
        error.status = response.status; throw error;
      }
      connected = true; epoch++; busy = false;
      if (!await refresh()) throw new Error('登录后无法读取集群，请检查管理凭据权限。');
    }).catch(error => {
      if (!connected) status(error.message || '连接失败，请重试。');
    }).finally(() => { busy = false; byId('connect').disabled = false; });
  });
  byId('disconnect').addEventListener('click', () => {
    if (busy) return; busy = true; byId('disconnect').disabled = true;
    void fetch('/v1/web/session', {
      method: 'DELETE', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000)
    }).then(response => {
      if (!response.ok) throw new Error('退出失败，请检查 Hub 连接后重试。');
      connected = false; epoch++; clearView(); status('');
    }).catch(error => status(error.message || '退出失败，请重试。'))
      .finally(() => { busy = false; byId('disconnect').disabled = false; });
  });
  byId('refresh').addEventListener('click', () => {void refresh();});
  byId('search').addEventListener('input', renderOverview);
  setInterval(() => { if (byId('auto-refresh').checked && !document.hidden) void refresh(); }, 10000);
  status('正在恢复管理会话……'); void refresh(true);
})();
