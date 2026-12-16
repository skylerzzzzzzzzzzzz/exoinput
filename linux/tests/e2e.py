#!/usr/bin/env python3
"""E2E: cria um mouse falso via uinput, roda o daemon e checa os eventos reemitidos.
Uso (na VM, usuário no grupo input): python3 e2e.py <exoinput-bin>"""
import subprocess, sys, time, tempfile, select
from evdev import UInput, InputDevice, ecodes as e, list_devices

CFG = """
[default]
name = "Default"
[[default.layers]]
X1 = { Keys = { keys = "ctrl+c" } }
X2 = "Disabled"
Right = { Keys = { keys = "a", timing = "During" } }
Middle = { Layer = 2 }
WheelUp = { Click = "Left" }
[[default.layers]]
X1 = { Click = "Right" }
"""
open(f := tempfile.mktemp(suffix=".toml"), "w").write(CFG)

fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT, e.BTN_MIDDLE, e.BTN_SIDE, e.BTN_EXTRA],
               e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL]}, name="fake test mouse")
time.sleep(0.5)
d = subprocess.Popen([sys.argv[1], f], stderr=subprocess.PIPE)
time.sleep(2)
out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")

def events():
    got = []
    while select.select([out.fd], [], [], 0.4)[0]:
        got += [(ev.code, ev.value) for ev in out.read() if ev.type == e.EV_KEY]
    return got

def events_ts():
    got = []
    while select.select([out.fd], [], [], 0.4)[0]:
        got += [(ev.code, ev.value, ev.timestamp()) for ev in out.read() if ev.type == e.EV_KEY]
    return got

def click(btn):
    fake.write(e.EV_KEY, btn, 1); fake.syn(); fake.write(e.EV_KEY, btn, 0); fake.syn()

def check(name, got, want):
    ok = got == want
    print(("PASS" if ok else "FAIL"), name, got if not ok else "")
    return ok

r = []
click(e.BTN_LEFT);  r.append(check("passthrough left", events(), [(e.BTN_LEFT, 1), (e.BTN_LEFT, 0)]))
click(e.BTN_SIDE);  r.append(check("X1 -> ctrl+c", events(), [(e.KEY_LEFTCTRL, 1), (e.KEY_C, 1), (e.KEY_C, 0), (e.KEY_LEFTCTRL, 0)]))
click(e.BTN_SIDE);  ts = {(c, v): t for c, v, t in events_ts()}
gap = (ts[(e.KEY_C, 0)] - ts[(e.KEY_C, 1)]) * 1000
r.append(check("tap segura a tecla >= 2 ms (%.1f ms)" % gap, gap >= 2, True))
click(e.BTN_EXTRA); r.append(check("X2 disabled", events(), []))
click(e.BTN_RIGHT); r.append(check("Right During -> a", events(), [(e.KEY_A, 1), (e.KEY_A, 0)]))
fake.write(e.EV_REL, e.REL_WHEEL, 1); fake.syn()
r.append(check("wheel up -> left click", events(), [(e.BTN_LEFT, 1), (e.BTN_LEFT, 0)]))
click(e.BTN_MIDDLE); r.append(check("middle=layer swallowed", events(), []))
click(e.BTN_SIDE);  r.append(check("layer2 X1 -> right", events(), [(e.BTN_RIGHT, 1), (e.BTN_RIGHT, 0)]))
d.terminate()
sys.exit(0 if all(r) else 1)
