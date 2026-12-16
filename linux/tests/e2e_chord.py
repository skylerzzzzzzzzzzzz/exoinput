#!/usr/bin/env python3
"""E2E do Chording no daemon, com os mesmos cenários medidos no XMBC 2.20.5 (docs/xmbc-observed-behaviour.md).
X1 = botão do chord; X2 dentro do chord = tecla a; "Default (No Chord)" = tecla b. Uso: python3 e2e_chord.py <exoinput-bin>"""
import subprocess, sys, time, tempfile, select
from evdev import UInput, InputDevice, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

CFG = """[default]
name = "Default"
[[default.layers]]
X1 = {{ Chord = {{ block = {block}, unblock_after_ms = {after}, unblock_on_move = {move}, default = {{ Keys = {{ keys = "b" }} }}, map = {{ X2 = {{ Keys = {{ keys = "a" }} }} }} }} }}
"""
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_SIDE, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y]}, name="fake test mouse")
time.sleep(0.5)

def run(block, after, move, scenarios):
    open(f := tempfile.mktemp(suffix=".toml"), "w").write(CFG.format(block=str(block).lower(), after=after, move=str(move).lower()))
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
def click(b, hold=0.05): btn(b, 1); time.sleep(hold); btn(b, 0)

def T1(): click(e.BTN_SIDE, 0.1)
def T2(): btn(e.BTN_SIDE, 1); time.sleep(0.2); click(e.BTN_EXTRA); time.sleep(0.2); btn(e.BTN_SIDE, 0)
def T3(): btn(e.BTN_SIDE, 1); time.sleep(1.3); btn(e.BTN_SIDE, 0)
def T4(): btn(e.BTN_SIDE, 1); time.sleep(0.1); mv(20); time.sleep(0.3); click(e.BTN_EXTRA); time.sleep(0.2); btn(e.BTN_SIDE, 0)

def T5(): btn(e.BTN_SIDE, 1); time.sleep(0.1); mv(3); time.sleep(0.05); mv(2); time.sleep(0.4); btn(e.BTN_SIDE, 0)   # 5 px: não passa do limite
def T6(): btn(e.BTN_SIDE, 1); time.sleep(0.1); mv(3); time.sleep(0.05); mv(3); time.sleep(0.4); btn(e.BTN_SIDE, 0)   # 6 px: passa
def T7(): btn(e.BTN_SIDE, 1); time.sleep(0.1)                                                                         # vai-e-volta: deslocamento 0
def T8():
    btn(e.BTN_SIDE, 1); time.sleep(0.1)
    for _ in range(10): mv(4); mv(-4)
    time.sleep(0.3); btn(e.BTN_SIDE, 0)

S = [("T5", T5), ("T6", T6), ("T8", T8), ("T1", T1), ("T2", T2), ("T3", T3), ("T4", T4)]
A, B = e.KEY_A, e.KEY_B
r = []
def check(nome, cond, ev): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else ev)
codes = lambda ev: [(c, v) for _, c, v in ev]

pad = run(True, 750, True, S)
check("mover 5 px (limite 5): não solta; b só ao soltar (~550ms)", codes(pad["T5"]) == [(B, 1), (B, 0)] and pad["T5"][0][0] >= 500, pad["T5"])
check("mover 6 px: b na hora (<250ms), medido no XMBC: dispara em 6", codes(pad["T6"]) == [(B, 1), (B, 0)] and pad["T6"][0][0] < 250, pad["T6"])
check("vai-e-volta (caminho 80, deslocamento 0): não solta; b só ao soltar", codes(pad["T8"]) == [(B, 1), (B, 0)] and pad["T8"][0][0] >= 380, pad["T8"])
check("padrão T1: X1 sozinho => b só ao SOLTAR (>=100ms)", codes(pad["T1"]) == [(B, 1), (B, 0)] and pad["T1"][0][0] >= 95, pad["T1"])
check("padrão T2: chord => a ao pressionar X2; nada ao soltar X1", codes(pad["T2"]) == [(A, 1), (A, 0)] and 190 <= pad["T2"][0][0] <= 260, pad["T2"])
check("padrão T3: segurado => b aos ~750ms, uma vez, nada ao soltar", codes(pad["T3"]) == [(B, 1), (B, 0)] and 720 <= pad["T3"][0][0] <= 860, pad["T3"])
t4 = pad["T4"]
check("padrão T4: mover => b na hora; X2 seguinte passa normal (sem a)", [c for _, c, v in t4 if v == 1][:2] == [B, e.BTN_EXTRA] and A not in [c for _, c, _ in t4] and t4[0][0] < 160, t4)

nb = run(False, 750, True, S)
check("sem block T1/T3: b ao pressionar (imediato)", nb["T3"][0][1:] == (B, 1) and nb["T3"][0][0] < 100 and len([1 for _, c, _ in nb["T3"] if c == B]) == 2, nb["T3"])
check("sem block T4: chord segue valendo depois de mover (a presente)", A in [c for _, c, _ in nb["T4"]], nb["T4"])

off = run(True, 0, False, S)
check("opções off T3: segurar 1300ms => b só ao soltar (~1300ms)", codes(off["T3"]) == [(B, 1), (B, 0)] and off["T3"][0][0] >= 1250, off["T3"])
check("opções off T4: mover não solta; só o chord (a) sai", codes(off["T4"]) == [(A, 1), (A, 0)], off["T4"])
sys.exit(0 if all(r) else 1)
