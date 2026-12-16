#!/usr/bin/env python3
"""E2E das abas Scrolling/Options: inverter/escalar roda, ignorar roda mapeada repetida, trocar botões, velocidade e comando ao ativar.
Uso: python3 -u e2e_scroll.py <exoinput-bin>"""
import os, select, subprocess, sys, tempfile, time
from evdev import UInput, InputDevice, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

MARK = tempfile.mktemp(suffix=".marker")
CFG = f'''[default]
name = "Default"
[default.scroll]
invert = true
lines = 6
[default.opts]
swap_buttons = true
ignore_v_ms = 400
mouse_speed = 6
run_command = "touch {MARK}"
[[default.layers]]
WheelUp = {{ Click = "Middle" }}
'''
open(cfg := tempfile.mktemp(suffix=".toml"), "w").write(CFG)
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT, e.BTN_MIDDLE], e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL, e.REL_HWHEEL]}, name="fake scroll mouse")
time.sleep(0.5)
d = subprocess.Popen([sys.argv[1], cfg], stderr=subprocess.DEVNULL, env=dict(os.environ, EXOINPUT_SOCK=tempfile.mktemp(suffix=".sock")))
time.sleep(3.5)
out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")

def got(t=0.4):
    ev, end = [], time.time() + t
    while time.time() < end:
        if select.select([out.fd], [], [], 0.05)[0]: ev += [(x.type, x.code, x.value) for x in out.read() if x.type != e.EV_SYN]
    return ev
def send(t, c, v): fake.write(t, c, v); fake.syn()

r = []
def check(nome, cond, ev=""): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else ev)

got()                                                                           # esvazia
send(e.EV_REL, e.REL_WHEEL, 1)                                                  # para cima = WheelDown depois de invertida (sem mapeamento): sai -1 x lines 6/3 = -2
ev = got(); check("roda sem mapeamento: invertida e 6 linhas (x2)", ev == [(e.EV_REL, e.REL_WHEEL, -2)], ev)
send(e.EV_REL, e.REL_HWHEEL, 1)                                                 # horizontal não está invertida; escala vale: +2
check("roda horizontal: só escala (invert_h desligado)", got() == [(e.EV_REL, e.REL_HWHEEL, 2)])

for _ in range(3): send(e.EV_REL, e.REL_WHEEL, -1); time.sleep(0.05)            # com invert, girar para baixo = WheelUp mapeada (medido no XMBC): clique do meio x3 em 150 ms
ev = got()
check("roda mapeada repetida dentro de 400 ms: só 1 clique do meio", ev == [(e.EV_KEY, e.BTN_MIDDLE, 1), (e.EV_KEY, e.BTN_MIDDLE, 0)], ev)
time.sleep(0.5); send(e.EV_REL, e.REL_WHEEL, -1)
ev = got()
check("depois dos 400 ms a roda mapeada volta a valer", ev == [(e.EV_KEY, e.BTN_MIDDLE, 1), (e.EV_KEY, e.BTN_MIDDLE, 0)], ev)

send(e.EV_KEY, e.BTN_LEFT, 1); send(e.EV_KEY, e.BTN_LEFT, 0)
ev = got()
check("botões trocados: esquerdo sai como direito (aperta e solta)", ev == [(e.EV_KEY, e.BTN_RIGHT, 1), (e.EV_KEY, e.BTN_RIGHT, 0)], ev)
send(e.EV_KEY, e.BTN_RIGHT, 1); send(e.EV_KEY, e.BTN_RIGHT, 0)
ev = got()
check("... e o direito sai como esquerdo", ev == [(e.EV_KEY, e.BTN_LEFT, 1), (e.EV_KEY, e.BTN_LEFT, 0)], ev)

send(e.EV_REL, e.REL_X, 10)                                                     # mouse_speed 6 = 0,5 na curva do Windows
ev = got()
check("velocidade do mouse 6 (x0,5): movimento 10 sai 5", ev == [(e.EV_REL, e.REL_X, 5)], ev)

check("comando ao ativar o perfil rodou (arquivo criado)", os.path.exists(MARK))
d.terminate(); d.wait()
sys.exit(0 if all(r) else 1)
