#!/usr/bin/env python3
"""E2E de "Block original mouse input": Left -> C com bloqueio (só C), sem bloqueio (Left e C), e o interruptor geral. Uso: python3 -u e2e_block.py <exoinput-bin>"""
import os, select, subprocess, sys, tempfile, time
from evdev import UInput, InputDevice, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

def cfg(top, extra): return top + f'[default]\nname = "Default"\n[[default.layers]]\nLeft = {{ Keys = {{ keys = "c", timing = "During"{extra} }} }}\n'
mouse = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT], e.EV_REL: [e.REL_X, e.REL_Y]}, name="fake block mouse"); time.sleep(0.5)
r = []
def check(nome, cond, extra=""): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else extra)
def run(text):
    open(p := tempfile.mktemp(suffix=".toml"), "w").write(text)
    d = subprocess.Popen([sys.argv[1], p], stderr=subprocess.DEVNULL, env=dict(os.environ, EXOINPUT_SOCK=tempfile.mktemp(suffix=".sock"))); time.sleep(3.5)
    out = next(InputDevice(q) for q in list_devices() if InputDevice(q).name == "exoinput virtual mouse")
    def got(t=0.4):
        ev, end = [], time.time() + t
        while time.time() < end:
            if select.select([out.fd], [], [], 0.05)[0]: ev += [(x.code, x.value) for x in out.read() if x.type == e.EV_KEY]
        return ev
    got(); mouse.write(e.EV_KEY, e.BTN_LEFT, 1); mouse.syn(); a = got(); mouse.write(e.EV_KEY, e.BTN_LEFT, 0); mouse.syn(); b = got()
    d.terminate(); d.wait(); return a, b
L, C = e.BTN_LEFT, e.KEY_C
a, b = run(cfg("", ""))
check("bloqueio ligado (padrão): Left -> só o C", (a, b) == ([(C, 1)], [(C, 0)]), (a, b))
a, b = run(cfg("", ", block = false"))
check("bloqueio desligado no mapeamento: Left E C no aperto", a == [(L, 1), (C, 1)], a)
check("... e no soltar", b == [(L, 0), (C, 0)], b)
a, b = run(cfg("pass_original = true\n", ""))
check("interruptor geral desligado: Left E C mesmo com a caixa do mapeamento ligada", a == [(L, 1), (C, 1)] and b == [(L, 0), (C, 0)], (a, b))
sys.exit(0 if all(r) else 1)
