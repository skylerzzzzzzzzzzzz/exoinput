#!/usr/bin/env python3
"""Entrega real: o daemon mapeia X1 -> tecla 'a' e X2 -> clique do meio; um app Wayland de verdade (kitty em modo raw) deve RECEBER a tecla.
Prova que a tecla que sai pelo dispositivo virtual único chega num cliente, não só no uinput. Uso: python3 e2e_delivery.py <exoinput-bin>
Requer sessão Wayland (WAYLAND_DISPLAY, XDG_RUNTIME_DIR) e kitty."""
import os, subprocess, sys, tempfile, time
from evdev import UInput, ecodes as e
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

OUT = "/tmp/exoinput-delivery.txt"
if os.path.exists(OUT): os.remove(OUT)
cfg = tempfile.mktemp(suffix=".toml")
open(cfg, "w").write('[default]\nname = "Default"\n[[default.layers]]\nX1 = { Keys = { keys = "a" } }\n')
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_SIDE, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y]}, name="fake test mouse")
term = subprocess.Popen(["kitty", "--title", "exoinput-delivery", "sh", "-c", "stty raw -echo; head -c1 > %s" % OUT], stderr=subprocess.DEVNULL)
d = subprocess.Popen([sys.argv[1], cfg], stderr=subprocess.DEVNULL)
time.sleep(5)  # kitty abrir e ganhar foco; daemon pegar o mouse falso
fake.write(e.EV_KEY, e.BTN_SIDE, 1); fake.syn(); time.sleep(0.05); fake.write(e.EV_KEY, e.BTN_SIDE, 0); fake.syn()
time.sleep(1.5)
got = open(OUT).read() if os.path.exists(OUT) else None
for p in (d, term): p.terminate()
ok = got == "a"
print("PASS" if ok else "FAIL", "tecla simulada chegou no app Wayland:", repr(got))
sys.exit(0 if ok else 1)
