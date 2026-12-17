#!/usr/bin/python3
"""Test-only simulated CoreDevice adapter. No phone, camera or LAN access.

Invoke through tests/desktop.sh. This deliberately refuses the actual user data folder.
"""
import base64
import http.server
import json
import os
from pathlib import Path
import sys
import signal
import time

folder = Path(os.environ["XDG_DATA_HOME"])
assert folder.parent.name.startswith("iphone-desk-qa.") and folder.parent.parent == Path("/tmp")
assert "--remotepairing" in sys.argv or "pair-host" in sys.argv
if "pair-host" in sys.argv:
    print("Enter this code on your device: 123456", flush=True)
    time.sleep(0.6)
    records = folder / "pymobiledevice3"
    records.mkdir(exist_ok=True)
    (records / "remote_TEST.plist").touch()
    sys.exit()
assert sys.argv[sys.argv.index("--udid") + 1] == "TEST"
if "auto-mount" in sys.argv:
    sys.exit()
assert "serve-web" in sys.argv
import gi
gi.require_version("Gst", "1.0")
from gi.repository import Gst
Gst.init()
pipe = Gst.parse_launch(
    "videotestsrc pattern=smpte num-buffers=10 ! video/x-raw,format=I420,width=360,height=640,framerate=30/1 "
    "! x265enc speed-preset=ultrafast tune=zerolatency key-int-max=10 option-string=pools=1 "
    "! h265parse ! video/x-h265,stream-format=hvc1,alignment=au ! appsink name=sink sync=false"
)
pipe.set_state(Gst.State.PLAYING)
sink = pipe.get_by_name("sink")
frames = []
def data(buf):
    return buf.extract_dup(0, buf.get_size())
for i in range(10):
    sample = sink.emit("pull-sample")
    if not i:
        codec = data(sample.get_caps().get_structure(0).get_value("codec_data"))
    frame = data(sample.get_buffer())
    frames.append((len(frame)+1).to_bytes(4, "big") + bytes([int(i != 0)]) + frame)
pipe.set_state(Gst.State.NULL)
auth = "Basic " + base64.b64encode(("desk:"+input().strip()).encode()).decode()

class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def answer(self, body):
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        assert self.headers["Authorization"] == auth
        if self.path == "/codec":
            self.answer(json.dumps({"description": base64.b64encode(codec).decode(), "display":{"rotation":0}}).encode())
            return
        assert self.path == "/stream.bin"
        (folder.parent/"ready").touch()
        self.send_response(200)
        self.send_header("Transfer-Encoding","chunked")
        self.end_headers()
        while True:
            for frame in frames:
                self.wfile.write(f"{len(frame):x}\r\n".encode()+frame+b"\r\n")
                time.sleep(.04)

    def do_POST(self):
        assert self.headers["Authorization"] == auth
        value = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        with (folder.parent/"events").open("a") as log:
            print(json.dumps([self.path, value]), file=log)
        self.answer(b"ok")

def stop(*_):
    (folder.parent/"stopped").touch()
    sys.exit(0)
signal.signal(signal.SIGTERM,stop)
port = int(sys.argv[sys.argv.index("--http-port")+1])
http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
