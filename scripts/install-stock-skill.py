#!/usr/bin/env python3
"""Install the discoverable Skill and register a verified, already-running MCP Node."""
import argparse
import json
import os
from pathlib import Path
import shutil
import socket
import stat
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--socket', type=Path, required=True)
    parser.add_argument('--skills-dir', type=Path, default=Path.home() / '.agents/skills')
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    endpoint = args.socket.absolute()
    meta = endpoint.lstat()
    parent = endpoint.parent.lstat()
    if not (stat.S_ISSOCK(meta.st_mode) and stat.S_ISDIR(parent.st_mode)
            and meta.st_uid == os.getuid() and parent.st_uid == os.getuid()
            and not (meta.st_mode & 0o077) and not (parent.st_mode & 0o077)):
        parser.error('MCP socket and parent must be private and owned by this user')
    with socket.socket(socket.AF_UNIX) as connection:
        connection.settimeout(3)
        connection.connect(str(endpoint))
    requests = [
        {'jsonrpc': '2.0', 'id': 1, 'method': 'initialize', 'params': {
            'protocolVersion': '2024-11-05', 'capabilities': {},
            'clientInfo': {'name': 'mesh-install-check', 'version': '1'}}},
        {'jsonrpc': '2.0', 'id': 2, 'method': 'tools/list', 'params': {}},
    ]
    result = subprocess.run([str(binary), 'mcp', '--socket', str(endpoint)],
                            input=''.join(json.dumps(r) + '\n' for r in requests),
                            text=True, capture_output=True, timeout=10, check=True)
    responses = [json.loads(line) for line in result.stdout.splitlines()]
    if not any(r.get('id') == 1 and 'result' in r for r in responses):
        parser.error('MCP initialization failed')
    tools = next((r.get('result', {}).get('tools', []) for r in responses if r.get('id') == 2), [])
    required = {'mesh_join', 'mesh_leave', 'mesh_whoami', 'mesh_list_nodes',
                'mesh_list_agents', 'mesh_get_status', 'mesh_get_messages', 'mesh_send_message'}
    if {t['name'] for t in tools} != required:
        parser.error('MCP tool discovery did not return the expected Mesh tools')
    source = Path(__file__).resolve().parents[1] / 'skills/codex-mesh'
    target = args.skills_dir.expanduser().absolute() / 'codex-mesh'
    if target.is_symlink() or (target.exists() and not (target / '.codex-mesh-installed').is_file()):
        parser.error(f'refusing to overwrite an unmanaged Skill: {target}')
    target.parent.mkdir(parents=True, exist_ok=True)
    # Copy only this managed Skill, never the surrounding skills/config directory.
    shutil.copytree(source, target, dirs_exist_ok=True)
    (target / '.codex-mesh-installed').write_text('Managed by scripts/install-stock-skill.py\n')
    subprocess.run(['codex', 'mcp', 'add', 'mesh', '--', str(binary), 'mcp',
                    '--socket', str(endpoint)], check=True)
    print(json.dumps({'skill': str(target), 'socket': str(endpoint),
                      'verified_tools': sorted(required), 'enrolled_sessions': 0}))


if __name__ == '__main__':
    main()
