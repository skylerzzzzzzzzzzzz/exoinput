#!/usr/bin/env python3
"""E2E profile_by = cursor|focus no Hyprland: duas janelas (classes xa e xb), foco em xb, cursor sobre xa.
Perfil xa: X2 vira clique direito; Default: X2 desativado. Com cursor => perfil xa (clique); com focus => perfil Default (nada).
Uso (na sessão Hyprland): python3 e2e_cursor.py <exoinput-bin>"""
import json, subprocess, sys, time, tempfile, select
from evdev import UInput, InputDevice, ecodes as e, list_devices

def hc(*a): return subprocess.run(["hyprctl", *a], capture_output=True, text=True).stdout
def clients(): return {c["class"]: c for c in json.loads(hc("clients", "-j"))}
def move(x, y): hc("dispatch", "hl.dsp.cursor.move({ x = %d, y = %d })" % (x, y))
def center(c): return c["at"][0] + c["size"][0] // 2, c["at"][1] + c["size"][1] // 2

subprocess.run(["pkill", "-f", "kitty|exoinput-gui"])
time.sleep(1)
for cls in ("xa", "xb"):
    subprocess.Popen(["kitty", "--class", cls], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(2.5)
cl = clients(); assert "xa" in cl and "xb" in cl, "janelas não abriram: %s" % list(cl)
hc("dispatch", "hl.dsp.focus({ window = 'class:xb' })"); time.sleep(0.5)
print("foco:", json.loads(hc("activewindow", "-j"))["class"])

def trial(mode):
    open(f := tempfile.mktemp(suffix=".toml"), "w").write(f"""profile_by = "{mode}"
[default]
name = "Default"
[[default.layers]]
X2 = "Disabled"
[[profiles]]
name = "xa"
matcher = {{ class = "xa" }}
[[profiles.layers]]
X2 = {{ Click = "Right" }}
""")
    d = subprocess.Popen([sys.argv[1], f], stderr=subprocess.DEVNULL); time.sleep(2)
    out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")
    fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y]}, name="fake test mouse"); time.sleep(3.5)
    res = {}
    for alvo in ("xa", "xb"):
        move(*center(clients()[alvo])); time.sleep(0.6)
        fake.write(e.EV_KEY, e.BTN_EXTRA, 1); fake.syn(); fake.write(e.EV_KEY, e.BTN_EXTRA, 0); fake.syn()
        got = []
        while select.select([out.fd], [], [], 0.5)[0]:
            got += [(ev.code, ev.value) for ev in out.read() if ev.type == e.EV_KEY]
        res[alvo] = got
    fake.close(); d.terminate(); time.sleep(1)
    return res

right = [(e.BTN_RIGHT, 1), (e.BTN_RIGHT, 0)]
cur, foc = trial("cursor"), trial("focus")
ok = [cur["xa"] == right, cur["xb"] == [], foc["xa"] == [], foc["xb"] == []]
for n, o, r in zip(("cursor: sobre xa => perfil xa", "cursor: sobre xb => Default", "focus: cursor em xa, foco em xb => Default", "focus: foco xb => Default"), ok, (cur["xa"], cur["xb"], foc["xa"], foc["xb"])):
    print("PASS" if o else "FAIL", n, "" if o else r)
sys.exit(0 if all(ok) else 1)
