"""Experimento 7: (a) ações de mouse mapeadas DIRETO no botão (sem Held): hold de 1200 ms; (b) Sticky dentro do Held, em ordem isolada."""
import os, re, shutil, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import probe
from exp_keymodes import CFG, ORIG, xmbc_start, xmbc_stop
from exp_held import wait
import exp_held_actions as H

def make_main(a, b):
    t = open(ORIG, encoding="utf-8-sig", newline="").read()
    i = t.find("<Application "); j = t.find("</Application>") + len("</Application>")
    blk = re.sub(r'(<Application Name=")[^"]*(" Description=")[^"]*', r'\1python.exe\2probe', t[i:j], count=1)
    for tag in ("Left", "Right", "Middle", "XLeft", "XRight", "WheelUp", "WheelDown", "TiltLeft", "TiltRight"):
        blk = re.sub(r'<%s action="\d+" keys="[^"]*" keyaction="\d+" keyrepeat="\d+" active="\w+"' % tag, '<%s action="40" keys="" keyaction="2" keyrepeat="34" active="true"' % tag, blk)
    blk = blk.replace('<XLeft action="40"', '<XLeft action="%d"' % a, 1).replace('<XRight action="40"', '<XRight action="%d"' % b, 1)
    return t[:j] + "\r\n\t\t" + blk + t[j:]

def a_diretos(a, b):
    print("\n##### DIRETO  X1=%s (%d)  X2=%s (%d)" % (H.NOMES[a], a, H.NOMES[b], b))
    open(CFG, "w", encoding="utf-8-sig", newline="").write(make_main(a, b))
    xmbc_start(); r = probe.window(); wait(r, 1.0); probe.click(1, 0.1); wait(r, 1.5)
    for n, act in ((1, a), (2, b)):
        H.trial(r, n, 1200, "%s: segura 1200 ms" % H.NOMES[act])
        H.trial(r, n, 100, "%s: toque de 100 ms" % H.NOMES[act])
    r.destroy(); xmbc_stop()

def b_sticky(a, b):
    print("\n##### STICKY dentro do Held  X1=%s (%d)  X2=%s (%d)  (ordem: última, última, tap, tap)" % (H.NOMES[a], a, H.NOMES[b], b))
    open(CFG, "w", encoding="utf-8-sig", newline="").write(H.make_cfg(a, b))
    xmbc_start(); r = probe.window(); wait(r, 1.0); probe.click(1, 0.1); wait(r, 1.5)
    for n, act in ((1, a), (2, b)):
        for k, (ms, nome) in enumerate(((2000, "última"), (2000, "última"), (700, "tap"), (700, "tap")), 1):
            H.trial(r, n, ms, "%s #%d %s (%d ms)" % (H.NOMES[act], k, nome, ms))
        probe.xbtn(n, True); probe.xbtn(n, False)  # nada: só garante nenhum botão preso do lado do XMBC
    r.destroy(); xmbc_stop()

if __name__ == "__main__":
    probe.start()
    try:
        for a, b in ((0, 10), (42, 64), (49, 50)): a_diretos(a, b)
        b_sticky(49, 50)
    finally:
        xmbc_stop(); shutil.copyfile(ORIG, CFG)
        print("\nconfig restaurada:", open(CFG, "rb").read() == open(ORIG, "rb").read())
