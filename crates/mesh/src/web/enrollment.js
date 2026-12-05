'use strict';
(() => {
  const byId = id => document.getElementById(id);
  const status = byId('status'), tokenInput = byId('token'), confirmation = byId('confirm-code');
  const requestId = location.pathname.split('/')[2] || '';
  const base = '/v1/enrollment/' + encodeURIComponent(requestId);
  const terminal = new Set(['approved', 'completed', 'denied', 'cancelled', 'expired']);
  const labels = {
    pending: '等待批准。请核对确认码后输入管理 Token。',
    approving: '正在登记节点凭据，请稍候。',
    approved: '已批准接入。请返回目标机器终端，setup 将自动继续。',
    completed: '目标机器已完成凭据配置。请返回终端继续检查 setup 结果。',
    denied: '已拒绝此申请。需要接入时，请在目标机器重新运行 setup。',
    cancelled: '此申请已取消。请在目标机器重新运行 setup。',
    expired: '此申请已过期。请在目标机器重新运行 setup 获取新链接。'
  };
  let metadata = null, busy = false, stopped = false, timer, loadGeneration = 0;
  function show(message, state = '') {
    status.textContent = message;
    status.dataset.state = state;
  }
  function controls() {
    const available = !stopped && !busy && metadata?.status === 'pending';
    tokenInput.disabled = !available;
    confirmation.disabled = !available;
    byId('approve').disabled = !available || !confirmation.checked;
    byId('deny').disabled = !available;
  }
  async function request(path, options = {}) {
    const response = await fetch(path, {
      credentials: 'omit', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000), ...options
    });
    if (response.status === 401) throw new Error('认证失败：请输入有效的管理 Token，不能使用节点 Token。');
    if (response.status === 403) throw new Error('此管理 Token 未获准授权节点接入。请由 Hub 管理员为现有管理凭据开启节点接入授权权限。');
    if (response.status === 404) throw new Error('找不到授权申请，请在目标机器重新运行 setup 获取链接。');
    if (response.status === 410) throw new Error('授权申请已过期，请在目标机器重新运行 setup。');
    if (response.status === 409) throw new Error('授权申请状态已变化，请刷新页面查看结果。');
    if (response.status === 429) throw new Error('请求过于频繁，请稍后重试。');
    if (!response.ok) throw new Error('Hub 请求失败（HTTP ' + response.status + '），请重试。');
    return response.json();
  }
  async function load() {
    const generation = ++loadGeneration;
    const data = await request(base);
    if (stopped || generation !== loadGeneration) return;
    if (typeof data.node_name !== 'string' || typeof data.hostname !== 'string' ||
        typeof data.user_code !== 'string' || !Number.isFinite(data.expires_at) || !Object.hasOwn(labels, data.status)) {
      throw new Error('Hub 返回了无效的授权申请。');
    }
    metadata = data;
    if (metadata.status === 'pending' && data.expires_at * 1000 <= Date.now()) metadata.status = 'expired';
    byId('node-name').textContent = data.node_name;
    byId('hostname').textContent = data.hostname;
    byId('user-code').textContent = data.user_code;
    byId('expires-at').textContent = new Date(data.expires_at * 1000).toLocaleString();
    byId('request-panel').hidden = false;
    byId('authorize-panel').hidden = metadata.status !== 'pending';
    show(labels[metadata.status], metadata.status);
    if (terminal.has(metadata.status)) {
      tokenInput.value = '';
      clearInterval(timer);
    }
    controls();
  }
  async function decide(decision) {
    if (busy || stopped || metadata?.status !== 'pending') return;
    if (decision === 'approve' && !confirmation.checked) return;
    if (!byId('authorize-form').reportValidity()) return;
    let token = tokenInput.value.trim();
    tokenInput.value = '';
    if (token.length < 32 || token.length > 256 || /[\r\n]/.test(token)) {
      token = ''; show('管理 Token 格式无效，请重新输入。'); return;
    }
    busy = true; ++loadGeneration; controls();
    try {
      const pending = request(base + '/decision', {
        method: 'POST',
        headers: {'Content-Type': 'application/json', Authorization: 'Bearer ' + token},
        body: JSON.stringify({decision, user_code: metadata.user_code})
      });
      token = '';
      await pending;
      await load();
    } catch (error) {
      if (!stopped) show(error instanceof Error ? error.message : '授权失败，请重试。');
    } finally {
      token = ''; busy = false; controls();
    }
  }
  byId('authorize-form').addEventListener('submit', event => {event.preventDefault(); void decide('approve');});
  byId('deny').addEventListener('click', () => {void decide('deny');});
  confirmation.addEventListener('change', controls);
  window.addEventListener('pagehide', () => {
    stopped = true; tokenInput.value = ''; confirmation.checked = false; clearInterval(timer);
  });
  if (!/^[A-Za-z0-9_-]{16,128}$/.test(requestId)) {
    show('授权链接格式无效，请从目标机器终端重新打开链接。'); return;
  }
  void load().then(() => {
    if (!terminal.has(metadata?.status) && !stopped) timer = setInterval(() => {
      if (!busy && !document.hidden) void load().catch(() => {});
    }, 3000);
  }).catch(error => show(error instanceof Error ? error.message : '无法读取授权申请。'));
})();
