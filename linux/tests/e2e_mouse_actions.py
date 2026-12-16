#!/usr/bin/env python3
"""E2E das ações de mouse, com os cenários medidos no XMBC 2.20.5 (docs/xmbc-observed-behaviour.md, "Ações de mouse").
X1 = Click Left (espelha), X2 = Wheel Up (repete), BTN_LEFT físico = Sticky Right, e o Held com Click como última ação. Uso: python3 e2e_mouse_actions.py <exoinput-bin>"""
import subprocess, sys, time, tempfile, select
from evdev import UInput, InputDevice, ecodes as e, list_devices

CFG = """[default]
name = "Default"
[[default.layers]]
X1 = { Click = "Left" }
X2 = { Scroll = { dx = 0, dy = 1 } }
Middle = { StickyHold = "Right" }
"""
CFG_HELD = """[default]
name = "Default"
[[default.layers]]
X1 = { Held = { steps = [{ ms = 500, action = { Click = "Left" } }, { ms = 1500, action = { Click = "Right" } }] } }
"""
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_MIDDLE, e.BTN_SIDE, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL]}, name="fake test mouse")
time.sleep(0.5)

def run(cfg, scenarios):
    open(f := tempfile.mktemp(suffix=".toml"), "w").write(cfg)
    d = subprocess.Popen([sys.argv[1], f], stderr=subprocess.DEVNULL); time.sleep(3.5)
    out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")
    res = {}
    for nome, fn in scenarios:
        while select.select([out.fd], [], [], 0.05)[0]: out.read()
        t0 = time.time(); fn(); time.sleep(0.5)
        ev = []
        while select.select([out.fd], [], [], 0.05)[0]:
            ev += [(round((x.timestamp() - t0) * 1000), x.type, x.code, x.value) for x in out.read() if x.type in (e.EV_KEY, e.EV_REL) and x.code in (e.BTN_LEFT, e.BTN_RIGHT, e.REL_WHEEL)]
        res[nome] = ev
    d.terminate(); time.sleep(0.5)
    return res

def btn(b, v): fake.write(e.EV_KEY, b, v); fake.syn()
def hold(b, s): return lambda: (btn(b, 1), time.sleep(s), btn(b, 0))
def click(b): btn(b, 1); btn(b, 0)

r = []
def check(nome, cond, ev): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else ev)
keys = lambda ev: [(c, v) for _, t, c, v in ev if t == e.EV_KEY]

m = run(CFG, [("drag", hold(e.BTN_SIDE, 0.8)), ("wheel", hold(e.BTN_EXTRA, 0.3)), ("wheel tap", lambda: click(e.BTN_EXTRA)),
              ("sticky1", lambda: click(e.BTN_MIDDLE)), ("sticky2", hold(e.BTN_MIDDLE, 0.4)), ("sticky3", lambda: click(e.BTN_MIDDLE))])
g = m["drag"]
check("Click espelha: Left desce ao pressionar e sobe ao SOLTAR (~800ms)", keys(g) == [(e.BTN_LEFT, 1), (e.BTN_LEFT, 0)] and g[0][0] < 100 and g[1][0] >= 780, g)
w = [x for x in m["wheel"] if x[2] == e.REL_WHEEL]
gaps = [b[0] - a[0] for a, b in zip(w, w[1:])]
check("Wheel Up repete ~28 ms enquanto preso (0,3 s => 9 a 12 eventos)", 9 <= len(w) <= 12 and gaps and all(15 <= x <= 60 for x in gaps), (len(w), gaps))
check("Wheel Up: toque curto => 1 só evento, sem repeat atrasado", len([x for x in m["wheel tap"] if x[2] == e.REL_WHEEL]) == 1, m["wheel tap"])
check("Sticky: liga ao pressionar (R desce, e fica)", keys(m["sticky1"]) == [(e.BTN_RIGHT, 1)], m["sticky1"])
s2 = m["sticky2"]
check("Sticky: 2º aperto desliga ao SOLTAR (~400ms), não ao pressionar", keys(s2) == [(e.BTN_RIGHT, 0)] and s2[0][0] >= 380, s2)
check("Sticky: 3º aperto liga de novo", keys(m["sticky3"]) == [(e.BTN_RIGHT, 1)], m["sticky3"])

h = run(CFG_HELD, [("tap", hold(e.BTN_SIDE, 0.7)), ("ultima", hold(e.BTN_SIDE, 2.0))])
check("Held com Click, solta aos 700 ms: clique esquerdo inteiro ao soltar", keys(h["tap"]) == [(e.BTN_LEFT, 1), (e.BTN_LEFT, 0)] and h["tap"][0][0] >= 690, h["tap"])
u = h["ultima"]
check("Held com Click como última: R desce aos ~1510 ms e sobe ao soltar (2000 ms)", keys(u) == [(e.BTN_RIGHT, 1), (e.BTN_RIGHT, 0)] and 1490 <= u[0][0] <= 1600 and u[1][0] >= 1980, u)
sys.exit(0 if all(r) else 1)
