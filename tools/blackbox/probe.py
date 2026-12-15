"""Sonda caixa-preta: grava eventos globais de mouse/teclado (hook LL) e injeta botões X1/X2 via SendInput.
Eventos injetados por nós levam dwExtraInfo=MARK; o que for injetado sem MARK é saída do XMBC.
Os hooks LL do Windows chamam o último instalado primeiro, então vemos a entrada ANTES do XMBC mexer nela."""
import ctypes, ctypes.wintypes as w, threading, time, tkinter as tk

MARK = 0x5150
u = ctypes.WinDLL("user32", use_last_error=True)
k = ctypes.WinDLL("kernel32")
LRESULT = ctypes.c_ssize_t
HOOKPROC = ctypes.WINFUNCTYPE(LRESULT, ctypes.c_int, w.WPARAM, w.LPARAM)
u.SetWindowsHookExW.argtypes = [ctypes.c_int, HOOKPROC, w.HINSTANCE, w.DWORD]
u.SetWindowsHookExW.restype = w.HHOOK
u.CallNextHookEx.argtypes = [w.HHOOK, ctypes.c_int, w.WPARAM, w.LPARAM]
u.CallNextHookEx.restype = LRESULT

class MSLL(ctypes.Structure):
    _fields_ = [("x", w.LONG), ("y", w.LONG), ("data", w.DWORD), ("flags", w.DWORD), ("time", w.DWORD), ("extra", ctypes.c_size_t)]
class KBLL(ctypes.Structure):
    _fields_ = [("vk", w.DWORD), ("sc", w.DWORD), ("flags", w.DWORD), ("time", w.DWORD), ("extra", ctypes.c_size_t)]

LOG, T0 = [], time.perf_counter()
def _rec(kind, name, injected, mine):
    LOG.append((round((time.perf_counter() - T0) * 1000), kind, name, "ours" if mine else ("INJ" if injected else "hw")))

MS = {0x201: "L down", 0x202: "L up", 0x204: "R down", 0x205: "R up", 0x207: "M down", 0x208: "M up", 0x20A: "wheel", 0x20E: "hwheel"}
def _ms(n, wp, lp):
    if n >= 0:
        s = ctypes.cast(lp, ctypes.POINTER(MSLL)).contents
        name = MS.get(wp)
        if wp in (0x20A, 0x20E): name = ("wheel %+d" if wp == 0x20A else "hwheel %+d") % ctypes.c_short(s.data >> 16).value
        if wp in (0x20B, 0x20C):
            name = ("X%d " % (s.data >> 16)) + ("down" if wp == 0x20B else "up")
        if name:
            _rec("mouse", name, s.flags & 1, s.extra == MARK)
    return u.CallNextHookEx(None, n, wp, lp)
def _kb(n, wp, lp):
    if n >= 0:
        s = ctypes.cast(lp, ctypes.POINTER(KBLL)).contents
        _rec("key", "vk%02X %s" % (s.vk, "down" if wp in (0x100, 0x104) else "up"), s.flags & 0x10, s.extra == MARK)
    return u.CallNextHookEx(None, n, wp, lp)
_h = (HOOKPROC(_ms), HOOKPROC(_kb))  # mantém referências vivas

def _pump():
    u.SetWindowsHookExW(14, _h[0], None, 0)
    u.SetWindowsHookExW(13, _h[1], None, 0)
    m = w.MSG()
    while u.GetMessageW(ctypes.byref(m), None, 0, 0):
        pass

class MI(ctypes.Structure):
    _fields_ = [("dx", w.LONG), ("dy", w.LONG), ("data", w.DWORD), ("flags", w.DWORD), ("time", w.DWORD), ("extra", ctypes.c_size_t)]
class INP(ctypes.Structure):
    class _U(ctypes.Union): _fields_ = [("mi", MI)]
    _anonymous_ = ("u",)
    _fields_ = [("type", w.DWORD), ("u", _U)]

def xbtn(n, down):
    """n=1 (X1/botão 4) ou 2 (X2/botão 5)."""
    LOG.append((round((time.perf_counter() - T0) * 1000), "send", "X%d %s" % (n, "down" if down else "up"), ""))
    i = INP(type=0, mi=MI(0, 0, n, 0x80 if down else 0x100, 0, MARK))
    u.SendInput(1, ctypes.byref(i), ctypes.sizeof(INP))
def click(n, hold=0.05): xbtn(n, True); time.sleep(hold); xbtn(n, False)
def move(dx, dy=0):
    """Movimento relativo do mouse (gera evento no hook; SetCursorPos não gera)."""
    LOG.append((round((time.perf_counter() - T0) * 1000), "send", "move %+d" % dx, ""))
    i = INP(type=0, mi=MI(dx, dy, 0, 0x0001, 0, MARK))
    u.SendInput(1, ctypes.byref(i), ctypes.sizeof(INP))

def start():
    threading.Thread(target=_pump, daemon=True).start()
    time.sleep(0.5)

def window():
    """Janela sempre no topo que absorve as teclas simuladas; título = nome do processo (python.exe)."""
    r = tk.Tk(); r.title("xmbc-probe"); r.attributes("-topmost", True); r.geometry("300x80+50+50")
    tk.Label(r, text="sonda XMBC - não mexa").pack()
    r.update(); r.focus_force(); r.update()
    u.SetCursorPos(200, 90)  # o XMBC escolhe o perfil pela janela SOB O CURSOR: coloca o cursor em cima da janela da sonda
    time.sleep(0.3); r.update(); return r

def dump(since=0):
    return [e for e in LOG if e[0] >= since]

if __name__ == "__main__":
    start(); r = window(); t = len(LOG)
    click(1); r.update(); time.sleep(0.4); r.update()
    for e in LOG[t:]: print(e)
