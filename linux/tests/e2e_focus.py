#!/usr/bin/env python3
"""E2E de perfil por janela: com o app 'nautilus' em foco, X2 vira clique direito; fora dele, X2 é desativado.
Requer sessão gráfica com a janela em foco (env XDG_RUNTIME_DIR/WAYLAND_DISPLAY). Uso: python3 e2e_focus.py <exoinput-bin>"""
import os, subprocess, sys, time, tempfile, select
APP = os.environ.get("XMBC_APP", "nautilus")  # classe da janela e nome do processo a matar
from evdev import UInput, InputDevice, ecodes as e, list_devices

CFG = """
[default]
name = "Default"
[[default.layers]]
X2 = "Disabled"
[[profiles]]
name = "Editor"
matcher = { class = "APP" }
[[profiles.layers]]
X2 = { Click = "Right" }
""".replace("APP", APP)
open(f := tempfile.mktemp(suffix=".toml"), "w").write(CFG)
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y]}, name="fake test mouse")
time.sleep(0.5)
d = subprocess.Popen([sys.argv[1], f])
time.sleep(2)
out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")

def x2():
    fake.write(e.EV_KEY, e.BTN_EXTRA, 1); fake.syn(); fake.write(e.EV_KEY, e.BTN_EXTRA, 0); fake.syn()
    got = []
    while select.select([out.fd], [], [], 0.5)[0]:
        got += [(ev.code, ev.value) for ev in out.read() if ev.type == e.EV_KEY]
    return got

a = x2()
print("PASS" if a == [(e.BTN_RIGHT, 1), (e.BTN_RIGHT, 0)] else "FAIL", "editor em foco ->", a)
subprocess.run(["pkill", APP]); time.sleep(1.5)
b = x2()
print("PASS" if b == [] else "FAIL", "sem editor ->", b)
d.terminate()
sys.exit(0 if a and not b else 1)
