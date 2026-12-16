#!/usr/bin/env python3
"""E2E do "Aplicar": o daemon recarrega o config.toml quando o arquivo muda, avisa no socket (R ok / R err),
e um arquivo inválido não derruba nem troca a config em uso. Uso: python3 -u e2e_reload.py <exoinput-bin>"""
import os, select, socket, subprocess, sys, tempfile, time
from evdev import UInput, InputDevice, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

def cfg(btn):
    return f'[default]\nname = "Default"\n[[default.layers]]\nX1 = {{ Click = "{btn}" }}\n'
path, sock_path = tempfile.mktemp(suffix=".toml"), tempfile.mktemp(suffix=".sock")
open(path, "w").write(cfg("Right"))
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_SIDE, e.BTN_MIDDLE], e.EV_REL: [e.REL_X, e.REL_Y]}, name="fake reload mouse"); time.sleep(0.5)
d = subprocess.Popen([sys.argv[1], path], stderr=subprocess.DEVNULL, env=dict(os.environ, EXOINPUT_SOCK=sock_path)); time.sleep(3.5)
out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")
live = socket.socket(socket.AF_UNIX); live.connect(sock_path); live.settimeout(0.2)

def drain(t=0.3):
    ev, end = [], time.time() + t
    while time.time() < end:
        if select.select([out.fd], [], [], 0.05)[0]: ev += [(x.code, x.value) for x in out.read() if x.type == e.EV_KEY]
    return ev
def lines(t=2.0):
    got, end = b"", time.time() + t
    while time.time() < end:
        try: got += live.recv(4096)
        except Exception: pass
        if b"\nR " in b"\n" + got: break
    return [l for l in got.decode().split("\n") if l.startswith("R ")]
def click(): fake.write(e.EV_KEY, e.BTN_SIDE, 1); fake.syn(); fake.write(e.EV_KEY, e.BTN_SIDE, 0); fake.syn()
def replace(text):                                   # como a GUI: grava num temporário e renomeia
    open(path + ".tmp", "w").write(text); os.replace(path + ".tmp", path)

r = []
def check(nome, cond, extra=""): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else extra)

drain(); click()
check("antes: X1 vira clique direito", [c for c, v in drain() if v == 1] == [e.BTN_RIGHT])
time.sleep(1.1); replace(cfg("Middle"))
check("arquivo novo: daemon avisa R ok", lines() == ["R ok"])
click()
check("depois: X1 vira clique do meio (sem reiniciar)", [c for c, v in drain() if v == 1] == [e.BTN_MIDDLE])
time.sleep(1.1); replace('[default]\nname = "Default"\n[[default.layers]]\nX1 = { Click = ')   # TOML quebrado
check("arquivo inválido: daemon avisa R err", lines() == ["R err"])
click()
check("inválido: continua valendo a config anterior (meio)", [c for c, v in drain() if v == 1] == [e.BTN_MIDDLE])
check("daemon continua vivo", d.poll() is None)
d.terminate(); d.wait()
sys.exit(0 if all(r) else 1)
