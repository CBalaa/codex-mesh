#!/usr/bin/env python3
"""Verify legacy Node recovery against an unchanged Hub and isolated native daemon.

Uses only newly created fixture threads and metadata reads. Real model turns
persist the fixture and hold a harmless fixture tool to test active admission.
No native histories, private session discovery or production services are used.
"""
import argparse
import asyncio
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time
import tomllib
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('recovery_stock', ROOT / 'scripts/probe-stock-mcp.py')
stock = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stock)


def toml_document(data):
    lines = []
    def emit(table, prefix=()):
        if prefix:
            lines.append('[' + '.'.join(json.dumps(part) for part in prefix) + ']')
        for key, value in table.items():
            if not isinstance(value, dict):
                lines.append(json.dumps(key) + ' = ' + json.dumps(value))
        for key, value in table.items():
            if isinstance(value, dict):
                emit(value, (*prefix, key))
    emit(data)
    return '\n'.join(lines) + '\n'


async def run(args):
    if args.evidence.exists():
        raise FileExistsError('refusing to replace evidence')
    runtime = Path(tempfile.mkdtemp(prefix='mr-', dir='/tmp'))
    runtime.chmod(0o700)
    evidence = {'runtime': str(runtime), 'checks': {}, 'passed': False,
                'model_calls': 0, 'native_history_reads': 0, 'threads': []}
    processes = []
    client = None
    daemon_started = False
    original_codex = shutil.which('codex')
    original_status = json.loads(subprocess.check_output([original_codex, 'app-server', 'daemon', 'version'], text=True))
    managed = Path(original_status['managedCodexPath']).parent.parent
    original_home = Path(os.environ.get('CODEX_HOME', Path.home() / '.codex'))
    providers = tomllib.loads((original_home / 'config.toml').read_text())
    native_home = runtime / 'c'
    native_home.mkdir(mode=0o700)
    mesh_home = runtime / 'm'
    env = {**os.environ, 'HOME': str(runtime), 'CODEX_HOME': str(native_home),
           'CODEX_MESH_HOME': str(mesh_home), 'npm_config_cache': str(runtime / 'cache')}
    hub_dir = runtime / 'h'
    hub_dir.mkdir(mode=0o700)

    def check(name, passed):
        evidence['checks'][name] = bool(passed)
        stock.helpers.private_json(args.evidence, evidence)
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)
        if not passed:
            raise AssertionError(name)

    def command(argv, check_exit=True, timeout=45):
        result = subprocess.run([str(part) for part in argv], env=env, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
        if check_exit and result.returncode:
            raise RuntimeError(f'{Path(str(argv[0])).name} {argv[1]} failed: {result.stderr[-1500:]}')
        return result

    def state():
        return json.loads((mesh_home / 'installation.json').read_text())

    async def health():
        reader, writer = await asyncio.open_unix_connection(state()['socket'])
        writer.write(b'{"op":"health"}\n')
        await writer.drain()
        result = json.loads(await asyncio.wait_for(reader.readline(), 5))['result']
        writer.close()
        await writer.wait_closed()
        return result

    async def until(predicate, timeout=20):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            try:
                result = await predicate()
                if result:
                    return result
            except (OSError, KeyError):
                pass
            await asyncio.sleep(.1)
        raise TimeoutError('fixture did not become ready')

    try:
        for label, archive in [('legacy', args.legacy), ('candidate', args.candidate)]:
            prefix = runtime / label
            command(['npm', 'install', '--global', '--prefix', prefix, archive, '--no-audit', '--no-fund'])
            evidence[label + '_sha256'] = hashlib.sha256(archive.read_bytes()).hexdigest()
        legacy = runtime / 'legacy/bin/codex-mesh'
        candidate = runtime / 'candidate/bin/codex-mesh'
        config = {key: providers[key] for key in ('model_provider', 'model_providers') if key in providers}
        config.update({'approval_policy': 'on-request', 'sandbox_mode': 'read-only', 'model': args.model, 'model_reasoning_effort': 'low'})
        stock.helpers.private_write(native_home / 'config.toml', toml_document(config))
        if (original_home / 'auth.json').exists():
            (native_home / 'auth.json').symlink_to(original_home / 'auth.json')
        package = native_home / 'packages/app-server-daemon'
        package.mkdir(parents=True, mode=0o700)
        (package / 'current').symlink_to(managed)
        command([original_codex, 'app-server', 'daemon', 'start'])
        daemon_started = True
        daemon = json.loads(command([original_codex, 'app-server', 'daemon', 'version']).stdout)
        daemon_identity = (native_home / 'app-server-daemon/daemon.pid').read_bytes()
        check('IsolatedNativeDaemon', str(runtime) in daemon['socketPath'] and daemon['status'] == 'running')
        evidence['native_version'] = daemon['appServerVersion']
        client = await stock.stock_client(daemon['socketPath'], 120)
        workspace = runtime / 'work'
        workspace.mkdir(mode=0o700)
        for _index in range(2):
            created = await client.call('thread/start', {'cwd': str(workspace), 'model': args.model, 'approvalPolicy': 'on-request', 'sandbox': 'read-only', 'dynamicTools': [{'type': 'function', 'name': 'original_probe', 'description': 'Harmless test fixture checkpoint.', 'inputSchema': {'type': 'object', 'properties': {}, 'additionalProperties': False}}]})
            evidence['threads'].append(created['thread']['id'])
        enrolled_id, unjoined_id = evidence['threads']
        client.thread = enrolled_id
        await client.turn('Reply READY, without using tools or reading files.')
        evidence['model_calls'] += 1
        credentials = hub_dir / 'credentials.json'
        manager_file = hub_dir / 'admin.token'
        command([args.hub, 'credentials', 'issue', '--credentials', credentials, '--token-file', manager_file, '--name', 'recovery-admin', '--role', 'client'])
        node_token = hub_dir / 'old.token'
        command([args.hub, 'credentials', 'issue', '--credentials', credentials, '--token-file', node_token, '--name', 'recovery-node', '--role', 'node'])
        with socket.socket() as reserve:
            reserve.bind(('127.0.0.1', 0))
            port = reserve.getsockname()[1]
        hub_url = f'http://127.0.0.1:{port}'
        with open(runtime / 'hub.log', 'wb') as log:
            hub = subprocess.Popen([str(args.hub), 'hub', '--bind', f'127.0.0.1:{port}', '--database', str(hub_dir / 'hub.sqlite'), '--credentials', str(credentials)], env=env, stdout=log, stderr=log)
        processes.append(hub)
        manager = manager_file.read_text().strip()
        async def hub_ready():
            try:
                return await asyncio.to_thread(stock.helpers.rpc, port, manager, 'mesh.list_agents')
            except Exception:
                return None
        await until(hub_ready)
        direct = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with direct.open(hub_url + '/health') as response:
            original_health = json.load(response)
        check('OriginalHub070', original_health['version'] == '0.7.0')
        setup = ['setup', '--non-interactive', '--hub', hub_url, '--node-token-file', node_token,
                 '--codex', original_codex, '--service', 'process', '--skills-dir', native_home / 'skills']
        command([legacy, *setup])
        await stock.local_call(state()['socket'], enrolled_id, 'mesh_join')
        await stock.local_call(state()['socket'], enrolled_id, 'mesh_leave')
        check('PublishedLegacyReproducesFalseEnrollmentCount', (await health())['enrolled_count'] == 1)
        old_pid = state()['process']['pid']
        command([candidate, *setup])
        new_health = await health()
        check('UpgradePastLegacyLeftRecord', state()['process']['pid'] != old_pid and new_health['enrolled_count'] == 0 and new_health['left_count'] == 1)
        repeated = await stock.local_call(state()['socket'], unjoined_id, 'mesh_leave')
        check('UnjoinedLeaveIsIdempotent', repeated['already_left'] and (await health())['enrolled_count'] == 0)
        command([legacy, *setup])
        await stock.local_call(state()['socket'], enrolled_id, 'mesh_join')
        try:
            await stock.local_call(state()['socket'], unjoined_id, 'mesh_leave')
            check('LegacyNewSessionCannotLeaveOriginalMembership', False)
        except RuntimeError as error:
            check('LegacyNewSessionCannotLeaveOriginalMembership', 'explicit mesh_join is required first' in str(error))
        old_state = state()
        old_config = json.loads(Path(old_state['nodeConfig']).read_text())
        stock.helpers.rpc(port, manager, 'mesh.delete_node', {'node_id': old_state['nodeId']})
        async def disconnected():
            return not (await health())['hub_connected']
        await until(disconnected)
        try:
            await stock.local_call(old_state['socket'], enrolled_id, 'mesh_leave')
            check('LegacyOfflineLeaveCannotClearMembership', False)
        except RuntimeError:
            check('LegacyOfflineLeaveCannotClearMembership', True)
        replacement_token = hub_dir / 'new.token'
        replacement = json.loads(command([args.hub, 'credentials', 'issue', '--credentials', credentials, '--token-file', replacement_token, '--name', 'replacement-node', '--role', 'node']).stdout)
        replacement_setup = setup.copy()
        credential_option = replacement_setup.index('--node-token-file')
        del replacement_setup[credential_option:credential_option + 2]
        staged_token = mesh_home / 'node.token.replacement'
        stock.helpers.private_write(staged_token, replacement_token.read_text())
        os.replace(staged_token, mesh_home / 'node.token')
        check('ReplacementCredentialSavedBeforeDeferredSetup', (mesh_home / 'node.token').read_bytes() == replacement_token.read_bytes())
        async def republished():
            agents = stock.helpers.rpc(port, manager, 'mesh.list_agents')['agents']
            return any(agent['session_id'] == enrolled_id and agent['node_id'] == replacement['node_id'] for agent in agents)
        await until(republished, 25)
        check('LegacyNodeRepublishesOldMembershipUnderReplacementCredential', True)
        refused = command([candidate, *replacement_setup], check_exit=False)
        check('ReauthorizationStillProtectsEnrolledSession', refused.returncode != 0 and enrolled_id in refused.stderr and '--reset-node' in refused.stderr and state()['process']['pid'] == old_state['process']['pid'])
        command([candidate, *replacement_setup, '--reset-node'])
        current_state = state()
        current_config = json.loads(Path(current_state['nodeConfig']).read_text())
        check('IdleLegacyRecoveryRotatesNodeIdentity', current_state['nodeId'] == replacement['node_id'] != old_state['nodeId'])
        check('OldStatePreservedAndNewStateSeparate', Path(old_config['state_dir'], 'node.sqlite').exists() and current_config['state_dir'] != old_config['state_dir'])
        with sqlite3.connect('file:' + str(Path(old_config['state_dir'], 'node.sqlite')) + '?mode=ro', uri=True) as previous_db:
            check('PreservedStateHasOriginalMembershipAndIntegrity', previous_db.execute('SELECT joined FROM sessions WHERE session_id=?', [enrolled_id]).fetchone()[0] == 1 and previous_db.execute('PRAGMA integrity_check').fetchone()[0] == 'ok')
        check('RecoveredNodeStartsWithoutEnrollment', (await health())['enrolled_count'] == 0 and not stock.helpers.rpc(port, manager, 'mesh.list_agents')['agents'])
        doctor = json.loads(command([candidate, 'doctor', '--json']).stdout)
        detail = next(check for check in doctor['checks'] if check['name'] == 'local Mesh membership')
        check('DoctorReportsActualEmptyMembership', doctor['ok'] and detail['details']['enrolled_count'] == 0 and detail['details']['sessions'] == [])
        command([candidate, *replacement_setup])
        check('RepeatedSetupRetainsRecoveredStateAndNode', state()['process']['pid'] == current_state['process']['pid'] and json.loads(Path(state()['nodeConfig']).read_text())['state_dir'] == current_config['state_dir'])
        native = (await client.call('thread/read', {'threadId': enrolled_id, 'includeTurns': False}))['thread']
        check('OriginalNativeThreadAndDaemonPreserved', native['id'] == enrolled_id and (native_home / 'app-server-daemon/daemon.pid').read_bytes() == daemon_identity)
        await stock.local_call(current_state['socket'], enrolled_id, 'mesh_join')
        joined = stock.helpers.rpc(port, manager, 'mesh.list_agents')['agents']
        check('ExplicitRejoinUsesReplacementNodeIdentity', len(joined) == 1 and joined[0]['session_id'] == enrolled_id and joined[0]['node_id'] == current_state['nodeId'])
        guarded = command([candidate, *replacement_setup, '--node-name', 'changed'], check_exit=False)
        check('NormalUpgradeGuardRetained', guarded.returncode != 0 and enrolled_id in guarded.stderr and state()['process']['pid'] == current_state['process']['pid'])
        client.socket.hold_native = True
        busy_turn = asyncio.create_task(client.turn('Call original_probe exactly once, wait for its result, then reply DONE. Do not use any other tool.'))
        await asyncio.wait_for(client.socket.held.wait(), 90)
        async def busy():
            return (await health())['active_count'] > 0
        await until(busy)
        refused_reset = command([candidate, *replacement_setup, '--reset-node'], check_exit=False)
        check('ActiveNativeWorkBlocksExplicitReset', refused_reset.returncode != 0 and '1 active session' in refused_reset.stderr and state()['process']['pid'] == current_state['process']['pid'])
        client.socket.release.set()
        await busy_turn
        evidence['model_calls'] += 1
        client.socket.hold_native = False
        stock.helpers.rpc(port, manager, 'mesh.delete_node', {'node_id': current_state['nodeId']})
        await until(disconnected)
        left = await stock.local_call(current_state['socket'], enrolled_id, 'mesh_leave')
        check('OfflineLeaveClearsLocalMembership', left['membership_status'] == 'left' and left['hub_synced'] is False and (await health())['enrolled_count'] == 0)
        check('OfflineLeaveCanBeRepeated', (await stock.local_call(current_state['socket'], enrolled_id, 'mesh_leave'))['already_left'])
        with direct.open(hub_url + '/health') as response:
            check('HubVersionUnchanged', json.load(response) == original_health and hub.poll() is None)
        evidence['passed'] = True
    finally:
        if client:
            await client.close()
        installation = mesh_home / 'installation.json'
        if installation.exists():
            saved = json.loads(installation.read_text())
            process = saved.get('process', {})
            if process.get('pid'):
                executable = Path(f"/proc/{process['pid']}/exe")
                if executable.exists() and str(executable.resolve()) == saved['binary']:
                    os.kill(process['pid'], 15)
        if daemon_started:
            try:
                command([original_codex, 'app-server', 'daemon', 'stop'], check_exit=False, timeout=15)
            except subprocess.TimeoutExpired:
                evidence['cleanup_note'] = 'Graceful fixture daemon stop timed out; only verified fixture processes terminated'
                pidfile = native_home / 'app-server-daemon/daemon.pid'
                if pidfile.exists():
                    saved = json.loads(pidfile.read_text())
                    pid = saved['pid']
                    process_path = Path(f'/proc/{pid}')
                    if process_path.exists() and int((process_path / 'stat').read_text().split(') ', 1)[1].split()[19]) == saved['processIdentity']['startTicks'] and ('CODEX_HOME=' + str(native_home)).encode() in (process_path / 'environ').read_bytes().split(b'\0'):
                        for child in (process_path / f'task/{pid}/children').read_text().split():
                            try:
                                os.kill(int(child), 15)
                            except ProcessLookupError:
                                pass
                        os.kill(pid, 15)
        for process in processes:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=10)
        stock.helpers.private_json(args.evidence, evidence)
        print(json.dumps(evidence, ensure_ascii=False), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ['candidate', 'legacy', 'hub', 'evidence']:
        parser.add_argument('--' + name, type=Path, required=True)
    parser.add_argument('--model', default='gpt-6.1-sol')
    args = parser.parse_args()
    for name in ['candidate', 'legacy', 'hub', 'evidence']:
        setattr(args, name, getattr(args, name).resolve())
    asyncio.run(run(args))


if __name__ == '__main__':
    main()
