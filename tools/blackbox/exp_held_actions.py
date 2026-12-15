"""Experimento 6: ações que não são teclas dentro do Button Held. X1 e X2 recebem Held com Press1=Press2=Press3=ação A (X1) / B (X2).
Trial "tap": solta aos 700 ms (entre passos). Trial "última": segura 2600 ms (a última ação começa aos ~1510 e a janela de espera segue até soltar).
Mostra os eventos que o XMBC injetou (mouse/teclado), com o tempo relativo ao aperto."""
import os, re, shutil, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import probe
from exp_keymodes import CFG, ORIG, xmbc_start, xmbc_stop
from exp_held import MTS, wait

NOMES = {0: "Left Click", 1: "Right Click", 5: "Middle Click", 119: "Click Button 4", 120: "Click Button 5", 42: "Wheel Up", 43: "Wheel Down",
         65: "Tilt Left", 66: "Tilt Right", 10: "Double Click", 49: "Sticky Left", 64: "Double Click Drag", 6: "Disable", 67: "Scroll Window Up", 50: "Sticky Right"}

def press(i, act):
    return ('<Press%d action="%d" keys="" keyaction="0" keyrepeat="0" active="false" blockmouse="true" blockmouseactive="false" randomisedelay="false" app="" desc="">%s</Press%d>'
            % (i, act, MTS, i))

def held(tag, act, rel=True):
    p = press(0, 40) + "".join(press(i, act) for i in (1, 2, 3))
    return ('<%s action="133" keys="" keyaction="2" keyrepeat="34" active="true" blockmouse="true" randomisedelay="false" app="" desc="">'
            '<timedclicks Description="" ReleaseOnUp="%s" AbortOnMove="false" AbortOnMove2="false" AbortPixels="5" Time0="0" Enable0="true" '
            'Time1="500" Enable1="true" Time2="1000" Enable2="true" Time3="1500" Enable3="true">%s</timedclicks>%s</%s>' % (tag, str(rel).lower(), p, MTS, tag))

def make_cfg(a, b, rel=True):
    t = open(ORIG, encoding="utf-8-sig", newline="").read()
    i = t.find("<Application "); j = t.find("</Application>") + len("</Application>")
    blk = re.sub(r'(<Application Name=")[^"]*(" Description=")[^"]*', r'\1python.exe\2probe', t[i:j], count=1)
    for tag in ("Left", "Right", "Middle", "XLeft", "XRight", "WheelUp", "WheelDown", "TiltLeft", "TiltRight"):
        blk = re.sub(r'<%s action="\d+" keys="[^"]*" keyaction="\d+" keyrepeat="\d+" active="\w+"' % tag, '<%s action="40" keys="" keyaction="2" keyrepeat="34" active="true"' % tag, blk)
    blk = re.sub(r'<XLeft action="40"[^>]*/>', lambda m: held("XLeft", a, rel), blk, count=1)
    blk = re.sub(r'<XRight action="40"[^>]*/>', lambda m: held("XRight", b, rel), blk, count=1)
    return t[:j] + "\r\n\t\t" + blk + t[j:]

def trial(r, n, ms, nome):
    probe.LOG.append((round((time.perf_counter() - probe.T0) * 1000), "----", nome, ""))
    t0 = probe.LOG[-1][0]
    probe.xbtn(n, True); wait(r, ms / 1000); probe.xbtn(n, False); wait(r, 0.6)
    ev = [e for e in probe.LOG if e[0] >= t0 and e[1] != "----" and not (e[1] == "send")]
    print("   %s:" % nome)
    for e in ev:
        if e[3] == "ours": continue
        print("      %5d ms  %-5s %-12s %s" % (e[0] - t0, e[1], e[2], e[3]))
    if not [e for e in ev if e[3] != "ours"]: print("      (nada)")

def rodar(a, b, rel=True):
    print("\n##### X1=%s (%d)   X2=%s (%d)   wait_release=%s" % (NOMES[a], a, NOMES[b], b, rel))
    open(CFG, "w", encoding="utf-8-sig", newline="").write(make_cfg(a, b, rel))
    xmbc_start(); r = probe.window(); wait(r, 1.0)
    probe.click(1, 0.1); wait(r, 1.5)
    for n, act in ((1, a), (2, b)):
        trial(r, n, 700, "%s: solta aos 700 ms (tap entre passos)" % NOMES[act])
        trial(r, n, 2600, "%s: segura 2600 ms (última ação)" % NOMES[act])
    r.destroy(); xmbc_stop()

if __name__ == "__main__":
    pares = [(0, 1), (5, 119), (120, 42), (43, 65), (10, 49), (64, 6), (67, 50)]
    sel = sys.argv[1:]
    probe.start()
    try:
        for k, (a, b) in enumerate(pares):
            if sel and str(k) not in sel: continue
            rodar(a, b)
    finally:
        xmbc_stop(); shutil.copyfile(ORIG, CFG)
        print("\nconfig restaurada:", open(CFG, "rb").read() == open(ORIG, "rb").read())
