"""Experimento 3: Button Held (ações por tempo). X1 com normal=n, 500ms=a, 1000ms=b, 1500ms=c, todas no modo During (keyaction=2),
para ver quando cada tecla desce e sobe. Perfil de teste só para python.exe; a config do usuário é restaurada no final."""
import os, re, shutil, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import probe
from exp_keymodes import CFG, ORIG, xmbc_start, xmbc_stop

MTS = ('<mts Lock="0" Sticky="false" StickyBlock="false" Block="true" InvV="false" InvH="false" SensitivityX="5" SensitivityY="5" NoMovementAction="6" keys="" keyaction="0" keyrepeat="0" active="true" blockmouse="true" blockmouseactive="false" randomisedelay="false" app="" />')

def press(i, key):
    return ('<Press%d action="28" keys="%s" keyaction="2" keyrepeat="100" active="false" blockmouse="true" blockmouseactive="false" randomisedelay="false" app="" desc="">%s</Press%d>'
            % (i, key, MTS, i))

def held_xml(rel=True, ab1=False, ab2=False, en=(True, True, True), times=(500, 1000, 1500)):
    p = "".join(press(i, k) for i, k in enumerate("nabc"))
    t = "".join('Time%d="%d" Enable%d="%s" ' % (i + 1, tm, i + 1, str(e).lower()) for i, (tm, e) in enumerate(zip(times, en)))
    return ('<XLeft action="133" keys="" keyaction="2" keyrepeat="34" active="true" blockmouse="true" randomisedelay="false" app="" desc="">'
            '<timedclicks Description="" ReleaseOnUp="%s" AbortOnMove="%s" AbortOnMove2="%s" AbortPixels="5" Time0="0" Enable0="true" %s>%s</timedclicks>%s</XLeft>'
            % (str(rel).lower(), str(ab1).lower(), str(ab2).lower(), t, p, MTS))

def make_cfg(xml):
    t = open(ORIG, encoding="utf-8-sig", newline="").read()
    a = t.find("<Application "); b = t.find("</Application>") + len("</Application>")
    blk = re.sub(r'(<Application Name=")[^"]*(" Description=")[^"]*', r'\1python.exe\2probe', t[a:b], count=1)
    for tag in ("Left", "Right", "Middle", "XLeft", "XRight", "WheelUp", "WheelDown", "TiltLeft", "TiltRight"):
        blk = re.sub(r'<%s action="\d+" keys="[^"]*" keyaction="\d+" keyrepeat="\d+" active="\w+"' % tag,
                     '<%s action="40" keys="" keyaction="2" keyrepeat="34" active="true"' % tag, blk)
    blk = re.sub(r'<XLeft action="40"[^>]*/>', lambda m: xml, blk, count=1)
    return t[:b] + "\r\n\t\t" + blk + t[b:]

def wait(r, s):
    end = time.time() + s
    while time.time() < end: r.update(); time.sleep(0.01)

def scenario(r, nome, fn):
    probe.LOG.append((round((time.perf_counter() - probe.T0) * 1000), "----", nome, ""))
    t0 = probe.LOG[-1][0]
    fn(); wait(r, 1.0)
    print(nome)
    for e in probe.LOG:
        if e[0] >= t0 and e[1] != "----": print("   %5d ms  %-5s %-10s %s" % (e[0] - t0, e[1], e[2], e[3]))

def hold(ms, mv=None, mv_at=None):
    def f():
        probe.xbtn(1, True); t = time.time()
        if mv is not None:
            time.sleep(mv_at / 1000); probe.move(mv); time.sleep(max(0, ms - mv_at) / 1000)
        else: time.sleep(ms / 1000)
        probe.xbtn(1, False)
    return f

BASE = [("H100", hold(100)), ("H300", hold(300)), ("H700", hold(700)), ("H1200", hold(1200)), ("H1800", hold(1800))]
MOVES = [("H1000 mover 20px aos 200ms", hold(1000, 20, 200)), ("H1800 mover 20px aos 700ms", hold(1800, 20, 700)),
         ("H1800 mover 20px aos 1700ms", hold(1800, 20, 1700))]
VARIANTES = [
    ("A: padrão (wait release=sim, aborts=não)", dict(), BASE + MOVES),
    ("B: wait release=NÃO", dict(rel=False), [BASE[2], BASE[4]]),
    ("C: abort -> clique normal", dict(ab1=True), MOVES),
    ("D: abort -> última held", dict(ab2=True), MOVES),
    ("E: 500 ligado, 1000 DESLIGADO, 1500 ligado", dict(en=(True, False, True)), [BASE[2], BASE[3], BASE[4]]),
]

if __name__ == "__main__":
    only = sys.argv[1] if len(sys.argv) > 1 else None
    probe.start()
    try:
        for titulo, kw, sc in VARIANTES:
            if only and not titulo.startswith(only): continue
            print("\n===== " + titulo)
            open(CFG, "w", encoding="utf-8-sig", newline="").write(make_cfg(held_xml(**kw)))
            xmbc_start(); r = probe.window(); wait(r, 1.0)
            hold(100)(); wait(r, 1.5)  # aquecimento: o perfil demora um instante para ativar
            for nome, fn in sc: scenario(r, nome, fn)
            r.destroy(); xmbc_stop()
    finally:
        xmbc_stop(); shutil.copyfile(ORIG, CFG)
        print("\nconfig restaurada:", open(CFG, "rb").read() == open(ORIG, "rb").read())
