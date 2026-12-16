#!/usr/bin/env python3
"""E2E do Scroll Lock: pausa o ExoInput (modo padrão "all"), só os desativados voltam ("disabled"), nada ("off"), solta o que estava preso.
Uso: python3 -u e2e_scrolllock.py <exoinput-bin>"""
import os, select, socket, subprocess, sys, tempfile, time
from evdev import UInput, InputDevice, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

BASE = '[default]\nname = "Default"\n[[default.layers]]\nX1 = { Click = "Right" }\nX2 = "Disabled"\nMiddle = { Keys = { keys = "c", timing = "During" } }\n'
kbd = UInput({e.EV_KEY: [e.KEY_SCROLLLOCK, e.KEY_A]}, name="fake scroll keyboard")
mouse = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT, e.BTN_MIDDLE, e.BTN_SIDE, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL]}, name="fake lock mouse")
time.sleep(0.5)
r = []
def check(nome, cond, extra=""): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else extra)

class D:
    def __init__(s, mode):
        s.cfg = tempfile.mktemp(suffix=".toml"); open(s.cfg, "w").write((f'scroll_lock = "{mode}"\n' if mode else "") + BASE)
        s.sock = tempfile.mktemp(suffix=".sock")
        s.p = subprocess.Popen([sys.argv[1], s.cfg], stderr=subprocess.DEVNULL, env=dict(os.environ, EXOINPUT_SOCK=s.sock)); time.sleep(3.5)
        s.out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")
        s.live = socket.socket(socket.AF_UNIX); s.live.connect(s.sock); s.live.setblocking(False)
        s.got(); s.lines()
    def got(s, t=0.35):
        ev, end = [], time.time() + t
        while time.time() < end:
            if select.select([s.out.fd], [], [], 0.05)[0]: ev += [(x.code, x.value) for x in s.out.read() if x.type == e.EV_KEY]
        return ev
    def lines(s, t=0.3):
        buf, end = b"", time.time() + t
        while time.time() < end:
            if select.select([s.live], [], [], 0.05)[0]: buf += s.live.recv(65536)
        return [l for l in buf.decode().splitlines() if l.startswith("S ")]
    def btn(s, b, v): mouse.write(e.EV_KEY, b, v); mouse.syn()
    def tap(s, b): s.btn(b, 1); s.btn(b, 0); return s.got()
    def lock(s): kbd.write(e.EV_KEY, e.KEY_SCROLLLOCK, 1); kbd.syn(); kbd.write(e.EV_KEY, e.KEY_SCROLLLOCK, 0); kbd.syn(); time.sleep(0.2)
    def stop(s): s.p.terminate(); s.p.wait()
R, M = e.BTN_RIGHT, e.BTN_SIDE

d = D(None)                                   # padrão = "all"
check("sem Scroll Lock: X1 vira clique direito", d.tap(e.BTN_SIDE) == [(R, 1), (R, 0)])
check("sem Scroll Lock: X2 (desativado) não sai", d.tap(e.BTN_EXTRA) == [])
d.lock(); ln = d.lines()
check("Scroll Lock ligado: as telas recebem 'S 1'", ln == ["S 1"], ln)
check("ligado: X1 passa como X1 (ExoInput pausado)", d.tap(e.BTN_SIDE) == [(M, 1), (M, 0)])
check("ligado: X2 passa (nada é desativado)", d.tap(e.BTN_EXTRA) == [(e.BTN_EXTRA, 1), (e.BTN_EXTRA, 0)])
d.lock(); ln = d.lines()
check("desligado de novo: 'S 0'", ln == ["S 0"], ln)
check("desligado: X1 volta a ser clique direito", d.tap(e.BTN_SIDE) == [(R, 1), (R, 0)])
# tecla During segurada quando o Scroll Lock liga: tem de ser solta
d.btn(e.BTN_MIDDLE, 1); ev = d.got(0.2)
check("During: c desce ao apertar", ev == [(e.KEY_C, 1)], ev)
d.lock(); ev = d.got(0.3)
check("Scroll Lock enquanto segura: a tecla c é solta (não fica presa)", (e.KEY_C, 0) in ev, ev)
d.btn(e.BTN_MIDDLE, 0); d.got(0.2); d.lock(); d.got(0.2)
# quem conecta depois já recebe o estado
d.lock(); c2 = socket.socket(socket.AF_UNIX); c2.connect(d.sock); c2.setblocking(False); time.sleep(0.3)
first = c2.recv(4096).decode() if select.select([c2], [], [], 0.5)[0] else ""
check("cliente novo com Scroll Lock ligado recebe 'S 1'", "S 1" in first, first)
d.lock(); check("daemon vivo", d.p.poll() is None); d.stop()

d = D("disabled")
d.lock()
check("modo disabled: X2 (desativado) volta a funcionar", d.tap(e.BTN_EXTRA) == [(e.BTN_EXTRA, 1), (e.BTN_EXTRA, 0)])
check("modo disabled: X1 continua mapeado (clique direito)", d.tap(e.BTN_SIDE) == [(R, 1), (R, 0)])
d.lock(); check("modo disabled, desligado: X2 volta a ser desativado", d.tap(e.BTN_EXTRA) == [])
d.stop()

d = D("off")
d.lock()
check("modo off: X1 continua mapeado", d.tap(e.BTN_SIDE) == [(R, 1), (R, 0)])
check("modo off: X2 continua desativado", d.tap(e.BTN_EXTRA) == [])
d.stop()
leds.ensure_off()   # os apertos de Scroll Lock do teste mexem no LED do teclado de verdade: deixa apagado para o próximo
sys.exit(0 if all(r) else 1)
