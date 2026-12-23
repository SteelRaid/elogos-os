#!/usr/bin/env python3
"""QMP helper v7: shot NAME | click X Y | dblclick X Y | key ctrl-alt-t | type "text\\n"
Pixel coords for 1280x800 framebuffer, scaled to QMP abs 0..32767."""
import socket, sys, time, os, json
from PIL import Image
QMP = os.environ.get("CHESS_QMP", "/tmp/chess-v31-qmp.sock")
OUT = os.path.expanduser("~/workspace/chess-os-iso/screenshots-v31-final")
os.makedirs(OUT, exist_ok=True); os.makedirs("/tmp/v31ftmp", exist_ok=True)
s = socket.socket(socket.AF_UNIX); s.connect(QMP)
f = s.makefile("rwb", buffering=0)
f.readline()
def qmp(cmd, args=None):
    m = {"execute": cmd}
    if args: m["arguments"] = args
    f.write((json.dumps(m) + "\n").encode())
    while True:
        line = f.readline()
        if not line: return None
        d = json.loads(line)
        if "return" in d or "error" in d: return d
qmp("qmp_capabilities")
W, H = 1280, 800
def shot(name):
    qmp("screendump", {"filename": f"/tmp/v31ftmp/{name}.ppm"})
    time.sleep(0.5)
    im = Image.open(f"/tmp/v31ftmp/{name}.ppm"); im.save(f"{OUT}/{name}.png")
    print(name, im.size, os.path.getsize(f"{OUT}/{name}.png"))
def move(x, y):
    qmp("input-send-event", {"events": [
        {"type": "abs", "data": {"axis": "x", "value": int(x * 32767 / W)}},
        {"type": "abs", "data": {"axis": "y", "value": int(y * 32767 / H)}}]})
    time.sleep(0.4)
def click(x, y, dbl=False):
    move(x, y)
    for _ in range(2 if dbl else 1):
        qmp("input-send-event", {"events": [{"type": "btn", "data": {"button": "left", "down": True}}]})
        time.sleep(0.15)
        qmp("input-send-event", {"events": [{"type": "btn", "data": {"button": "left", "down": False}}]})
        time.sleep(0.35)
    print("click", x, y)
def key(spec):
    keys = [{"type": "qcode", "data": k} for k in spec.split("-")]
    # ctrl->ctrl, alt->alt, ret, tab, spc etc are valid qcodes; shift ok
    print(qmp("send-key", {"keys": keys, "hold-time": 30}))
    time.sleep(0.5)
def type_text(txt, delay=0.22):
    km = {' ': ['spc'], '-': ['minus'], '/': ['slash'], '.': ['dot'], '_': ['shift','minus'],
          ';': ['semicolon'], '&': ['shift','7'], ':': ['shift','semicolon'], '=': ['equal'],
          '|': ['shift','backslash'], "'": ['apostrophe'], '"': ['shift','apostrophe'],
          '$': ['shift','4'], '(': ['shift','9'], ')': ['shift','0'], '>': ['shift','dot'],
          '<': ['shift','comma'], ',': ['comma'], '*': ['shift','8'], '+': ['shift','equal'],
          '~': ['shift','grave_accent'], '[': ['bracket_left'], ']': ['bracket_right'], '{': ['shift','bracket_left'], '}': ['shift','bracket_right'], '?': ['shift','slash'], '!': ['shift','1'],
          '@': ['shift','2'], '#': ['shift','3'], '%': ['shift','5'], '^': ['shift','6']}
    for ch in txt:
        if ch == '\n': ks = ['ret']
        elif ch.isupper(): ks = ['shift', ch.lower()]
        else: ks = km.get(ch, [ch])
        for k in ks:
            qmp("input-send-event", {"events": [{"type": "key", "data": {"down": True, "key": {"type": "qcode", "data": k}}}]})
        time.sleep(0.004)
        for k in reversed(ks):
            qmp("input-send-event", {"events": [{"type": "key", "data": {"down": False, "key": {"type": "qcode", "data": k}}}]})
        time.sleep(delay)
    print("typed", len(txt))
a = sys.argv[1]
if a == "shot": shot(sys.argv[2])
elif a == "click": click(int(sys.argv[2]), int(sys.argv[3]))
elif a == "dblclick": click(int(sys.argv[2]), int(sys.argv[3]), True)
elif a == "key": key(sys.argv[2])
elif a == "type":
    type_text(sys.argv[2].encode().decode("unicode_escape"), delay=0.30)
elif a == "move": move(int(sys.argv[2]), int(sys.argv[3])); print("moved")
elif a == "rclick":
    move(int(sys.argv[2]), int(sys.argv[3]))
    qmp("input-send-event", {"events": [{"type": "btn", "data": {"button": "right", "down": True}}]})
    time.sleep(0.15)
    qmp("input-send-event", {"events": [{"type": "btn", "data": {"button": "right", "down": False}}]})
    print("rclick", sys.argv[2], sys.argv[3])
