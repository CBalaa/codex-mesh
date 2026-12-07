import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import crypto from 'node:crypto';

export const stockServiceMarker = '# Managed by Codex Mesh stock host setup.';
const skillMarker = 'Managed by scripts/install-stock-skill.py';

function owned(location, type, privateMode = false) {
  if (!path.isAbsolute(location)) throw new Error('Legacy installation paths must be absolute');
  const metadata = fs.lstatSync(location);
  if (metadata.isSymbolicLink() || metadata.uid !== process.getuid() ||
      (type === 'directory' ? !metadata.isDirectory() : !metadata.isFile()) ||
      (privateMode && (metadata.mode & 0o077))) {
    throw new Error(`Unsafe legacy installation path: ${location}`);
  }
}

export function verifyStockUnit(migration) {
  owned(migration.unitPath, 'file');
  const contents = fs.readFileSync(migration.unitPath, 'utf8');
  if (contents !== migration.unitContents || !contents.startsWith(stockServiceMarker + '\n')) {
    throw new Error('Legacy Node service changed; refusing to control it');
  }
}

export function isStockSkill(target) {
  try {
    owned(target, 'directory');
    for (const entry of fs.readdirSync(target, {withFileTypes: true, recursive: true})) {
      owned(path.join(entry.parentPath, entry.name), entry.isDirectory() ? 'directory' : 'file');
    }
    const marker = path.join(target, '.codex-mesh-installed');
    owned(marker, 'file');
    return fs.readFileSync(marker, 'utf8').trim() === skillMarker;
  } catch { return false; }
}

export function readStockInstall(registration, {skillsDir, unitDir = path.join(os.homedir(), '.config/systemd/user')} = {}) {
  const transport = registration?.transport;
  if (registration?.enabled === false || transport?.type !== 'stdio' ||
      transport.args?.length !== 3 || transport.args[0] !== 'mcp' || transport.args[1] !== '--socket') {
    throw new Error('No recognized stock Mesh MCP registration; no existing service was changed');
  }
  const socket = transport.args[2], root = path.dirname(socket);
  owned(root, 'directory', true);
  const manifest = path.join(root, 'installation.json'), nodeConfig = path.join(root, 'config.json');
  owned(manifest, 'file', true); owned(nodeConfig, 'file', true);
  const saved = JSON.parse(fs.readFileSync(manifest, 'utf8'));
  const node = JSON.parse(fs.readFileSync(nodeConfig, 'utf8'));
  owned(saved.binary, 'file');
  const digest = crypto.createHash('sha256').update(fs.readFileSync(saved.binary)).digest('hex');
  if (transport.command !== saved.binary || digest !== saved.binary_sha256 ||
      saved.socket !== socket || node.local_mcp_socket !== socket || saved.node_id !== node.node_id ||
      !node.app_server_endpoint?.startsWith('unix://')) {
    throw new Error('Legacy MCP, binary, credential identity or daemon attachment does not match its installation');
  }
  owned(node.state_dir, 'directory', true); owned(node.token_file, 'file', true);
  const unit = saved.unit || 'codex-mesh-stock-node.service';
  if (!/^codex-mesh-stock-[a-z0-9-]+\.service$/.test(unit)) throw new Error('Unrecognized legacy Node service name');
  const unitPath = path.join(unitDir, unit);
  owned(unitPath, 'file');
  const unitContents = fs.readFileSync(unitPath, 'utf8');
  if (!unitContents.startsWith(stockServiceMarker + '\n') ||
      !unitContents.split('\n').includes(`ExecStart=${saved.binary} node --config ${nodeConfig}`)) {
    throw new Error('Legacy Node service is unmanaged or does not match its verified binary/configuration');
  }
  const installedSkills = skillsDir || path.join(os.homedir(), '.agents/skills');
  const target = path.join(installedSkills, 'codex-mesh');
  if (fs.existsSync(target) && !isStockSkill(target)) throw new Error('Legacy Skill is unmanaged; preserve it explicitly before migrating');
  return {
    root, binary: saved.binary, nodeConfig, socket, nodeId: node.node_id,
    nodeName: node.node_name, hub: node.hub_url, codex: node.codex,
    stateDir: node.state_dir, skillsDir: installedSkills, service: 'systemd', unit,
    stockSource: true, stockTokenFile: node.token_file,
    stockMigration: {unit, unitPath, unitContents, sourceRoot: root, skill: target}
  };
}

export function backupStockInstall(installation, root) {
  verifyStockUnit(installation.stockMigration);
  const backup = path.join(root, 'stock-backup-' + crypto.randomUUID());
  fs.mkdirSync(backup, {mode: 0o700});
  for (const [source, name] of [
    [path.join(installation.root, 'installation.json'), 'installation.json'],
    [installation.nodeConfig, 'config.json'],
    [installation.stockMigration.unitPath, 'node.service']
  ]) {
    fs.copyFileSync(source, path.join(backup, name), fs.constants.COPYFILE_EXCL);
    fs.chmodSync(path.join(backup, name), 0o600);
  }
  const target = installation.stockMigration.skill;
  if (fs.existsSync(target)) {
    if (!isStockSkill(target)) throw new Error('Legacy Skill changed; refusing to replace it');
    fs.cpSync(target, path.join(backup, 'skill'), {recursive: true, dereference: false});
  }
  return {...installation.stockMigration, backup};
}

export function matchesStockMcp(registration, migration) {
  if (!migration?.backup) return false;
  try {
    verifyStockUnit(migration);
    owned(migration.backup, 'directory', true);
    const manifest = path.join(migration.backup, 'installation.json');
    owned(manifest, 'file', true);
    const saved = JSON.parse(fs.readFileSync(manifest, 'utf8'));
    owned(saved.binary, 'file');
    const transport = registration?.transport;
    return registration?.enabled !== false && transport?.type === 'stdio' &&
      transport.command === saved.binary &&
      JSON.stringify(transport.args) === JSON.stringify(['mcp', '--socket', saved.socket]) &&
      crypto.createHash('sha256').update(fs.readFileSync(saved.binary)).digest('hex') === saved.binary_sha256;
  } catch { return false; }
}
