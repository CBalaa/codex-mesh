#!/usr/bin/env node
// Maintainer-only: stage an allowlisted release; consumers never compile/download.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import {fileURLToPath} from 'node:url';
import {execFileSync} from 'node:child_process';
import {choosePlatform} from '../npm/lib/platform.mjs';
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
const pkg=JSON.parse(fs.readFileSync(path.join(root,'package.json')));
const rust=fs.readFileSync(path.join(root,'Cargo.toml'),'utf8').match(/version = "([^"]+)"/)[1];
if (pkg.version !== rust) throw new Error('Rust/npm versions differ');
const binary=process.env.CODEX_MESH_RELEASE_BINARY || path.join(root,'target/release/codex-mesh');
if(execFileSync(binary,['--version'],{encoding:'utf8'}).trim()!==`codex-mesh ${pkg.version}`) throw new Error('Rebuild release binary for package version');
const platform=choosePlatform();
const stage=path.join(root,'artifacts/npm-stage');
fs.rmSync(stage,{recursive:true,force:true});fs.mkdirSync(stage,{recursive:true});
for(const name of ['npm/bin','npm/lib','skills/codex-mesh','README.md','LICENSE','docs/INSTALL.md']) fs.cpSync(path.join(root,name),path.join(stage,name),{recursive:true});
const releasePackage={...pkg};delete releasePackage.scripts;
fs.writeFileSync(path.join(stage,'package.json'),JSON.stringify(releasePackage,null,2)+'\n');
const skill=path.join(stage,'skills/codex-mesh/SKILL.md');
if(!fs.readFileSync(skill,'utf8').includes(`version: "${pkg.version}"`)) throw new Error('Skill version differs');
const artifactPath=`platforms/${platform}/codex-mesh`;
fs.mkdirSync(path.dirname(path.join(stage,artifactPath)),{recursive:true});fs.copyFileSync(binary,path.join(stage,artifactPath));fs.chmodSync(path.join(stage,artifactPath),0o755);
fs.writeFileSync(path.join(stage,'release.json'),JSON.stringify({version:pkg.version,protocolVersion:1,platforms:{[platform]:{path:artifactPath,sha256:crypto.createHash('sha256').update(fs.readFileSync(binary)).digest('hex'),nodeMinimum:'24.19.0',glibcMinimum:'2.35'}}},null,2)+'\n');
const output=path.join(root,'artifacts/npm');fs.mkdirSync(output,{recursive:true});
const result=JSON.parse(execFileSync('npm',['pack','--json','--pack-destination',output],{cwd:stage,encoding:'utf8'}))[0];
console.log(JSON.stringify({tarball:path.join(output,result.filename),...result},null,2));
