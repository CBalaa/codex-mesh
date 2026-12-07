import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import net from 'node:net';
import {localHealth} from '../lib/onboarding.mjs';
import {readStockInstall, backupStockInstall, verifyStockUnit, isStockSkill, stockServiceMarker, matchesStockMcp} from '../lib/stock-install.mjs';

function fixture() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'mesh-stock-migrate-'));
  const binary = path.join(root, 'codex-mesh'), socket = path.join(root, 'mcp.sock');
  const state = path.join(root, 'state'), skillsDir = path.join(root, 'skills'), target = path.join(skillsDir, 'codex-mesh');
  const unitDir = path.join(root, 'units'), unit = path.join(unitDir, 'codex-mesh-stock-node.service');
  for (const directory of [state, target, unitDir]) fs.mkdirSync(directory, {recursive: true, mode: 0o700});
  const write = (file, value) => fs.writeFileSync(file, typeof value === 'string' ? value : JSON.stringify(value), {mode: 0o600});
  write(binary, 'old-binary'); write(path.join(root, 'node.token'), 't'.repeat(48));
  write(path.join(target, '.codex-mesh-installed'), 'Managed by scripts/install-stock-skill.py\n');
  write(path.join(target, 'SKILL.md'), 'old instructions');
  const saved = {binary, binary_sha256: crypto.createHash('sha256').update('old-binary').digest('hex'), socket, node_id: crypto.randomUUID()};
  const config = {node_id: saved.node_id, node_name: 'old-host', hub_url: 'ws://127.0.0.1:19010', local_mcp_socket: socket, state_dir: state, token_file: path.join(root, 'node.token'), app_server_endpoint: 'unix:///private/native.sock', codex: '/ordinary/codex', allowed_directories: ['/absent/old-project']};
  write(path.join(root, 'installation.json'), saved); write(path.join(root, 'config.json'), config);
  write(unit, `${stockServiceMarker}\n[Service]\nExecStart=${binary} node --config ${path.join(root, 'config.json')}\n`);
  return {root, binary, socket, target, saved, config, unit, write, registration: {enabled: true, transport: {type: 'stdio', command: binary, args: ['mcp', '--socket', socket]}}, options: {skillsDir, unitDir}};
}

test('verified stock migration preserves identity, credential and session-derived scope without checking old directories', () => {
  const setup = fixture();
  try {
    const old = readStockInstall(setup.registration, setup.options);
    assert.equal(old.nodeId, setup.saved.node_id);
    assert.equal(old.stockTokenFile, setup.config.token_file);
    assert.equal(old.stateDir, setup.config.state_dir);
    assert.equal(old.stockSource, true);
    assert.equal(old.allowed_directories, undefined);
    assert.equal(fs.existsSync('/absent/old-project'), false);
    assert.doesNotThrow(() => verifyStockUnit(old.stockMigration));
  } finally { fs.rmSync(setup.root, {recursive: true, force: true}); }
});

test('stock migration backups are private and leave the original Node, credential and Skill untouched', () => {
  const setup = fixture();
  try {
    const old = readStockInstall(setup.registration, setup.options);
    const migration = backupStockInstall(old, setup.root);
    assert.equal(matchesStockMcp(setup.registration, migration), true);
    assert.equal(matchesStockMcp({...setup.registration, enabled: false}, migration), false);
    assert.equal(matchesStockMcp({...setup.registration, transport: {...setup.registration.transport, command: '/other/program'}}, migration), false);
    assert.equal(fs.statSync(migration.backup).mode & 0o077, 0);
    for (const name of ['installation.json', 'config.json', 'node.service']) assert.equal(fs.statSync(path.join(migration.backup, name)).mode & 0o077, 0);
    assert.equal(fs.readFileSync(path.join(migration.backup, 'skill/SKILL.md'), 'utf8'), 'old instructions');
    assert.equal(fs.readFileSync(setup.config.token_file, 'utf8'), 't'.repeat(48));
    assert.equal(fs.readFileSync(path.join(setup.target, 'SKILL.md'), 'utf8'), 'old instructions');
    assert.equal(fs.existsSync(path.join(setup.target, '.codex-mesh-npm')), false);
    fs.chmodSync(migration.backup, 0o755);
    assert.equal(matchesStockMcp(setup.registration, migration), false);
  } finally { fs.rmSync(setup.root, {recursive: true, force: true}); }
});

test('unmanaged registrations and mismatched binary, identity, socket or unit are never adopted', () => {
  for (const change of [
    setup => { setup.registration.transport.command += '-other'; },
    setup => { setup.registration.enabled = false; },
    setup => { setup.write(setup.binary, 'different binary'); },
    setup => { setup.config.node_id = crypto.randomUUID(); setup.write(path.join(setup.root, 'config.json'), setup.config); },
    setup => { setup.config.local_mcp_socket += '-other'; setup.write(path.join(setup.root, 'config.json'), setup.config); },
    setup => { setup.write(setup.unit, '[Service]\nExecStart=/unrelated/service\n'); },
    setup => { fs.chmodSync(setup.config.token_file, 0o644); },
    setup => { fs.rmSync(path.join(setup.target, '.codex-mesh-installed')); }
  ]) {
    const setup = fixture();
    try { change(setup); assert.throws(() => readStockInstall(setup.registration, setup.options)); }
    finally { fs.rmSync(setup.root, {recursive: true, force: true}); }
  }
});

test('symlinks and ownership-marker changes cannot grant migration ownership', () => {
  const setup = fixture();
  try {
    const old = readStockInstall(setup.registration, setup.options);
    setup.write(setup.unit, `${stockServiceMarker}\n[Service]\nExecStart=/other\n`);
    assert.throws(() => verifyStockUnit(old.stockMigration), /changed/);
    fs.symlinkSync(setup.config.token_file, path.join(setup.target, 'unsafe-link'));
    assert.equal(isStockSkill(setup.target), false);
    fs.unlinkSync(path.join(setup.target, 'unsafe-link'));
    const actual = setup.target + '-actual'; fs.renameSync(setup.target, actual); fs.symlinkSync(actual, setup.target);
    assert.equal(isStockSkill(setup.target), false);
    assert.throws(() => readStockInstall(setup.registration, setup.options));
  } finally { fs.rmSync(setup.root, {recursive: true, force: true}); }
});

test('legacy health fallback recognizes the missing interface, not arbitrary health failures', async () => {
  const setup = fixture(); let reply = {error: 'native thread ID required'};
  const server = net.createServer(connection => connection.once('data', () => connection.end(JSON.stringify(reply) + '\n')));
  await new Promise(resolve => server.listen(setup.socket, resolve));
  try {
    await assert.rejects(localHealth(setup.socket), error => error.code === 'MESH_HEALTH_UNSUPPORTED');
    reply = {error: 'authentication failed'};
    await assert.rejects(localHealth(setup.socket), error => error.code !== 'MESH_HEALTH_UNSUPPORTED');
    reply = {result: {node_id: setup.saved.node_id, active_count: 0}};
    assert.deepEqual(await localHealth(setup.socket), reply.result);
  } finally { await new Promise(resolve => server.close(resolve)); fs.rmSync(setup.root, {recursive: true, force: true}); }
});
