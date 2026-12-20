# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Start a disposable localhost process, test UTF-8/invalid requests, and stop it."""
from pathlib import Path
import http.client
import json
import socket
import subprocess
import sys
import time

exe = Path(sys.argv[1]).resolve()
with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]

def call(path, body=None, headers=None, status=200):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
    try:
        c.request("GET" if body is None else "POST", path, body=body, headers=headers or {})
        r=c.getresponse()
        assert r.status==status,(r.status,status)
        assert not r.getheader("Access-Control-Allow-Origin")
        return json.loads(r.read())
    finally:
        c.close()

p = subprocess.Popen([str(exe),"serve","--port",str(port)], cwd=exe.parent, creationflags=subprocess.CREATE_NO_WINDOW)
try:
    for _ in range(50):
        if p.poll() is not None: raise RuntimeError("API exited early")
        try:
            assert call("/health")["ok"]
            break
        except ConnectionRefusedError:
            time.sleep(.05)
    assert call("/v1/fix",json.dumps(dict(before="🙂 ",word="Превет")))["fix"]=="Привет"
    assert call("/v1/complete","прив".encode())["continuation"]=="ет"
    assert call("/v1/guard",json.dumps(dict(text="код из смс 1234")))["hold"]
    call("/v1/guard",b"{bad",status=400)
    call("/v1/fix",b"{}",status=400)
    call("/v1/fix",status=405)
    call("/v1/guard",b"x"*16400,status=400)
    call("/health",headers={"Origin":"https://example.invalid"},status=400)
    assert call("/health")["ok"]
    print("API: PASS")
finally:
    p.terminate()
    p.wait()
