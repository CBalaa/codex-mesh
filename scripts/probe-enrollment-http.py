#!/usr/bin/env python3
"""Real local Rust Hub HTTP enrollment acceptance; no Codex sessions or inference."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    if args.evidence.exists():
        raise FileExistsError('refusing to replace evidence')
    binary = args.binary.resolve()
    result = {'kind': 'real loopback Rust Hub HTTP, no model or enrolled sessions', 'checks': {}, 'passed': False}
    def check(name, value):
        result['checks'][name] = bool(value)
        if not value:
            raise AssertionError(name)
    with tempfile.TemporaryDirectory(prefix='mesh-enrollment-http-') as tmp:
        root = Path(tmp)
        root.chmod(0o700)
        creds = root/'credentials.json'
        token_file = root/'manager.token'
        def cli(*argv):
            return subprocess.run([str(binary), *map(str, argv)], check=True, capture_output=True, text=True)
        cli('credentials', 'issue', '--credentials', creds, '--token-file', token_file, '--name', 'manager', '--role', 'client')
        manager = token_file.read_text().strip()
        node, claim = secrets.token_hex(32), secrets.token_hex(32)
        digest = lambda text: hashlib.sha256(text.encode()).hexdigest()
        application = {'node_name': '<test-node>', 'hostname': 'isolated-host', 'token_sha256': digest(node), 'claim_sha256': digest(claim)}
        with socket.socket() as reserve:
            reserve.bind(('127.0.0.1', 0))
            port = reserve.getsockname()[1]
        origin = f'http://127.0.0.1:{port}'
        # Disable ambient proxy discovery for all authenticated local traffic.
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        def request(endpoint, body=None, token=None):
            headers = {}
            if token:
                headers['Authorization'] = 'Bearer '+token
            if body is not None:
                headers['Content-Type'] = 'application/json'
            req = urllib.request.Request(origin+endpoint, data=json.dumps(body).encode() if body is not None else None, headers=headers)
            try:
                response = opener.open(req, timeout=5)
            except urllib.error.HTTPError as error:
                response = error
            with response:
                raw = response.read()
                try:
                    value = json.loads(raw)
                except (ValueError, UnicodeError):
                    value = None
                return response.status, value, dict(response.headers)
        log = open(root/'hub.log', 'wb')
        def start():
            proc = subprocess.Popen([str(binary), 'hub', '--bind', f'127.0.0.1:{port}', '--public-url', origin, '--database', str(root/'hub.sqlite'), '--credentials', str(creds)], stdout=log, stderr=log)
            for _ in range(100):
                if proc.poll() is not None:
                    raise RuntimeError('isolated Hub failed to start')
                try:
                    if request('/health')[0] == 200:
                        return proc
                except OSError:
                    pass
                time.sleep(.05)
            proc.terminate()
            proc.wait(timeout=5)
            raise TimeoutError('isolated Hub start')
        proc = start()
        try:
            check('jsonBodyBound', request('/v1/enrollment/start', {**application, 'hostname': 'x'*5000})[0] == 413)
            check('unknownFieldsRejected', request('/v1/enrollment/start', {**application, 'token': node})[0] == 422)
            status, created, headers = request('/v1/enrollment/start', application)
            check('requestCreatedNoStore', status == 200 and headers.get('cache-control') == 'no-store')
            endpoint = '/v1/enrollment/'+created['request_id']
            check('urlUsesConfiguredOrigin', created['verification_uri'] == origin+'/activate/'+created['request_id'])
            check('lostStartReplaySameIdentity', request('/v1/enrollment/start', application)[1]['node_id'] == created['node_id'])
            check('anonymousMetadataRejected', request(endpoint)[0] == 401)
            check('authenticatedMetadataOmitsSecretsAndHashes', set(request(endpoint, token=manager)[1]) == {'node_name', 'hostname', 'user_code', 'status', 'expires_at'})
            check('urlDoesNotAuthorizePoll', request(endpoint+'/poll', {}, 'wrong-secret-'*4)[0] == 401)
            check('unapprovedNodeCannotAuthenticate', request('/v1/node/check', token=node)[0] == 401)
            decision = {'decision': 'approve', 'user_code': created['user_code']}
            check('managerDefaultCannotApprove', request(endpoint+'/decision', decision, manager)[0] == 403)
            cli('credentials', 'allow-node-enrollment', '--credentials', creds, '--name', 'manager')
            cli('credentials', 'allow-node-enrollment', '--credentials', creds, '--name', 'manager')
            check('managerTokenUnchanged', token_file.read_text().strip() == manager)
            check('wrongConfirmationRejected', request(endpoint+'/decision', {**decision, 'user_code': 'WRONG'}, manager)[0] == 409)
            check('approvalHotGrant', request(endpoint+'/decision', decision, manager)[0] == 200)
            check('approvalIdempotent', request(endpoint+'/decision', decision, manager)[0] == 200)
            check('nodeIndependentIdentity', request('/v1/node/check', token=node)[1]['node_id'] == created['node_id'])
            proc.terminate()
            proc.wait(timeout=5)
            proc = start()
            check('approvedSurvivesRestart', request(endpoint+'/poll', {}, claim)[1]['status'] == 'approved')
            check('completionIdempotent', request(endpoint+'/complete', {}, claim)[0] == 200 and request(endpoint+'/complete', {}, claim)[0] == 200)
            check('onlyHashesInHubGrant', node not in creds.read_text() and claim not in creds.read_text() and manager not in creds.read_text())
            check('hubContainsNoEnrolledAgents', request('/v1/rpc', {'id': 'probe', 'method': 'mesh.list_agents', 'params': {}}, manager)[1]['result']['agents'] == [])
            # Invalid polls are bounded too; the valid 3-second client fits the window.
            statuses = [request(endpoint+'/poll', {}, 'invalid-claim-secret-'*3)[0] for _ in range(31)]
            check('pollRateLimited', 429 in statuses)
            result['passed'] = True
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=5)
            log.close()
            raw_log = (root/'hub.log').read_text()
            check('noTokenInHubLogs', all(token not in raw_log for token in (manager, node, claim)))
            args.evidence.parent.mkdir(parents=True, exist_ok=True)
            args.evidence.write_text(json.dumps(result, indent=2)+'\n')
            os.chmod(args.evidence, 0o600)
    print(json.dumps(result))


if __name__ == '__main__':
    main()
