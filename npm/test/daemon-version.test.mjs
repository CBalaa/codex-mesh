import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import net from 'node:net';
import {daemon, daemonVersionPolicy} from '../lib/onboarding.mjs';

async function fixture(run) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'mesh-daemon-version-'));
  fs.chmodSync(root, 0o700);
  const socket = path.join(root, 'daemon.sock');
  const server = net.createServer(connection => connection.end());
  await new Promise((resolve, reject) => {server.once('error', reject); server.listen(socket, resolve);});
  fs.chmodSync(socket, 0o600);
  const codex = path.join(root, 'codex');
  const writeVersion = (version, extra = {}) => {
    const report = {status: 'running', socketPath: socket, appServerVersion: version, ...extra};
    fs.writeFileSync(codex, '#!/usr/bin/env node\n' +
      'if(process.argv[2]==="--version") console.log("codex-cli '+version+'");\n' +
      'else console.log('+JSON.stringify(JSON.stringify(report))+');\n', {mode: 0o700});
  };
  try {await run({root, socket, codex, writeVersion});}
  finally {await new Promise(resolve => server.close(resolve)); fs.rmSync(root, {recursive: true, force: true});}
}

test('unverified daemon requires explicit opt-out and preserves actual version', async () => {
  await fixture(({codex, socket, writeVersion}) => {
    writeVersion('0.172.0');
    assert.throws(() => daemon(codex), /Unverified Codex daemon 0\.172\.0/);
    const result = daemon(codex, undefined, true);
    assert.equal(result.version, '0.172.0');
    assert.equal(result.socket, socket);
    writeVersion('0.174.0');
    assert.equal(daemon(codex).version, '0.174.0');
  });
});

test('skipping version check still requires running daemon and protected socket', async () => {
  await fixture(({root, codex, socket, writeVersion}) => {
    writeVersion('0.172.0', {status: 'stopped'});
    assert.throws(() => daemon(codex, undefined, true), /not running/);
    writeVersion('0.172.0');
    fs.chmodSync(socket, 0o666);
    assert.throws(() => daemon(codex, undefined, true), /must be private/);
    fs.chmodSync(socket, 0o600);
    fs.chmodSync(root, 0o755);
    assert.throws(() => daemon(codex, undefined, true), /must be private/);
    fs.chmodSync(root, 0o700);
    assert.equal(daemon(codex, undefined, true).version, '0.172.0');
  });
});

test('daemon version policy defaults strict, persists opt-out and allows reenabling', () => {
  assert.equal(daemonVersionPolicy({}), false);
  assert.equal(daemonVersionPolicy({skipDaemonVersionCheck: true}), true);
  assert.equal(daemonVersionPolicy({}, {skipDaemonVersionCheck: true}), true);
  assert.equal(daemonVersionPolicy({skipDaemonVersionCheck: false}, {skipDaemonVersionCheck: true}), false);
  assert.equal(daemonVersionPolicy({skipDaemonVersionCheck: true}, {skipDaemonVersionCheck: false}), true);
});
