#!/usr/bin/env python3
"""Packaged agents command against a synthetic authenticated 501-row HTTP fixture.

This validates transport/pagination/CLI, not real native Agent enrollment. No
Codex daemon, inference, session history or running cluster is used.
"""
import argparse
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile
import threading


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cli',type=Path,required=True)
    parser.add_argument('--evidence',type=Path,required=True)
    args=parser.parse_args()
    if args.evidence.exists():raise FileExistsError('evidence already exists')
    with tempfile.TemporaryDirectory(prefix='mesh-pages-') as directory:
        root=Path(directory);secret=secrets.token_urlsafe(48);token=root/'admin.token';token.write_text(secret);token.chmod(0o600)
        offsets=[]
        class Handler(BaseHTTPRequestHandler):
            def log_message(self,*args):pass
            def do_POST(self):
                if self.headers.get('Authorization')!='Bearer '+secret:self.send_error(401);return
                request=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                assert self.path=='/v1/rpc' and request['method']=='mesh.list_agents'
                offset=request['params']['offset'];offsets.append(offset)
                rows=[{'session_id':f'fixture-thread-{i:04d}','node_name':'fixture-host','name':f'Fixture {i}','cwd':'/native/path','membership_status':'joined','connection_status':'online','task_status':'idle'} for i in range(offset,min(offset+500,501))]
                data=json.dumps({'id':request['id'],'result':{'agents':rows,'total':501,'offset':offset}}).encode()
                self.send_response(200);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(data)));self.end_headers();self.wfile.write(data)
        server=ThreadingHTTPServer(('127.0.0.1',0),Handler);thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
        try:
            base=[str(args.cli.resolve()),'agents','--hub',f'http://127.0.0.1:{server.server_port}','--token-file',str(token)]
            data=json.loads(subprocess.check_output(base+['--json'],text=True))
            assert len(data)==501 and len({a['session_id'] for a in data})==501 and offsets==[0,500]
            assert all(a['cwd']=='/native/path' for a in data)
            text=subprocess.check_output(base,text=True)
            assert text.rstrip().endswith('501 enrolled agent(s)') and offsets==[0,500,0,500]
            result={'kind':'synthetic HTTP metadata fixture, not real native Agents','rows':len(data),'offsets':offsets,'native_paths_preserved':True,'passed':True}
            args.evidence.parent.mkdir(parents=True,exist_ok=True);args.evidence.write_text(json.dumps(result,indent=2)+'\n');os.chmod(args.evidence,0o600)
            print(json.dumps(result))
        finally:server.shutdown();server.server_close()


if __name__=='__main__':main()
