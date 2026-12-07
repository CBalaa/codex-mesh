'use strict';
(() => {
  const byId = id => document.getElementById(id);
  const methods = ['mesh.list_agents', 'mesh.list_nodes', 'mesh.delete_agent', 'mesh.delete_node'];
  let agents = [], nodes = [], busy = false, connected = false, epoch = 0, account = null, accountBusy = false, inviteBusy = false;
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
    for (const label of ['Agent / 原生 Thread ID', '任务状态', '连接', '原生工作目录', '操作']) header.append(element('th', '', label));
    thead.append(header); table.append(thead);
    const body = document.createElement('tbody');
    for (const agent of rows) {
      const tr = document.createElement('tr');
      labelCell(tr, agent.name, agent.session_id); stateCell(tr, agent.task_status);
      stateCell(tr, agent.connection_status); cell(tr, agent.cwd, 'path');
      actionCell(tr, '删除', () => {
        const name = agent.name || agent.session_id;
        if (window.confirm(`确认从 Mesh 移除 Agent“${name}”？\n原生 Codex 会话和历史不会删除。`)) void mutate('mesh.delete_agent', {session_id: agent.session_id}, 'Agent 已从 Mesh 移除。');
      });
      body.append(tr);
    }
    table.append(body); return table;
  }
  function renderOverview() {
    const query = byId('search').value.trim().toLowerCase(), list = byId('node-list');
    list.replaceChildren(); let visible = 0;
    for (const node of nodes) {
      const owned = agents.filter(agent => agent.node_id === node.node_id);
      const nodeMatch = matchesNode(node, query);
      if (query && !nodeMatch && !owned.some(agent => matchesAgent(agent, query))) continue;
      const rows = !query || nodeMatch ? owned : owned.filter(agent => matchesAgent(agent, query));
      const group = element('section', 'node-group'), head = element('div', 'node-head'), identity = element('div', 'node-identity');
      identity.append(element('strong', '', text(node.node_name)), element('span', 'sub', text(node.node_id)));
      head.append(identity);
      const metadata = element('div', 'node-meta');
      metadata.append(element('span', '', '主机：' + text(node.hostname)));
      metadata.append(element('span', node.connection_status === 'online' ? 'state online' : 'state', text(node.connection_status)));
      metadata.append(element('span', '', `${owned.length} 个 Agent`));
      const activity = new Date(node.last_seen_at * 1000);
      metadata.append(element('span', '', '最近活动：' + (Number.isFinite(node.last_seen_at) && node.last_seen_at > 0 && Number.isFinite(activity.getTime()) ? activity.toLocaleString() : '—')));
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
        if (window.confirm(`确认删除节点“${text(node.node_name)}”？\n将撤销该节点的服务端凭据，并移除其 Hub 节点及 ${owned.length} 个 Agent 记录。\n不会删除机器上的原生 Codex 历史。`)) void mutate('mesh.delete_node', {node_id: node.node_id}, '节点凭据及 Hub 记录已删除。');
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
  function toLogin() {
    connected = false; epoch++; clearView();
    const target = /^\/activate\/[0-9a-f-]{36}$/.test(location.pathname) ? '?next=' + encodeURIComponent(location.pathname) : '';
    location.replace('/login' + target);
  }
  async function rpc(method, params) {
    if (!methods.includes(method)) throw new Error('不支持的管理操作');
    const response = await fetch('/v1/rpc', {
      method: 'POST', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000), headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({id: 'web-management', method, params})
    });
    if (response.status === 401 || response.status === 403) {
      const error = new Error('登录会话已失效。'); error.auth = true; throw error;
    }
    if (!response.ok) throw new Error('Hub 请求失败（HTTP ' + response.status + '）');
    const data = await response.json();
    if (data.error) throw new Error(data.error.message || 'Hub 拒绝了此操作。');
    return data.result;
  }
  async function accountRequest(path, method = 'GET', body) {
    const response = await fetch(path, {
      method, credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000),
      ...(body ? {headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body)} : {})
    });
    if ([401, 403].includes(response.status)) {
      const error = new Error('登录会话失效或没有账户管理权限。'); error.auth = true; throw error;
    }
    if (!response.ok) throw new Error('账户操作失败（HTTP ' + response.status + '）。');
    return response.json();
  }
  function accountError(error) {
    if (error.auth) toLogin(); else status(error.message || '账户操作失败，请重试。');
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
    agents = []; nodes = []; byId('search').value = ''; byId('new-password').value = ''; byId('current-password').value = '';
    byId('node-list').replaceChildren(); byId('account-list').replaceChildren(); byId('invitation-list').replaceChildren();
    byId('new-invite-code').textContent = ''; byId('invite-result').hidden = true;
    byId('agent-count').textContent = '0'; byId('node-count').textContent = '0'; byId('online-count').textContent = '0';
    byId('dashboard').hidden = true; byId('admin-panel').hidden = true;
    byId('account-name').textContent = ''; byId('current-account').textContent = ''; byId('connection').textContent = '未连接';
  }
  async function refresh(initial = false) {
    if (busy || (!connected && !initial)) return false;
    busy = true; const currentEpoch = epoch; byId('refresh').disabled = true;
    try {
      const [nextAgents, nextNodes] = await Promise.all([listAgents(), rpc('mesh.list_nodes', {})]);
      if (currentEpoch !== epoch) return false;
      if (!Array.isArray(nextNodes)) throw new Error('Hub 返回了无效的节点列表');
      agents = nextAgents; nodes = nextNodes; connected = true; renderOverview();
      byId('agent-count').textContent = String(agents.length); byId('node-count').textContent = String(nodes.length);
      byId('online-count').textContent = String(nodes.filter(node => node.connection_status === 'online').length);
      byId('updated').textContent = '更新于 ' + new Date().toLocaleTimeString(); byId('dashboard').hidden = false;
      byId('connection').textContent = '已连接 · ' + location.host; status('');
      return true;
    } catch (error) {
      if (currentEpoch === epoch) {
        if (error.auth) toLogin();
        else status(error.name === 'TimeoutError' ? 'Hub 响应超时，请检查连接后重试。' : error.message || '连接失败，请重试。');
      }
      return false;
    } finally {
      busy = false; byId('refresh').disabled = false;
    }
  }
  async function mutate(method, params, success) {
    if (busy || !connected) return;
    busy = true; byId('refresh').disabled = true;
    try {
      await rpc(method, params); busy = false;
      if (await refresh()) status(success);
    } catch (error) {
      if (error.auth) toLogin(); else status(error.message || '删除失败，请重试。');
    } finally {
      busy = false; byId('refresh').disabled = false;
    }
  }
  function renderAccounts(rows) {
    const list = byId('account-list'); list.replaceChildren();
    for (const item of rows) {
      const tr = document.createElement('tr');
      cell(tr, item.username + (item.is_admin ? '（管理员）' : ''));
      cell(tr, item.disabled ? '已禁用' : '正常');
      const passwordCell = document.createElement('td'), password = document.createElement('input');
      password.type = 'password'; password.autocomplete = 'new-password'; password.maxLength = 256;
      password.setAttribute('aria-label', '重置 ' + item.username + ' 的密码'); passwordCell.append(password); tr.append(passwordCell);
      const actions = document.createElement('td'), row = element('div', 'row');
      const reset = element('button', 'secondary', '重置密码'); reset.type = 'button';
      reset.addEventListener('click', () => {
        if (accountBusy || password.value.length < 12 || password.value.length > 256) { status('新密码需为 12–256 字节。'); return; }
        const value = password.value; password.value = ''; accountBusy = true;
        void accountRequest('/v1/admin/accounts/' + encodeURIComponent(item.account_id) + '/password', 'POST', {password: value})
          .then(async () => { status('已重置 ' + item.username + ' 的密码。'); accountBusy = false; await loadAccounts(); }).catch(accountError)
          .finally(() => { accountBusy = false; });
      });
      const toggle = element('button', item.disabled ? 'secondary' : 'danger', item.disabled ? '启用' : '禁用'); toggle.type = 'button';
      toggle.addEventListener('click', () => {
        if (accountBusy || !window.confirm(`确认${item.disabled ? '启用' : '禁用'}用户“${item.username}”？`)) return;
        accountBusy = true;
        void accountRequest('/v1/admin/accounts/' + encodeURIComponent(item.account_id) + '/disabled', 'POST', {disabled: !item.disabled})
          .then(async () => { accountBusy = false; await loadAccounts(); }).catch(accountError)
          .finally(() => { accountBusy = false; });
      });
      row.append(reset, toggle); actions.append(row); tr.append(actions); list.append(tr);
    }
  }
  async function loadAccounts() {
    if (!account?.is_admin || accountBusy) return;
    accountBusy = true;
    try {
      const data = await accountRequest('/v1/admin/accounts');
      if (!Array.isArray(data.accounts)) throw new Error('Hub 返回了无效的用户列表。');
      renderAccounts(data.accounts);
    } catch (error) { accountError(error); }
    finally { accountBusy = false; }
  }
  byId('create-account').addEventListener('submit', event => {
    event.preventDefault();
    if (accountBusy || !event.currentTarget.reportValidity()) return;
    const username = byId('new-username').value.trim(), password = byId('create-password').value, is_admin = byId('new-is-admin').checked;
    byId('create-password').value = ''; accountBusy = true;
    void accountRequest('/v1/admin/accounts', 'POST', {username, password, is_admin})
      .then(async () => { byId('new-username').value = ''; byId('new-is-admin').checked = false; status('用户已创建。'); accountBusy = false; await loadAccounts(); })
      .catch(accountError).finally(() => { accountBusy = false; });
  });
  byId('password-form').addEventListener('submit', event => {
    event.preventDefault();
    if (busy || !event.currentTarget.reportValidity()) return;
    const current_password = byId('current-password').value || null, new_password = byId('new-password').value;
    byId('current-password').value = ''; byId('new-password').value = ''; busy = true;
    void accountRequest('/v1/account/password', 'POST', {current_password, new_password})
      .then(() => { connected = false; clearView(); location.replace('/login'); })
      .catch(accountError).finally(() => { busy = false; });
  });
  byId('disconnect').addEventListener('click', () => {
    if (busy) return; busy = true; byId('disconnect').disabled = true;
    void fetch('/v1/web/session', {method: 'DELETE', credentials: 'same-origin', redirect: 'error', cache: 'no-store', signal: AbortSignal.timeout(15000)})
      .then(response => {
        if (!response.ok) throw new Error('退出失败，请检查 Hub 连接后重试。');
        connected = false; epoch++; clearView(); location.replace('/login');
      }).catch(error => status(error.message || '退出失败，请重试。'))
      .finally(() => { busy = false; byId('disconnect').disabled = false; });
  });
  byId('refresh').addEventListener('click', () => {void refresh();});
  byId('search').addEventListener('input', renderOverview);
  setInterval(() => { if (byId('auto-refresh').checked && !document.hidden) void refresh(); }, 10000);
  window.addEventListener('pagehide', () => {
    byId('new-password').value = ''; byId('current-password').value = ''; byId('create-password').value = '';
    byId('new-invite-code').textContent = '';
  });
  function renderInvitations(rows) {
    const list = byId('invitation-list'); list.replaceChildren();
    if (!rows.length) {
      const row = document.createElement('tr'), empty = cell(row, '暂无邀请码');
      empty.colSpan = 4; list.append(row); return;
    }
    const labels = {active: '有效', used: '已使用', revoked: '已撤销', expired: '已过期'};
    for (const item of rows) {
      const tr = document.createElement('tr');
      cell(tr, labels[item.status] || item.status);
      cell(tr, Number.isFinite(item.expires_at) ? new Date(item.expires_at * 1000).toLocaleString() : '—');
      cell(tr, item.used_by || '—');
      const actions = document.createElement('td');
      if (item.status === 'active') {
        const revoke = element('button', 'danger', '撤销'); revoke.type = 'button';
        revoke.addEventListener('click', () => {
          if (inviteBusy || !window.confirm('确认撤销这个邀请码？')) return;
          inviteBusy = true;
          void accountRequest('/v1/invitations/' + encodeURIComponent(item.invite_id) + '/revoke', 'POST', {})
            .then(async () => { inviteBusy = false; await loadInvitations(); })
            .catch(accountError).finally(() => { inviteBusy = false; });
        });
        actions.append(revoke);
      }
      tr.append(actions); list.append(tr);
    }
  }
  async function loadInvitations() {
    if (inviteBusy) return;
    inviteBusy = true;
    try {
      const data = await accountRequest('/v1/invitations');
      if (!Array.isArray(data.invitations)) throw new Error('Hub 返回了无效的邀请列表。');
      renderInvitations(data.invitations);
    } catch (error) { accountError(error); }
    finally { inviteBusy = false; }
  }
  byId('generate-invite').addEventListener('click', () => {
    if (inviteBusy) return;
    inviteBusy = true;
    void accountRequest('/v1/invitations', 'POST', {})
      .then(async data => {
        byId('new-invite-code').textContent = data.code || ''; byId('invite-result').hidden = false;
        status('邀请码已生成，仅显示一次，有效期 24 小时。');
        inviteBusy = false; await loadInvitations();
      }).catch(accountError).finally(() => { inviteBusy = false; });
  });
  byId('copy-invite').addEventListener('click', () => {
    const code = byId('new-invite-code').textContent;
    if (!code) return;
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(code).then(() => status('邀请码已复制。')).catch(() => status('复制失败，请手动选择邀请码。'));
    } else {
      const range = document.createRange(); range.selectNodeContents(byId('new-invite-code'));
      const selection = window.getSelection(); selection.removeAllRanges(); selection.addRange(range);
      status('邀请码已选中，请手动复制。');
    }
  });
  async function initialize() {
    status('正在恢复登录会话……');
    try {
      const response = await fetch('/v1/web/session', {credentials: 'same-origin', redirect: 'error', cache: 'no-store', signal: AbortSignal.timeout(15000)});
      if (!response.ok) { toLogin(); return; }
      const data = await response.json();
      if (!data.account || typeof data.account.username !== 'string') throw new Error('Hub 返回了无效的账户信息。');
      account = data.account; epoch++; connected = true;
      byId('account-name').textContent = account.username; byId('current-account').textContent = '当前用户：' + account.username;
      byId('admin-panel').hidden = !account.is_admin;
      if (await refresh(true)) {
        if (account.is_admin) await loadAccounts();
        await loadInvitations();
      }
    } catch (error) {
      if (!connected) status(error.message || '无法连接 Hub，请重试。');
    }
  }
  void initialize();
})();
