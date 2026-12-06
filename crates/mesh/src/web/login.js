'use strict';
(() => {
  const byId = id => document.getElementById(id);
  const forms = [byId('login-form'), byId('token-form')];
  let busy = false;
  const status = text => { byId('status').textContent = text; };
  const next = () => {
    const target = new URLSearchParams(location.search).get('next') || '/';
    return /^\/activate\/[0-9a-f-]{36}$/.test(target) ? target : '/';
  };
  function controls() {
    for (const form of forms) {
      for (const element of form.elements) element.disabled = busy;
    }
  }
  async function request(path, body, token) {
    const response = await fetch(path, {
      method: 'POST', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000),
      headers: {...(body ? {'Content-Type': 'application/json'} : {}), ...(token ? {Authorization: 'Bearer ' + token} : {})},
      ...(body ? {body: JSON.stringify(body)} : {})
    });
    if (response.status === 401) throw new Error('用户名、密码或凭据无效，或账户已禁用。');
    if (response.status === 429) throw new Error('尝试过于频繁，请稍后重试。');
    if (!response.ok) throw new Error('登录失败（HTTP ' + response.status + '），请重试。');
    return response.json();
  }
  byId('login-form').addEventListener('submit', event => {
    event.preventDefault();
    if (busy || !event.currentTarget.reportValidity()) return;
    const username = byId('username').value.trim(), password = byId('password').value;
    byId('password').value = ''; byId('token').value = '';
    busy = true; controls(); status('正在登录……');
    void request('/v1/auth/login', {username, password}).then(() => {
      location.assign(next());
    }).catch(error => status(error.message || '登录失败，请重试。')).finally(() => {
      busy = false; controls();
    });
  });
  byId('token-form').addEventListener('submit', event => {
    event.preventDefault();
    if (busy || !event.currentTarget.reportValidity()) return;
    const token = byId('token').value.trim();
    byId('token').value = ''; byId('password').value = '';
    busy = true; controls(); status('正在验证管理 Token……');
    void request('/v1/web/session', null, token).then(() => {
      location.assign(next());
    }).catch(error => status(error.message || '登录失败，请重试。')).finally(() => {
      busy = false; controls();
    });
  });
  window.addEventListener('pagehide', () => {
    byId('password').value = ''; byId('token').value = '';
  });
  void fetch('/v1/web/session', {credentials: 'same-origin', redirect: 'error', cache: 'no-store', signal: AbortSignal.timeout(15000)})
    .then(response => { if (response.ok) location.replace(next()); })
    .catch(() => status('暂时无法连接 Hub，请稍后重试。'));
})();
