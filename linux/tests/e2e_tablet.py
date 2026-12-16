#!/usr/bin/env python3
"""E2E de ponteiro absoluto (tablet do QEMU/VM): a posição passa intacta por um tablet virtual, e os botões são remapeados como num mouse.
Uso: python3 -u e2e_tablet.py <exoinput-bin>"""
import os, select, subprocess, sys, tempfile, time
from evdev import UInput, InputDevice, AbsInfo, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

CFG = '[default]\nname = "Default"\n[[default.layers]]\nLeft = { Keys = { keys = "c" } }\nX1 = { Click = "Right" }\nRight = "Disabled"\n'
open(cfg := tempfile.mktemp(suffix=".toml"), "w").write(CFG)
AX = lambda mx: AbsInfo(0, 0, mx, 0, 0, 0)
tab = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT, e.BTN_MIDDLE, e.BTN_SIDE, e.BTN_EXTRA], e.EV_REL: [e.REL_WHEEL], e.EV_ABS: [(e.ABS_X, AX(32767)), (e.ABS_Y, AX(20000))]}, name="fake tablet")
# toque (BTN_TOUCH) e caneta ficam LIVRES: nada de capturar tela touch
touch = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_TOUCH], e.EV_ABS: [(e.ABS_X, AX(1000)), (e.ABS_Y, AX(1000))]}, name="fake touchscreen")
time.sleep(0.5)
log = tempfile.mktemp(suffix=".log")
d = subprocess.Popen([sys.argv[1], cfg], stderr=open(log, "w"), env=dict(os.environ, EXOINPUT_SOCK=tempfile.mktemp(suffix=".sock"))); time.sleep(3.5)
dev = lambda n: next(InputDevice(p) for p in list_devices() if InputDevice(p).name == n)
mouse = dev("exoinput virtual mouse")
# numa VM o tablet real do QEMU também é espelhado: acha o NOSSO pelo limite do eixo Y (20000)
vtab = next(d_ for d_ in map(InputDevice, list_devices()) if d_.name == "exoinput virtual tablet" and dict(d_.capabilities()[e.EV_ABS])[e.ABS_Y].max == 20000)

def got(d_, t=0.4):
    ev, end = [], time.time() + t
    while time.time() < end:
        if select.select([d_.fd], [], [], 0.05)[0]: ev += [(x.type, x.code, x.value) for x in d_.read() if x.type != e.EV_SYN]
    return ev
def abs_(x, y): tab.write(e.EV_ABS, e.ABS_X, x); tab.write(e.EV_ABS, e.ABS_Y, y); tab.syn()
def click(b): tab.write(e.EV_KEY, b, 1); tab.syn(); time.sleep(0.05); tab.write(e.EV_KEY, b, 0); tab.syn()
r = []
def check(nome, cond, extra=""): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else extra)
logtxt = open(log).read()
check("captura o tablet de mouse", "capturando fake tablet" in logtxt, logtxt)
check("NÃO captura tela touch", "fake touchscreen" not in logtxt, logtxt)
ai = {a: i for a, i in vtab.capabilities()[e.EV_ABS]}
check("tablet virtual tem os mesmos limites (32767 x 20000)", (ai[e.ABS_X].max, ai[e.ABS_Y].max) == (32767, 20000), ai)
got(mouse); got(vtab)
abs_(12345, 6789)
ev = got(vtab)
check("posição absoluta passa intacta", (e.EV_ABS, e.ABS_X, 12345) in ev and (e.EV_ABS, e.ABS_Y, 6789) in ev, ev)
check("o mouse virtual não recebe a posição", not [x for x in got(mouse) if x[0] == e.EV_ABS])
click(e.BTN_LEFT)
ev = got(mouse)
check("Left do tablet vira a tecla 'c' (tecla simulada)", [(c, v) for t, c, v in ev if t == e.EV_KEY] == [(e.KEY_C, 1), (e.KEY_C, 0)], ev)
check("o botão original não vaza para o tablet virtual", not [x for x in got(vtab) if x[0] == e.EV_KEY])
click(e.BTN_SIDE)
ev = got(mouse)
check("X1 do tablet vira clique direito", [(c, v) for t, c, v in ev if t == e.EV_KEY] == [(e.BTN_RIGHT, 1), (e.BTN_RIGHT, 0)], ev)
click(e.BTN_RIGHT)
check("Right desativado: nada sai", [x for x in got(mouse) if x[0] == e.EV_KEY] == [])
tab.write(e.EV_REL, e.REL_WHEEL, 1); tab.syn()
check("roda do tablet passa pelo mouse virtual", (e.EV_REL, e.REL_WHEEL, 1) in got(mouse))
check("daemon vivo", d.poll() is None)
d.terminate(); d.wait()
sys.exit(0 if all(r) else 1)
