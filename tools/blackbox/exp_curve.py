"""Curva de velocidade do ponteiro do Windows (SPI 1..20), com 'aprimorar precisão' DESLIGADO. Não usa o XMBC: ele só liga este mesmo valor.
Para cada velocidade: manda movimento relativo em eventos de 1 px e de 100 px e lê o quanto o cursor andou. Restaura velocidade e EPP no fim."""
import ctypes, sys, time
u = ctypes.WinDLL("user32")
class P(ctypes.Structure): _fields_ = [("x", ctypes.c_long), ("y", ctypes.c_long)]
class MI(ctypes.Structure): _fields_ = [("dx", ctypes.c_long), ("dy", ctypes.c_long), ("d", ctypes.c_ulong), ("f", ctypes.c_ulong), ("t", ctypes.c_ulong), ("e", ctypes.c_size_t)]
class INP(ctypes.Structure):
    class U(ctypes.Union): _fields_ = [("mi", MI)]
    _anonymous_ = ("u",); _fields_ = [("type", ctypes.c_ulong), ("u", U)]
def pos(): p = P(); u.GetCursorPos(ctypes.byref(p)); return p.x
def mv(dx): i = INP(); i.type = 0; i.mi = MI(dx, 0, 0, 1, 0, 0); u.SendInput(1, ctypes.byref(i), ctypes.sizeof(INP))
def get(a, n=1): b = (ctypes.c_uint * n)(); u.SystemParametersInfoW(a, 0, b, 0); return list(b)
o_speed, o_epp = get(0x70)[0], get(0x3, 3)
try:
    b = (ctypes.c_uint * 3)(0, 0, 0); u.SystemParametersInfoW(0x4, 0, b, 0)   # EPP desligado
    print("velocidade | 1px x200 | 100px x1 | 5px x40 (fator = andou / enviado)")
    for s in range(1, 21):
        u.SystemParametersInfoW(0x71, 0, ctypes.c_void_p(s), 0); time.sleep(0.15)
        r = []
        for n, d in ((200, 1), (1, 100), (40, 5)):
            u.SetCursorPos(300, 300); time.sleep(0.05); a = pos()
            for _ in range(n): mv(d); time.sleep(0.002)
            time.sleep(0.05); r.append((pos() - a, n * d))
        print("%2d | %s" % (s, " | ".join("%4d/%4d = %.3f" % (g, e, g / e) for g, e in r)))
finally:
    u.SystemParametersInfoW(0x71, 0, ctypes.c_void_p(o_speed), 0); b = (ctypes.c_uint * 3)(*o_epp); u.SystemParametersInfoW(0x4, 0, b, 0)
    print("restaurado: speed", get(0x70)[0], "epp", get(0x3, 3), "| original:", o_speed, o_epp)
