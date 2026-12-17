"""Exercise the mock mirror on an isolated Xvfb only."""
import ctypes as c
import json
import os
from pathlib import Path
import subprocess
import time

folder = Path(os.environ["XDG_DATA_HOME"])
assert folder.name.startswith("iphone-desk-qa.") and folder.parent==Path("/tmp")
assert os.environ["DISPLAY"] == ":" + (folder/"number").read_text().strip()
x = c.CDLL("libX11.so.6")
xt = c.CDLL("libXtst.so.6")
x.XOpenDisplay.restype = c.c_void_p
d = c.c_void_p(x.XOpenDisplay(None))
assert d

def wait_for(predicate):
    for _ in range(120):
        if predicate():
            return
        time.sleep(.1)
    raise AssertionError("Timed out waiting for simulated device")

def event(fn,*args):
    fn(d,*args,0)
    x.XFlush(d)
    time.sleep(.09)

def click(px,py,drag=None):
    event(xt.XTestFakeMotionEvent,0,px,py)
    event(xt.XTestFakeButtonEvent,1,1)
    if drag:
        event(xt.XTestFakeMotionEvent,0,*drag)
    event(xt.XTestFakeButtonEvent,1,0)

def press(ch):
    code=x.XKeysymToKeycode(d,ord(ch))
    event(xt.XTestFakeKeyEvent,code,1)
    event(xt.XTestFakeKeyEvent,code,0)

def history():
    return [json.loads(s) for s in (folder/"events").read_text().splitlines()]

def scroll(button):
    # X11 wheel events go through the same Slint callback as touchpad scrolling.
    for _ in range(4):
        xt.XTestFakeButtonEvent(d,button,1,0)
        xt.XTestFakeButtonEvent(d,button,0,0)
        x.XFlush(d)
        time.sleep(.035)
    time.sleep(.3)

wait_for(lambda: b'Mira' in subprocess.check_output(["xwininfo","-root","-tree"]))
window = next(line.split()[0] for line in subprocess.check_output(["xwininfo","-root","-tree"],text=True).splitlines() if "Mira" in line)
wait_for(lambda: b"IsViewable" in subprocess.check_output(["xwininfo","-id",window]))
x.XSetInputFocus(d,int(window,16),2,0)
x.XFlush(d)
time.sleep(.6)
click(155,611)
wait_for(lambda: (folder/"iphone-desk/pymobiledevice3/remote_TEST.plist").exists())
time.sleep(.6)
click(155,611)
wait_for(lambda: (folder/"ready").is_file())
time.sleep(1.0)
click(208,455,(160,328))
press("a")
# The 402x714 screen begins at (7,59). Both former overlays must now
# forward clicks to the phone even while the toolbar is visible.
click(376,92)
click(126,733)
press("x")
event(xt.XTestFakeMotionEvent,0,60,22)
time.sleep(1.5)
click(60,22)
time.sleep(.5)
events=history()
touch=[v for k,v in events if k=="/touch"]
releases=[v for v in touch if v["type"]=="release"]
assert len(releases)==3 and touch[0]["type"]=="contact", events
assert touch[0]["y"]>releases[0]["y"] and 32000<touch[0]["x"]<34000
for end,(px,py) in zip(releases,[(160,328),(376,92),(126,733)]):
    assert abs(end["x"]/65535 - (px-7)/402)<.003, end
    assert abs(end["y"]/65535 - (py-59)/714)<.003, end
assert [v for k,v in events if k=="/button"]==[{"name":"home","state":"press"}],events
assert all(k!="/clipboard" for k,_ in events)
assert [v["usages"] for k,v in events if k=="/key"]==[[4],[],[27],[]],events
print("PASS · mock pairing, HEVC, drag, unobstructed edge taps, external Home, keyboard without clipboard")
scroll(6)
assert history()==events, "scrolling over the toolbar reached the device"
event(xt.XTestFakeMotionEvent,0,208,416)
for button,axis,sign in [(7,"x",-1),(6,"x",1),(5,"y",-1),(4,"y",1)]:
    previous=len(history())
    scroll(button)
    gesture=[v for k,v in history()[previous:] if k=="/touch"]
    assert len(gesture)>=3, (button,gesture)
    assert all(p["type"]=="contact" for p in gesture[:-1]) and gesture[-1]["type"]=="release",gesture
    assert (gesture[-1][axis]-gesture[0][axis])*sign>18000,gesture
    assert len({p["y" if axis=="x" else "x"] for p in gesture})==1,gesture
print("PASS · horizontal and vertical scroll gestures, single release, toolbar ignores scroll")
event(xt.XTestFakeMotionEvent,0,180,65)
click(180,22)
wait_for(lambda: (folder/"stopped").exists())
print("PASS · switching modes stops the mirror")
x.XCloseDisplay(d)
