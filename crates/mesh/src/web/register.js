'use strict';
(() => {
  const byId = id => document.getElementById(id);
  const form = byId('register-form');
  let busy = false;
  const status = text => { byId('status').textContent = text; };
  const next = () => {
    const target = new URLSearchParams(location.search).get('next') || '';
    return /^\/activate\/[0-9a-f-]{36}$/.test(target) ? '?next=' + encodeURIComponent(target) : '';
  };
  form.addEventListener('submit', event => {
    event.preventDefault();
    if (busy || !form.reportValidity()) return;
    const invitation_code = byId('invitation-code').value.trim(), username = byId('username').value.trim(), password = byId('password').value;
    byId('invitation-code').value = ''; byId('password').value = '';
    busy = true;
    for (const element of form.elements) element.disabled = true;
    status('正在注册……');
    void fetch('/v1/auth/register', {
      method: 'POST', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      signal: AbortSignal.timeout(15000), headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({invitation_code, username, password})
    }).then(async response => {
      if (!response.ok) {
        const error = new Error(response.status === 429 ? '尝试过于频繁，请稍后重试。' : '邀请码或用户名不可用，请核对后重试。');
        error.status = response.status; throw error;
      }
      await fetch('/v1/web/session', {method: 'DELETE', credentials: 'same-origin', redirect: 'error', cache: 'no-store', signal: AbortSignal.timeout(15000)}).catch(() => {});
      location.replace('/login' + next());
    }).catch(error => {
      if (error.status) status(error.message); else status('无法连接 Hub，请稍后重试。');
    }).finally(() => {
      busy = false;
      for (const element of form.elements) element.disabled = false;
    });
  });
  window.addEventListener('pagehide', () => {
    byId('invitation-code').value = ''; byId('password').value = '';
  });
})();
