import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import {spawnSync} from 'node:child_process';
export function choosePlatform(platform = process.platform, arch = process.arch, glibc = process.report.getReport().header.glibcVersionRuntime) {
  if (platform !== 'linux' || arch !== 'x64' || !glibc || Number(glibc.split('.')[0]) < 2 || (Number(glibc.split('.')[0]) === 2 && Number(glibc.split('.')[1]) < 35)) {
    throw new Error(`Unsupported platform ${platform}/${arch}, glibc=${glibc ?? 'absent'}. This release supports Linux x64 glibc >=2.35 only; macOS, Windows, arm64 and musl are not released.`);
  }
  return 'linux-x64-gnu';
}
export function loadBinary(packageRoot) {
  const [major,minor]=process.versions.node.split('.').map(Number);
  if (major < 24 || (major === 24 && minor < 19)) throw new Error('codex-mesh requires Node.js >=24.19.0');
  const pkg = JSON.parse(fs.readFileSync(path.join(packageRoot, 'package.json')));
  const manifest = JSON.parse(fs.readFileSync(path.join(packageRoot, 'release.json')));
  if (manifest.version !== pkg.version) throw new Error('Package/release version mismatch; reinstall the package');
  const platform = choosePlatform();
  const artifact = manifest.platforms[platform];
  if (!artifact) throw new Error(`No binary shipped for ${platform}`);
  const binary = path.join(packageRoot, artifact.path);
  if (crypto.createHash('sha256').update(fs.readFileSync(binary)).digest('hex') !== artifact.sha256) throw new Error('Packaged binary checksum mismatch; reinstall');
  const version = spawnSync(binary, ['--version'], {encoding:'utf8'});
  if (version.status !== 0 || version.stdout.trim() !== `codex-mesh ${pkg.version}`) throw new Error('Binary/package version mismatch or binary cannot run');
  return {binary, version:pkg.version, packageRoot, artifact};
}
