#!/usr/bin/env python3
"""Verify installed Skill/MCP on an explicit daemon using only newly owned threads.

No daemon restart, private thread discovery, config override, or history copy.
The test frontend approves only Mesh MCP calls, as in probe-stock-mcp.py.
"""
import argparse
import asyncio
import datetime
import importlib.util
import json
from pathlib import Path
import time
import urllib.request
import urllib.parse

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('stock_probe', ROOT / 'scripts/probe-stock-mcp.py')
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


async def run(args):
    evidence_path = args.evidence
    if bool(args.hub) != bool(args.operator_token_file):
        raise ValueError('--hub and --operator-token-file must be supplied together')
    if args.hub:
        endpoint = urllib.parse.urlsplit(args.hub)
        if endpoint.username or endpoint.password or not (endpoint.scheme == 'https' or
                (endpoint.scheme == 'http' and endpoint.hostname in ('localhost', '127.0.0.1', '::1'))):
            raise ValueError('cleanup Hub requires loopback HTTP or verified HTTPS')
        if args.operator_token_file.stat().st_mode & 0o077:
            raise ValueError('operator token must be private (0600)')
    if evidence_path.exists():
        raise FileExistsError('refusing to overwrite evidence')
    clients, owned, joined = [], [], []
    evidence = {'timestamp': datetime.datetime.now(datetime.timezone.utc).isoformat(),
                'scope': 'Installed user Skill and global MCP, ordinary owning daemon, new test threads only',
                'checks': {}, 'threads': [], 'passed': False}

    def check(name, condition):
        evidence['checks'][name] = bool(condition)
        print(name + ': ' + ('PASS' if condition else 'FAIL'), flush=True)
        if not condition:
            raise AssertionError(name)

    async def read(client):
        return (await client.call('thread/read', {'threadId': client.thread, 'includeTurns': True}))['thread']

    try:
        a = await probe.stock_client(args.daemon_socket, args.timeout)
        clients.append(a)
        skills = await a.call('skills/list', {'cwds': [str(ROOT)], 'forceReload': True})
        matching = [s for entry in skills['data'] for s in entry.get('skills', []) if s['name'] == 'codex-mesh']
        check('NativeDaemonDiscoversInstalledSkill', len(matching) == 1)
        skill_path = matching[0]['path']
        evidence['skill_path'] = skill_path
        for client in [a, await probe.stock_client(args.daemon_socket, args.timeout)]:
            if client is not a:
                clients.append(client)
            created = await client.call('thread/start', {
                'cwd': str(ROOT), 'approvalPolicy': 'untrusted', 'sandbox': 'read-only',
                'model': args.model})
            client.thread = created['thread']['id']
            owned.append(client)
            evidence['threads'].append(client.thread)
        b = owned[1]
        # No per-thread MCP override: test the actual installed global registration.
        for client in owned:
            try:
                await probe.local_call(args.mcp_socket, client.thread, 'mesh_whoami')
            except RuntimeError as error:
                check('NoImplicitEnrollment-' + client.thread, 'mesh_join' in str(error))
            else:
                check('NoImplicitEnrollment-' + client.thread, False)
        result = await b.call('turn/start', {'threadId': b.thread, 'input': [
            {'type': 'skill', 'name': 'codex-mesh', 'path': skill_path},
            {'type': 'text', 'text': 'Use $codex-mesh to explicitly join this session and report its Mesh identity. Do not use shell commands or read the repository. When a Mesh task arrives, follow the skill to reply with result and notify.'}]})
        turn_id = result['turn']['id']
        await b.wait(lambda: turn_id in b.completed, 'skill join turn')
        history = await read(b)
        check('InstalledSkillInvokesGlobalMeshMcp', bool(probe.mcp_items(history, 'mesh_join')))
        identity = await probe.local_call(args.mcp_socket, b.thread, 'mesh_whoami')
        joined.append(b)
        check('RecipientEnrolledWithNativeId', identity.get('session_id') == b.thread)
        await a.turn(f'Use $codex-mesh. Explicitly join Mesh, list machines and enrolled agents, then send exactly one task to recipient_session_id {b.thread}: "Compute 19*23 and reply using Mesh MCP to sender_session_id in the trusted Mesh header; use message_type=result, delivery_mode=notify." Do not use shell commands, inspect repository files, or send any other message.')
        joined.append(a)
        history = await read(a)
        check('NaturalLanguageFindsMeshWorkflow', all(probe.mcp_items(history, t) for t in ('mesh_join', 'mesh_list_nodes', 'mesh_list_agents', 'mesh_send_message')))
        deadline = time.monotonic() + args.timeout
        inbox = []
        def has_reply(items):
            return any('437' in str(item.get('message', {}).get('content'))
                       and item.get('message', {}).get('sender_session_id') == b.thread
                       for item in items)

        while time.monotonic() < deadline:
            inbox = await probe.local_call(args.mcp_socket, a.thread, 'mesh_get_messages')
            if has_reply(inbox):
                break
            await asyncio.sleep(1)
        check('DaemonRecipientAutoWakesAndReplies', has_reply(inbox))
        check('RecipientUsesRealMcpReply', bool(probe.mcp_items(await read(b), 'mesh_send_message')))
        await a.turn('Use the Mesh skill to read my Mesh inbox, report the arithmetic result, then leave Mesh. Do not use shell commands.')
        history = await read(a)
        check('ModelReadsInboxAndLeaves', all(probe.mcp_items(history, t) for t in ('mesh_get_messages', 'mesh_leave')))
        joined.remove(a)
        evidence['passed'] = True
    except BaseException as error:
        evidence['error'] = repr(error)
        raise
    finally:
        # Only known new test sessions are touched, including partially joined ones.
        for client in owned:
            try:
                await probe.local_call(args.mcp_socket, client.thread, 'mesh_leave')
            except Exception:
                pass
        for client in clients:
            await client.close()
        if args.hub and owned:
            # Observe Hub membership after late native completion events, not just
            # the local joined flag. Query only advertised metadata.
            await asyncio.sleep(1)
            def overview():
                token = args.operator_token_file.read_text().strip()
                request = urllib.request.Request(args.hub.rstrip('/') + '/v1/rpc',
                    data=json.dumps({'id': 'cleanup', 'method': 'mesh.list_agents',
                                     'params': {'limit': 500}}).encode(),
                    headers={'Authorization': 'Bearer ' + token, 'Content-Type': 'application/json'})
                opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
                with opener.open(request, timeout=10) as response:
                    return json.load(response)['result']['agents']
            try:
                advertised = await asyncio.to_thread(overview)
                remaining = {a['session_id'] for a in advertised} & {c.thread for c in owned}
                check('HubDoesNotReadvertiseLeftTestThreads', not remaining)
            except Exception as error:
                evidence['passed'] = False
                evidence['cleanup_error'] = str(error)
        evidence_path.parent.mkdir(parents=True, exist_ok=True)
        probe.helpers.private_json(evidence_path, evidence)
        print(json.dumps(evidence, ensure_ascii=False))
        if not evidence['passed'] and 'cleanup_error' in evidence:
            raise RuntimeError(evidence['cleanup_error'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--daemon-socket', type=Path, required=True)
    parser.add_argument('--mcp-socket', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    parser.add_argument('--hub', help='Explicit loopback/verified TLS Hub URL for cleanup verification')
    parser.add_argument('--operator-token-file', type=Path)
    parser.add_argument('--model', default='gpt-6.1-sol')
    parser.add_argument('--timeout', type=int, default=240)
    asyncio.run(run(parser.parse_args()))


if __name__ == '__main__':
    main()
