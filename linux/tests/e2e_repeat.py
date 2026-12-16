#!/usr/bin/env python3
"""E2E da robustez: repeat para quando outro botão aperta (#816/#822), sem repetições extras em cliques rápidos (#814),
debounce de cliques, e estresse de eventos com repeat ativo (ordem dos locks/deadlock, #820).
Uso: python3 e2e_repeat.py <exoinput-bin>"""
import subprocess, sys, time, tempfile, select, threading
from evdev import UInput, InputDevice, ecodes as e, list_devices

CFG = """[default]
name = "Default"
[[default.layers]]
X1 = { Keys = { keys = "a", timing = "Repeat" } }
X2 = { Scroll = { dx = 0, dy = 1 } }
Left = { Click = "Right" }
"""
CFG_DEBOUNCE = """[default]
name = "Default"
[default.opts]
debounce_ms = 80
[[default.layers]]
Left = { Click = "Right" }
"""
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_MIDDLE, e.BTN_SIDE, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL]}, name="fake test mouse")
time.sleep(0.5)

def run(cfg, scenarios):
    open(f := tempfile.mktemp(suffix=".toml"), "w").write(cfg)
    d = subprocess.Popen([sys.argv[1], f], stderr=subprocess.DEVNULL); time.sleep(3.5)
    out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")
    res = {}
    for nome, fn, tail in scenarios:
        while select.select([out.fd], [], [], 0.05)[0]: out.read()
        t0 = time.time(); fn(); time.sleep(tail)
        ev = []
        while select.select([out.fd], [], [], 0.05)[0]:
            ev += [(round((x.timestamp() - t0) * 1000), x.type, x.code, x.value) for x in out.read() if x.type in (e.EV_KEY, e.EV_REL) and x.code in (e.BTN_LEFT, e.BTN_RIGHT, e.BTN_MIDDLE, e.REL_WHEEL, e.KEY_A)]
        res[nome] = ev
    alive = d.poll() is None
    d.terminate(); time.sleep(0.5)
    if d.poll() is None: d.kill()
    return res, alive

def btn(b, v): fake.write(e.EV_KEY, b, v); fake.syn()
def click(b): btn(b, 1); time.sleep(0.012); btn(b, 0); fake.syn()
def a_events(evs, after=None): return [x for x in evs if x[2] == e.KEY_A and (after is None or x[0] > after)]

r = []
def check(nome, cond, ev=""): r.append(bool(cond)); print("PASS" if cond else "FAIL", nome, "" if cond else ev)

# 1) repeat de tecla e de rolagem param quando outro botão é apertado
def sc_repeat():
    btn(e.BTN_SIDE, 1); time.sleep(0.25)
    btn(e.BTN_LEFT, 1); time.sleep(0.12); btn(e.BTN_LEFT, 0); time.sleep(0.12)
    btn(e.BTN_SIDE, 0)
def sc_scroll():
    btn(e.BTN_EXTRA, 1); time.sleep(0.2)
    btn(e.BTN_LEFT, 1); time.sleep(0.12); btn(e.BTN_LEFT, 0); time.sleep(0.12)
    btn(e.BTN_EXTRA, 0)
def sc_fast():
    for _ in range(6):
        btn(e.BTN_SIDE, 1); time.sleep(0.03); btn(e.BTN_SIDE, 0); time.sleep(0.02)
    time.sleep(0.3)
def sc_stress():
    btn(e.BTN_SIDE, 1)  # repeat de tecla ativo
    threads = []
    def hammer(b, n):
        for _ in range(n):
            btn(b, 1); time.sleep(0.002); btn(b, 0); time.sleep(0.002)
    threads.append(threading.Thread(target=hammer, args=(e.BTN_LEFT, 180)))
    threads.append(threading.Thread(target=hammer, args=(e.BTN_MIDDLE, 180)))
    threads.append(threading.Thread(target=hammer, args=(e.BTN_EXTRA, 120)))
    for t in threads: t.start()
    for t in threads: t.join()
    btn(e.BTN_SIDE, 0); time.sleep(0.15)
    btn(e.BTN_LEFT, 1); time.sleep(0.02); btn(e.BTN_LEFT, 0)

m, alive = run(CFG, [("repeat", sc_repeat, 0.05), ("scroll", sc_scroll, 0.05), ("fast", sc_fast, 0.0), ("stress", sc_stress, 0.3)])

rp = m["repeat"]
t_other = next((t for t, tt, c, v in rp if c == e.BTN_RIGHT and v == 1), None)
check("repeat de tecla: repetia antes ('a' >= 2) e para ao apertar outro botão (sem 'a' 80 ms depois)", t_other is not None and len([x for x in a_events(rp) if x[0] < t_other and x[3] == 1]) >= 2 and not a_events(rp, t_other + 80), rp)
check("repeat de tecla: o outro botão (Left = Click Right) dispara normal", t_other is not None and any(c == e.BTN_RIGHT and v == 0 for _, _, c, v in rp), rp)

sc = m["scroll"]
t_other2 = next((t for t, tt, c, v in sc if c == e.BTN_RIGHT and v == 1), None)
wheel = [x for x in sc if x[2] == e.REL_WHEEL]
check("repeat de rolagem: rolava antes (>= 3) e para ao apertar outro botão (sem roda 80 ms depois)", t_other2 is not None and len([x for x in wheel if x[0] < t_other2]) >= 3 and not [x for x in wheel if x[0] > t_other2 + 80], sc)

fa = m["fast"]
downs = [x for x in fa if x[2] == e.KEY_A and x[3] == 1]
last_release = max((x[0] for x in fa if x[2] == e.BTN_RIGHT), default=0)
check("cliques rápidos no botão Repeat: no máximo 1 repetição por clique, sem repetição atrasada (150 ms de silêncio)", 1 <= len(downs) <= 6 and (not a_events(fa, downs[-1][0] + 150)), fa)

st = m["stress"]
final = [x for x in st if x[2] == e.BTN_RIGHT and x[3] == 1]
check("estresse (repeat + 480 cliques simultâneos): daemon vivo e clique final processado", alive and len(final) >= 1, (alive, len(final)))
check("daemon não travou no estresse", alive, "daemon morreu")

# 2) debounce
def sc_bounce():
    btn(e.BTN_LEFT, 1); time.sleep(0.01); btn(e.BTN_LEFT, 0); time.sleep(0.012)
    btn(e.BTN_LEFT, 1); time.sleep(0.01); btn(e.BTN_LEFT, 0); time.sleep(0.25)
    btn(e.BTN_LEFT, 1); time.sleep(0.01); btn(e.BTN_LEFT, 0); time.sleep(0.2)  # > 80 ms: vale
    btn(e.BTN_LEFT, 1); btn(e.BTN_LEFT, 1); time.sleep(0.01); btn(e.BTN_LEFT, 0); time.sleep(0.1)  # down duplicado: conta 1
db, alive2 = run(CFG_DEBOUNCE, [("bounce", sc_bounce, 0.1)])
dn = [(t, v) for t, _, c, v in db["bounce"] if c == e.BTN_RIGHT]
downs_r = [t for t, v in dn if v == 1]; ups_r = [t for t, v in dn if v == 0]
check("debounce 80 ms: clique com quique (2º down em 22 ms) vira 1 clique só", len(downs_r) == 3 and len(ups_r) == 3, dn)
check("debounce: clique duplicado com o botão preso não duplica a ação e solta certo", alive2 and len(downs_r) == 3 and len(ups_r) == 3, dn)

sys.exit(0 if all(r) else 1)
