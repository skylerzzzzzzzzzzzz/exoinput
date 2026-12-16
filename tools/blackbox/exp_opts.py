"""Experimentos das abas Scrolling/Options (caixa-preta). Uso: python exp_opts.py <sys|wheel|map|keys|speed>
Perfil de teste só para python.exe (a janela da sonda). Cada rodada reinicia o XMBC. Restaura a config e as configurações do Windows no fim."""
import ctypes, os, re, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import probe
from exp_keymodes import CFG, ORIG, xmbc_start, xmbc_stop

u = probe.u
ms = lambda: round((time.perf_counter() - probe.T0) * 1000)

# ---------- configurações do Windows (SPI) ----------
def spi_get(a, n=1):
    b = (ctypes.c_uint * n)(); u.SystemParametersInfoW(a, 0, b, 0); return list(b)
def sysstate():
    return dict(speed=spi_get(0x70)[0], lines=spi_get(0x68)[0], epp=spi_get(0x3, 3), swap=u.GetSystemMetrics(23))
def spi_set_lines(n): u.SystemParametersInfoW(0x69, n, None, 0)
def spi_set_speed(s): u.SystemParametersInfoW(0x71, 0, ctypes.c_void_p(s), 0)
def spi_set_mouse(a): b = (ctypes.c_uint * 3)(*a); u.SystemParametersInfoW(0x4, 0, b, 0)

# ---------- config de teste ----------
def attrs(tag_open, kv):
    for k, v in kv.items():
        tag_open, n = re.subn(r'(\b%s=")[^"]*(")' % k, r'\g<1>%s\2' % v, tag_open, 1)
        assert n, "atributo %s não existe" % k
    return tag_open
def build(default=None, app=None, btns=None, glob=None):
    t = open(ORIG, encoding="utf-8-sig", newline="").read()
    a = t.find("<Application "); b = t.find("</Application>") + len("</Application>")
    blk = t[a:b]
    blk = re.sub(r'(<Application Name=")[^"]*(" Description=")[^"]*', r'\1python.exe\2probe', blk, 1)
    for tag in ("Left", "Right", "Middle", "XLeft", "XRight", "WheelUp", "WheelDown", "TiltLeft", "TiltRight"):
        blk = re.sub(r'<%s action="\d+" keys="[^"]*" keyaction="\d+" keyrepeat="\d+" active="\w+"' % tag, '<%s action="40" keys="" keyaction="2" keyrepeat="34" active="true"' % tag, blk)
    for tag, (keys, mode, rep) in (btns or {}).items():
        blk = re.sub(r'<%s action="\d+" keys="[^"]*" keyaction="\d+" keyrepeat="\d+" active="\w+"' % tag, '<%s action="28" keys="%s" keyaction="%d" keyrepeat="%d" active="true"' % (tag, keys, mode, rep), blk, 1)
    m = re.search(r'<Application [^>]*>', blk); blk = blk[:m.start()] + attrs(m.group(0), app or {}) + blk[m.end():]
    t = t[:b] + "\r\n\t\t" + blk + t[b:]
    if default:
        m = re.search(r'<Default [^>]*>', t); t = t[:m.start()] + attrs(m.group(0), default) + t[m.end():]
    for tagname, kv in (glob or {}).items():
        m = re.search(r'<%s [^>]*>' % tagname, t); t = t[:m.start()] + attrs(m.group(0), kv) + t[m.end():]
    return t

def run(cfgtext, body, pre=None):
    open(CFG, "w", encoding="utf-8-sig", newline="").write(cfgtext)
    xmbc_start()
    r = probe.window()
    # tk entrega o que a janela de fato recebeu (é o resultado final, depois do XMBC)
    r.bind_all("<MouseWheel>", lambda e: probe.LOG.append((ms(), "tk", "wheel %+d" % e.delta, "")))
    time.sleep(0.5); r.update()
    try: body(r)
    finally:
        r.destroy(); xmbc_stop()

def pump(r, s):
    end = time.time() + s
    while time.time() < end: r.update(); time.sleep(0.005)
def mark(t0=None):
    probe.LOG.append((ms(), "----", "", "")); return ms()
def show(t0, only=None, label=""):
    if label: print(label)
    for e in probe.LOG:
        if e[0] >= t0 and e[1] != "----" and (only is None or e[1] in only): print("   %5d ms  %-5s %-12s %s" % (e[0] - t0, e[1], e[2], e[3]))
def wheel(d, h=False):
    probe.LOG.append((ms(), "send", ("hwheel %+d" if h else "wheel %+d") % d, ""))
    i = probe.INP(type=0, mi=probe.MI(0, 0, d & 0xFFFFFFFF, 0x1000 if h else 0x0800, 0, probe.MARK))
    u.SendInput(1, ctypes.byref(i), ctypes.sizeof(probe.INP))
def away(r):
    u.SetCursorPos(900, 600); probe.move(1, 0); pump(r, 0.5)
def back(r):
    u.SetCursorPos(200, 90); probe.move(0, 1); pump(r, 0.5)

# ---------- E1: o que o XMBC muda no sistema ----------
def e_sys():
    base = sysstate(); print("baseline do Windows:", base)
    for S in (1, 3, 5, 7, 10, 12, 15, 20):
        cfg = build(default=dict(ScrollLines=3), app=dict(OverrideSpeed="true", Speed=S, ScrollLines=7, SwapButtons=1, EnhancePointerPrecision="false"))
        def body(r):
            pump(r, 0.5); print("XML Speed=%2d | perfil ATIVO:" % S, sysstate()); away(r); print("            | Default ativo:", sysstate()); back(r)
        run(cfg, body)
        print("            | XMBC fechado:", sysstate())

if __name__ == "__main__":
    probe.start()
    orig = sysstate()
    try:
        globals()["e_" + sys.argv[1]]()
    finally:
        spi_set_speed(orig["speed"]); spi_set_mouse(orig["epp"]); spi_set_lines(orig["lines"])
        print("restaurado:", sysstate(), "| original:", orig)
