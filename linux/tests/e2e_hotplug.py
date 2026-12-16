#!/usr/bin/env python3
"""E2E de hotplug: o daemon sobe SEM mouse, o mouse aparece depois, some e volta; tem de capturar nas duas vezes.
Uso: python3 e2e_hotplug.py <exoinput-bin>   (rodar sem outros mouses físicos além dos virtuais do teste)"""
import subprocess, sys, time, tempfile, select
from evdev import UInput, InputDevice, ecodes as e, list_devices

open(f := tempfile.mktemp(suffix=".toml"), "w").write('[default]\nname = "Default"\n[[default.layers]]\nX2 = { Click = "Right" }\n')
CAPS = {e.EV_KEY: [e.BTN_LEFT, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y]}

d = subprocess.Popen([sys.argv[1], f], stderr=subprocess.DEVNULL)
time.sleep(2)
out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")

def x2_remapped(mouse):
    mouse.write(e.EV_KEY, e.BTN_EXTRA, 1); mouse.syn(); mouse.write(e.EV_KEY, e.BTN_EXTRA, 0); mouse.syn()
    got = []
    while select.select([out.fd], [], [], 0.5)[0]:
        got += [(ev.code, ev.value) for ev in out.read() if ev.type == e.EV_KEY]
    # checagem positiva: só passa se o daemon capturou o mouse (senão nada sai e o teste seria vazio)
    return got == [(e.BTN_RIGHT, 1), (e.BTN_RIGHT, 0)]

r = []
for rodada in ("conectado depois do daemon", "reconectado"):
    m = UInput(CAPS, name="hotplug test mouse")
    time.sleep(3.5)  # intervalo de reenumeração (2s) + folga
    ok = x2_remapped(m)
    print("PASS" if ok else "FAIL", rodada); r.append(ok)
    m.close(); time.sleep(1)
d.terminate()
sys.exit(0 if all(r) else 1)
