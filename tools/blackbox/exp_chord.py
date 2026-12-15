"""Experimento 2: Button Chording. X1 é o botão do chord; X2 dentro do chord manda 'a'; "Default (No Chord)" manda 'b'.
Perfil de teste só para python.exe; a config do usuário é restaurada no final (finally).
Sem 'ours' mouse na saída = o XMBC bloqueou o botão original (o hook dele roda antes do meu)."""
import os, re, shutil, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import probe
from exp_keymodes import CFG, ORIG, xmbc_start, xmbc_stop

def btn(tag, keys, extra=""):
    ka = 0  # método 1: Pressed
    act = 28 if keys else 40
    return ('<%s action="%d" keys="%s" keyaction="%d" keyrepeat="100" active="false" blockmouse="true" blockmouseactive="false" randomisedelay="false" app="" desc="">'
            '<mts Lock="0" Sticky="false" StickyBlock="false" Block="true" InvV="false" InvH="false" SensitivityX="5" SensitivityY="5" NoMovementAction="6" keys="" keyaction="0" keyrepeat="0" active="true" blockmouse="true" blockmouseactive="false" randomisedelay="false" app="" />'
            '</%s>') % (tag, act, keys, ka, tag)

def chord_xml(block=True, after=True, delay=750, move=True):
    kids = "".join(btn(t, k) for t, k in (("Left", ""), ("Right", ""), ("Middle", ""), ("XLeft", "b"), ("XRight", "a"),
                                          ("TiltLeft", ""), ("TiltRight", ""), ("WheelUp", ""), ("WheelDown", "")))
    return ('<XLeft action="128" keys="" keyaction="2" keyrepeat="34" active="true" blockmouse="true" blockmouseactive="false" randomisedelay="false" app="" desc="">'
            '<chords Description="" BlockUntilEstablished="%s" UnblockAfterDelay="%s" UnblockDelay="%d" UnblockMovement="%s" UnblockMPixels="5">%s</chords></XLeft>'
            % (str(block).lower(), str(after).lower(), delay, str(move).lower(), kids))

def make_cfg(chord):
    t = open(ORIG, encoding="utf-8-sig", newline="").read()
    a = t.find("<Application "); b = t.find("</Application>") + len("</Application>")
    blk = re.sub(r'(<Application Name=")[^"]*(" Description=")[^"]*', r'\1python.exe\2probe', t[a:b], count=1)
    for tag in ("Left", "Right", "Middle", "XLeft", "XRight", "WheelUp", "WheelDown", "TiltLeft", "TiltRight"):
        blk = re.sub(r'<%s action="\d+" keys="[^"]*" keyaction="\d+" keyrepeat="\d+" active="\w+"' % tag,
                     '<%s action="40" keys="" keyaction="2" keyrepeat="34" active="true"' % tag, blk)
    # troca a linha self-closing do XLeft pelo bloco do chord
    blk = re.sub(r'<XLeft action="40"[^>]*/>', lambda m: chord, blk, count=1)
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

def T1(): probe.click(1, 0.1)                                        # X1 sozinho, curto
def T2(): probe.xbtn(1, True); time.sleep(0.2); probe.click(2, 0.05); time.sleep(0.2); probe.xbtn(1, False)   # chord
def T3(): probe.xbtn(1, True); time.sleep(1.3); probe.xbtn(1, False)  # segurado além de 750 ms
def T4(): probe.xbtn(1, True); time.sleep(0.1); probe.move(20); time.sleep(0.3); probe.click(2, 0.05); time.sleep(0.2); probe.xbtn(1, False)  # move e depois X2
def T5(): probe.xbtn(1, True); time.sleep(0.1); probe.click(2, 0.05); time.sleep(0.15); probe.click(2, 0.05); time.sleep(0.15); probe.xbtn(1, False)  # 2 chords seguidos

VARIANTES = [
    ("PADRÃO (block=sim, 750ms=sim, move=sim)", dict()),
    ("block=NÃO", dict(block=False)),
    ("750ms=NÃO e move=NÃO", dict(after=False, move=False)),
]

if __name__ == "__main__":
    probe.start()
    try:
        for titulo, kw in VARIANTES:
            print("\n===== " + titulo)
            open(CFG, "w", encoding="utf-8-sig", newline="").write(make_cfg(chord_xml(**kw)))
            xmbc_start(); r = probe.window(); wait(r, 1.0)
            T1(); wait(r, 1.5)  # aquecimento: logo depois de abrir o XMBC leva um instante para ativar o perfil
            for nome, fn in (("T1 X1 sozinho (curto)", T1), ("T2 X1 + X2 (chord)", T2), ("T3 X1 segurado 1300ms", T3),
                             ("T4 X1, mover 20px, depois X2", T4), ("T5 X1 + X2 duas vezes", T5)):
                scenario(r, nome, fn)
            r.destroy(); xmbc_stop()
    finally:
        xmbc_stop(); shutil.copyfile(ORIG, CFG)
        print("\nconfig restaurada:", open(CFG, "rb").read() == open(ORIG, "rb").read())
