"""Experimento 4: fronteira de tempo do Button Held. Varre a duração do aperto perto de 500/1000/1500 ms (3 repetições) e
mostra qual tecla saiu e se a tecla DESCEU antes de soltar o botão (= ação começou por tempo) ou depois (= tap ao soltar)."""
import os, shutil, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import probe
from exp_keymodes import CFG, ORIG, xmbc_start, xmbc_stop
from exp_held import make_cfg, held_xml, wait

def spin_sleep(ms):
    end = time.perf_counter() + ms / 1000
    while (left := end - time.perf_counter()) > 0:
        if left > 0.004: time.sleep(left - 0.003)

def trial(r, ms):
    probe.LOG.append((round((time.perf_counter() - probe.T0) * 1000), "----", "", ""))
    t0 = probe.LOG[-1][0]
    probe.xbtn(1, True); spin_sleep(ms); probe.xbtn(1, False)
    wait(r, 0.35)
    ev = [e for e in probe.LOG if e[0] >= t0 and e[1] != "----"]
    up = next(e[0] for e in ev if e[1] == "send" and "up" in e[2])
    keys = [(e[0], e[2]) for e in ev if e[1] == "key" and "down" in e[2]]
    if not keys: return "?", None
    k = {"vk4E": "n", "vk41": "a", "vk42": "b", "vk43": "c"}.get(keys[0][1].split()[0], keys[0][1])
    return k, ("começou ANTES de soltar (+%d ms)" % (keys[0][0] - t0) if keys[0][0] < up else "ao soltar")

if __name__ == "__main__":
    probe.start()
    try:
        open(CFG, "w", encoding="utf-8-sig", newline="").write(make_cfg(held_xml()))
        xmbc_start(); r = probe.window(); wait(r, 1.0)
        trial(r, 100); wait(r, 1.0)
        for centro in (500, 1000, 1500):
            print("== perto de %d ms" % centro)
            for ms in range(centro - 40, centro + 41, 5):
                res = [trial(r, ms) for _ in range(3)]
                print("  %4d ms -> %s" % (ms, " | ".join("%s %s" % x for x in res)))
        r.destroy(); xmbc_stop()
    finally:
        xmbc_stop(); shutil.copyfile(ORIG, CFG)
        print("config restaurada:", open(CFG, "rb").read() == open(ORIG, "rb").read())
