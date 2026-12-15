"""Experimento 5b: distância do "mover" sem aceleração do ponteiro. Move o cursor por posição ABSOLUTA (SendInput ABSOLUTE), em pixels exatos
relativos ao ponto do aperto, e confere cada posição com GetCursorPos. Para no 1º passo que dispara a ação."""
import ctypes, ctypes.wintypes as w, os, shutil, sys, time, math
sys.path.insert(0, os.path.dirname(__file__))
import probe
from exp_keymodes import CFG, ORIG, xmbc_start, xmbc_stop
import exp_chord, exp_held

W, H = probe.u.GetSystemMetrics(0), probe.u.GetSystemMetrics(1)
OX, OY = 200, 90  # dentro da janela da sonda (o perfil vem da janela sob o cursor)
def wait(r, s): exp_held.wait(r, s)
def pos():
    p = w.POINT(); probe.u.GetCursorPos(ctypes.byref(p)); return p.x, p.y

def goto(r, o, tx, ty, vk, t0):
    """Anda até o deslocamento (tx,ty) desde o aperto, com 1 contagem relativa por vez (malha fechada: confere com GetCursorPos).
    Devolve True se a ação disparou no caminho."""
    for _ in range(40):
        p = pos(); need = (o[0] + tx - p[0], o[1] + ty - p[1])
        if need == (0, 0): return False
        probe.move(max(-1, min(1, need[0])), max(-1, min(1, need[1]))); wait(r, 0.015)
        if any(e[0] >= t0 and e[1] == "key" and e[2] == "%s down" % vk for e in probe.LOG): return True
    return False

def trial(r, steps, vk, label, pre=(0, 0)):
    """steps = deslocamentos-alvo (dx,dy) relativos ao ponto do aperto. pre = deslocamento feito ANTES de apertar (muda a origem)."""
    probe.u.SetCursorPos(OX, OY); wait(r, 0.2)
    if pre != (0, 0):
        goto(r, (OX, OY), pre[0], pre[1], "vkFF", 0); wait(r, 0.3)
    o = pos(); t0 = round((time.perf_counter() - probe.T0) * 1000)
    probe.xbtn(1, True); wait(r, 0.1)
    fired = None
    for i, (dx, dy) in enumerate(steps, 1):
        if goto(r, o, dx, dy, vk, t0) or any(e[0] >= t0 and e[1] == "key" and e[2] == "%s down" % vk for e in probe.LOG):
            p = pos(); fired = (i, p[0] - o[0], p[1] - o[1]); break
    probe.xbtn(1, False); wait(r, 0.3)
    if fired: print("  %-48s dispara com deslocamento (%+d,%+d)  [alvo do passo %s]" % (label, fired[1], fired[2], steps[fired[0] - 1]))
    else: print("  %-48s NÃO disparou (último alvo %s, deslocamento final %s)" % (label, steps[-1], (pos()[0] - o[0], pos()[1] - o[1])))

def bateria(r, vk, tag, full=True):
    print("== " + tag)
    trial(r, [(k, 0) for k in range(1, 16)], vk, "eixo x, +1 px por passo")
    trial(r, [(-k, 0) for k in range(1, 16)], vk, "eixo x negativo")
    trial(r, [(0, k) for k in range(1, 16)], vk, "eixo y, +1 px por passo")
    trial(r, [(k, k) for k in range(1, 12)], vk, "diagonal (k,k)")
    trial(r, [(k, 3) for k in range(1, 12)], vk, "x cresce com y=3 fixo")
    if not full: return
    trial(r, [(3, 0), (0, 0)] * 8, vk, "vai-e-volta 3 px (caminho grande)")
    trial(r, [(5, 0), (0, 0)] * 8, vk, "vai-e-volta 5 px")
    trial(r, [(k, 0) for k in range(1, 12)], vk, "origem = depois de andar 4 px antes de apertar", pre=(4, 0))

def sessao(make, vk, tag, full=True):
    open(CFG, "w", encoding="utf-8-sig", newline="").write(make())
    xmbc_start(); r = probe.window(); wait(r, 1.0)
    probe.click(1, 0.1); wait(r, 1.2)  # aquecimento
    bateria(r, vk, tag, full)
    r.destroy(); xmbc_stop()

if __name__ == "__main__":
    probe.start()
    try:
        ch = lambda px: (lambda: exp_chord.make_cfg(exp_chord.chord_xml(after=False).replace('UnblockMPixels="5"', 'UnblockMPixels="%d"' % px)))
        sessao(ch(5), "vk42", "CHORD, limite 5 px (padrão)")
        sessao(ch(10), "vk42", "CHORD, limite 10 px", full=False)
        sessao(lambda: exp_held.make_cfg(exp_held.held_xml(ab1=True)), "vk4E", "HELD abort->normal, limite 5 px", full=False)
    finally:
        xmbc_stop(); shutil.copyfile(ORIG, CFG)
        print("config restaurada:", open(CFG, "rb").read() == open(ORIG, "rb").read())
