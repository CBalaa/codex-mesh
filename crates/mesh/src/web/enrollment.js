'use strict';
(() => {
  const byId = id => document.getElementById(id);
  const status = byId('status'), confirmation = byId('confirm-code');
  const requestId = location.pathname.split('/')[2] || '';
  const base = '/v1/enrollment/' + encodeURIComponent(requestId);
  const terminal = new Set(['approved', 'completed', 'denied', 'cancelled', 'expired']);
  const labels = {
    pending: '等待批准。请核对确认码。',
    approving: '正在登记节点凭据，请稍候。',
    approved: '已批准接入。请返回目标机器终端，setup 将自动继续。',
    completed: '目标机器已完成凭据配置。请返回终端继续检查 setup 结果。',
    denied: '已拒绝此申请。需要接入时，请在目标机器重新运行 setup。',
    cancelled: '此申请已取消。请在目标机器重新运行 setup。',
    expired: '此申请已过期。请在目标机器重新运行 setup 获取新链接。'
  };
  let metadata = null, busy = false, stopped = false, timer, loadGeneration = 0;
  function show(message, state = '') {
    status.textContent = message; status.dataset.state = state;
  }
  function controls() {
    const available = !stopped && !busy && metadata?.status === 'pending';
    confirmation.disabled = !available;
    byId('approve').disabled = !available || !confirmation.checked;
    byId('deny').disabled = !available;
  }
  function login() {
    stopped = true;
    location.replace('/login?next=' + encodeURIComponent(location.pathname));
  }
  async function request(path, options = {}) {
    const response = await fetch(path, {
      credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000), ...options
    });
    if (response.status === 401) login();
    const message = response.status === 401 ? '登录会话已失效。' :
      response.status === 403 ? '当前凭据未获准授权节点接入。' :
      response.status === 404 ? '找不到授权申请，请在目标机器重新运行 setup 获取链接。' :
      response.status === 410 ? '授权申请已过期，请在目标机器重新运行 setup。' :
      response.status === 409 ? '授权申请状态已变化，请刷新页面查看结果。' :
      response.status === 429 ? '请求过于频繁，请稍后重试。' :
      !response.ok ? 'Hub 请求失败（HTTP ' + response.status + '），请重试。' : '';
    if (message) { const error = new Error(message); error.status = response.status; throw error; }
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
    byId('node-name').textContent = data.node_name; byId('hostname').textContent = data.hostname;
    byId('user-code').textContent = data.user_code;
    byId('expires-at').textContent = new Date(data.expires_at * 1000).toLocaleString();
    byId('request-panel').hidden = false; byId('authorize-panel').hidden = metadata.status !== 'pending';
    show(labels[metadata.status], metadata.status);
    if (terminal.has(metadata.status)) clearInterval(timer);
    controls();
  }
  async function decide(decision) {
    if (busy || stopped || metadata?.status !== 'pending') return;
    if (decision === 'approve' && !confirmation.checked) return;
    busy = true; ++loadGeneration; controls();
    try {
      await request(base + '/decision', {
        method: 'POST', headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({decision, user_code: metadata.user_code})
      });
      await load();
    } catch (error) {
      if (!stopped) show(error instanceof Error ? error.message : '授权失败，请重试。');
    } finally {
      busy = false; controls();
    }
  }
  byId('authorize-form').addEventListener('submit', event => {event.preventDefault(); void decide('approve');});
  byId('deny').addEventListener('click', () => {void decide('deny');});
  confirmation.addEventListener('change', controls);
  window.addEventListener('pagehide', () => {
    stopped = true; confirmation.checked = false; clearInterval(timer);
  });
  if (!/^[A-Za-z0-9_-]{16,128}$/.test(requestId)) {
    show('授权链接格式无效，请从目标机器终端重新打开链接。'); return;
  }
  void load().then(() => {
    if (!terminal.has(metadata?.status) && !stopped) timer = setInterval(() => {
      if (!busy && !document.hidden) void load().catch(() => {});
    }, 3000);
  }).catch(error => { if (!stopped) show(error instanceof Error ? error.message : '无法读取授权申请。'); });
})();
