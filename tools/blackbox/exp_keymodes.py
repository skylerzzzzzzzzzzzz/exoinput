"""Experimento 1: os 9 modos de Simulated Keys. Perfil de teste só para python.exe; restaura a config no final.
Cada rodada reinicia o XMBC (a config só é lida na partida). X1 recebe o modo m, X2 o modo m+5 (quando existir)."""
import os, re, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import probe

DIR = os.path.expandvars(r"%APPDATA%\Highresolution Enterprises\XMouseButtonControl")
CFG, ORIG = os.path.join(DIR, "XMBCSettings.xml"), os.path.expanduser("~/xmbc-blackbox/XMBCSettings.xml.orig")  # backup da config real, feito antes
EXE = r"C:\Program Files\Highresolution Enterprises\X-Mouse Button Control\XMouseButtonControl.exe"
LOGF = os.path.join(DIR, "XMouseButtonControl.log")

def make_cfg(x1, x2):
    t = open(ORIG, encoding="utf-8-sig", newline="").read()
    a = t.find("<Application "); b = t.find("</Application>") + len("</Application>")
    blk = t[a:b]
    blk = re.sub(r'(<Application Name=")[^"]*(" Description=")[^"]*', r'\1python.exe\2probe', blk, 1)
    for tag in ("Left", "Right", "Middle", "XLeft", "XRight", "WheelUp", "WheelDown", "TiltLeft", "TiltRight"):
        blk = re.sub(r'<%s action="\d+" keys="[^"]*" keyaction="\d+" keyrepeat="\d+" active="\w+"' % tag,
                     '<%s action="40" keys="" keyaction="2" keyrepeat="34" active="true"' % tag, blk)
    def sk(tag, m):
        return (r'<%s action="28" keys="a" keyaction="%d" keyrepeat="100" active="true"' % (tag, m)) if m is not None else None
    for tag, m in (("XLeft", x1), ("XRight", x2)):
        if m is not None:
            blk = re.sub(r'<%s action="\d+" keys="[^"]*" keyaction="\d+" keyrepeat="\d+" active="\w+"' % tag, sk(tag, m), blk)
    return t[:b] + "\r\n\t\t" + blk + t[b:]

def xmbc_start():
    env = dict(os.environ, __COMPAT_LAYER="RunAsInvoker")
    n0 = os.path.getsize(LOGF) if os.path.exists(LOGF) else 0
    p = subprocess.Popen([EXE], env=env)
    for _ in range(40):
        time.sleep(0.25)
        if os.path.exists(LOGF) and "Loaded" in open(LOGF, errors="ignore").read()[n0:]: break
    time.sleep(0.5)
    return p
def xmbc_stop(): subprocess.run(["taskkill", "/F", "/IM", "XMouseButtonControl.exe"], capture_output=True); time.sleep(0.8)

def show(tag, t0):
    print(tag)
    for e in probe.LOG:
        if e[0] >= t0: print("   %5d ms  %-5s %-10s %s" % (e[0] - t0, e[1], e[2], e[3]))

def run(x1, x2):
    open(CFG, "w", encoding="utf-8-sig", newline="").write(make_cfg(x1, x2))
    xmbc_start()
    r = probe.window(); time.sleep(0.5); r.update()
    for btn, m in ((1, x1), (2, x2)):
        if m is None: continue
        for hold, name in ((0.5, "clique longo 500ms"), (0.1, "clique curto 100ms")):
            probe.LOG.append((round((time.perf_counter() - probe.T0) * 1000), "----", "", ""))
            t0 = probe.LOG[-1][0]
            probe.click(btn, hold); end = time.time() + 0.9
            while time.time() < end: r.update(); time.sleep(0.01)
            show("modo keyaction=%d  botão X%d  %s" % (m, btn, name), t0)
    r.destroy(); xmbc_stop()

if __name__ == "__main__":
    probe.start()
    try:
        for x1, x2 in ((0, 5), (0, 5)):
            run(x1, x2)
    finally:
        xmbc_stop(); shutil.copyfile(ORIG, CFG)
        print("config restaurada:", open(CFG, "rb").read() == open(ORIG, "rb").read())
