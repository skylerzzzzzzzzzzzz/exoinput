#!/usr/bin/env python3
"""E2E do Button Held no daemon, com os mesmos cenários medidos no XMBC 2.20.5 (docs/xmbc-observed-behaviour.md).
X1: normal=n, 500ms=a, 1000ms=b, 1500ms=c, todas "During". Uso: python3 e2e_held.py <exoinput-bin>"""
import subprocess, sys, time, tempfile, select
from evdev import UInput, InputDevice, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

K = lambda k: '{ Keys = { keys = "%s", timing = "During" } }' % k
CFG = """[default]
name = "Default"
[[default.layers]]
X1 = {{ Held = {{ wait_release = {rel}, abort = "{abort}", normal = {n}, steps = [{steps}] }} }}
"""
STEPS = ", ".join("{ ms = %d, action = %s }" % (ms, K(k)) for ms, k in ((500, "a"), (1000, "b"), (1500, "c")))
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_SIDE, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y]}, name="fake test mouse")
time.sleep(0.5)

def run(scenarios, rel=True, abort="Off", steps=STEPS):
    open(f := tempfile.mktemp(suffix=".toml"), "w").write(CFG.format(rel=str(rel).lower(), abort=abort, n=K("n"), steps=steps))
    d = subprocess.Popen([sys.argv[1], f], stderr=subprocess.DEVNULL); time.sleep(3.5)
    out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")
    res = {}
    for nome, fn in scenarios:
        while select.select([out.fd], [], [], 0.05)[0]: out.read()
        t0 = time.time(); fn(); time.sleep(0.7)
        ev = []
        while select.select([out.fd], [], [], 0.05)[0]:
            ev += [(round((x.timestamp() - t0) * 1000), x.code, x.value) for x in out.read() if x.type == e.EV_KEY]
        res[nome] = ev
    d.terminate(); time.sleep(0.5)
    return res

def btn(b, v): fake.write(e.EV_KEY, b, v); fake.syn()
def mv(dx): fake.write(e.EV_REL, e.REL_X, dx); fake.syn()
def hold(ms, mvat=None):
    def f():
        btn(e.BTN_SIDE, 1)
        if mvat is None: time.sleep(ms / 1000)
        else: time.sleep(mvat / 1000); mv(20); time.sleep((ms - mvat) / 1000)
        btn(e.BTN_SIDE, 0)
    return f

N, A, B, C = e.KEY_N, e.KEY_A, e.KEY_B, e.KEY_C
r = []
def check(nome, cond, ev): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else ev)
codes = lambda ev: [(c, v) for _, c, v in ev]
taps = lambda k: [(k, 1), (k, 0)]

edge = run([("490", hold(490)), ("530", hold(530)), ("990", hold(990)), ("1030", hold(1030)), ("1480", hold(1480)), ("1540", hold(1540))])
# a precisão de ±5 ms está nos testes do core; aqui o sleep do Python na VM já soma ~10 ms, então uso margem
check("fronteira: 490 => n; 530 => a; 990 => a; 1030 => b",
      [codes(edge[k])[0][0] for k in ("490", "530", "990", "1030")] == [N, A, A, B], edge)
check("fronteira da última: 1480 ms ainda é b; 1540 ms => c", codes(edge["1480"]) == [(B, 1), (B, 0)] and codes(edge["1540"]) == [(C, 1), (C, 0)], (edge["1480"], edge["1540"]))


base = run([("100", hold(100)), ("300", hold(300)), ("700", hold(700)), ("1200", hold(1200)), ("1800", hold(1800)),
            ("1000m200", hold(900, 200)), ("1800m700", hold(1800, 700)), ("1800m1700", hold(1800, 1700))])
check("curto (100/300 ms) => n ao SOLTAR", all(codes(base[k]) == taps(N) and base[k][0][0] >= int(k) - 10 for k in ("100", "300")), base)
check("700 ms => a ao soltar; 1200 ms => b ao soltar", codes(base["700"]) == taps(A) and codes(base["1200"]) == taps(B) and base["1200"][0][0] >= 1190, (base["700"], base["1200"]))
c = base["1800"]
check("1800 ms => c DESCE aos ~1500 e SOBE ao soltar", codes(c) == [(C, 1), (C, 0)] and 1480 <= c[0][0] <= 1560 and c[1][0] >= 1790, c)
check("sem abort: mexer o mouse não muda nada", codes(base["1000m200"]) == taps(A) and codes(base["1800m700"]) == [(C, 1), (C, 0)] and codes(base["1800m1700"]) == [(C, 1), (C, 0)], base)

nr = run([("1800", hold(1800))], rel=False)["1800"]
check("wait_release=não: c sobe logo depois de descer (antes de soltar)", codes(nr) == [(C, 1), (C, 0)] and nr[1][0] < 1700, nr)

for ab, k in (("Normal", N), ("Last", C)):
    m = run([("m200", hold(1000, 200)), ("m700", hold(1800, 700)), ("m1700", hold(1800, 1700))], abort=ab)
    check("abort=%s: mover aos 200 e 700 ms => %s desce na hora, sobe ao soltar" % (ab, e.KEY[k]),
          all(codes(m[s]) == [(k, 1), (k, 0)] and m[s][0][0] < int(s[1:]) + 120 and m[s][1][0] >= (1000 if s == "m200" else 1800) - 20 for s in ("m200", "m700")), m)
    check("abort=%s: mover depois da última começar => c segue até soltar" % ab, codes(m["m1700"]) == [(C, 1), (C, 0)] and m["m1700"][0][0] < 1560, m["m1700"])

skip = run([("700", hold(700)), ("1200", hold(1200)), ("1800", hold(1800))], steps='{ ms = 500, action = %s }, { ms = 1500, action = %s }' % (K("a"), K("c")))
check("passo de 1000 ms ausente: 1200 ms => a; 1800 => c", codes(skip["1200"]) == taps(A) and codes(skip["1800"]) == [(C, 1), (C, 0)], skip)
sys.exit(0 if all(r) else 1)
