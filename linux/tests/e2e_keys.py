#!/usr/bin/env python3
"""E2E das teclas simuladas no formato do XMBC ({CTRL}A, {ALT}{F4}, {PRESS}ab{WAITMS100}{RELEASE}ba, {HOLDMS:50}r) e do formato antigo (ctrl+c).
Uso: python3 -u e2e_keys.py <exoinput-bin>"""
import os, select, subprocess, sys, tempfile, time
from evdev import UInput, InputDevice, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

BTN = {"X1": e.BTN_SIDE, "X2": e.BTN_EXTRA, "Middle": e.BTN_MIDDLE, "Right": e.BTN_RIGHT}
MAP = {"X1": "{CTRL}A", "X2": "{ALT}{F4}", "Middle": "{PRESS}ab{WAITMS100}{RELEASE}ba", "Right": "{HOLDMS:50}r"}
cfg = '[default]\nname = "Default"\n[[default.layers]]\n' + "".join(f'{b} = {{ Keys = {{ keys = "{v}" }} }}\n' for b, v in MAP.items())
cfg += 'WheelUp = { Keys = { keys = "ctrl+shift+t" } }\nWheelDown = { Keys = { keys = "{WAITMS500}z" } }\n'
open(path := tempfile.mktemp(suffix=".toml"), "w").write(cfg)
fake = UInput({e.EV_KEY: [e.BTN_LEFT, *BTN.values()], e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL]}, name="fake keys mouse"); time.sleep(0.5)
d = subprocess.Popen([sys.argv[1], path], stderr=subprocess.DEVNULL, env=dict(os.environ, EXOINPUT_SOCK=tempfile.mktemp(suffix=".sock"))); time.sleep(3.5)
out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")
def name(c):
    n = e.KEY.get(c) or e.BTN.get(c)   # alguns códigos têm aliases (BTN_LEFT/BTN_MOUSE): vêm como lista
    return n[0] if isinstance(n, (list, tuple)) else n

def got(t=0.6):
    ev, end = [], time.time() + t
    while time.time() < end:
        if select.select([out.fd], [], [], 0.05)[0]: ev += [(x.timestamp(), name(x.code).replace("KEY_", ""), x.value) for x in out.read() if x.type == e.EV_KEY]
    return ev
def tap(b): fake.write(e.EV_KEY, b, 1); fake.syn(); fake.write(e.EV_KEY, b, 0); fake.syn()
r = []
def check(nome, cond, extra=""): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else extra)
seq = lambda ev: [(n, v) for _, n, v in ev]

got(); tap(BTN["X1"])
check("{CTRL}A -> ctrl desce, a toca, ctrl sobe", seq(got()) == [("LEFTCTRL", 1), ("A", 1), ("A", 0), ("LEFTCTRL", 0)])
tap(BTN["X2"])
check("{ALT}{F4}", seq(got()) == [("LEFTALT", 1), ("F4", 1), ("F4", 0), ("LEFTALT", 0)])
tap(BTN["Middle"]); ev = got(0.9)
check("{PRESS}ab{WAITMS100}{RELEASE}ba: a,b descem; ~100 ms; b,a sobem", seq(ev) == [("A", 1), ("B", 1), ("B", 0), ("A", 0)], seq(ev))
gap = (ev[2][0] - ev[1][0]) * 1000 if len(ev) == 4 else -1
check("a espera entre descer e subir é ~100 ms (%.0f ms)" % gap, 90 <= gap <= 160, gap)
tap(BTN["Right"]); ev = got(0.5)
gap = (ev[1][0] - ev[0][0]) * 1000 if len(ev) == 2 else -1
check("{HOLDMS:50}r: r segurada ~50 ms (%.0f ms)" % gap, seq(ev) == [("R", 1), ("R", 0)] and 45 <= gap <= 100, ev)
fake.write(e.EV_REL, e.REL_WHEEL, 1); fake.syn()
check("formato antigo ctrl+shift+t na roda", seq(got()) == [("LEFTCTRL", 1), ("LEFTSHIFT", 1), ("T", 1), ("T", 0), ("LEFTSHIFT", 0), ("LEFTCTRL", 0)])
# espera longa NÃO pode travar o mouse: WheelDown dorme 500 ms numa thread; o clique esquerdo logo depois tem de passar na hora
fake.write(e.EV_REL, e.REL_WHEEL, -1); fake.syn(); t0 = time.time(); time.sleep(0.05)
tap(e.BTN_LEFT); ev = got(0.8)
left = [x for x in ev if x[1] == "BTN_LEFT"]
check("durante {WAITMS500} o botão esquerdo passa sem atraso", len(left) == 2 and (left[0][0] - t0) < 0.3, ev)
check("e depois da espera a tecla z sai", ("Z", 1) in seq(ev), ev)
check("daemon vivo", d.poll() is None)
d.terminate(); d.wait()
sys.exit(0 if all(r) else 1)
