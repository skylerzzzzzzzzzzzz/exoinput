"""Lista as ações do dropdown de "Mouse Button 4" do perfil Default: anda com a seta para baixo, fotografa o combo (PrintWindow),
clica Apply e lê o código gravado no XML. Gera montagens PNG e actions_map.json. Só o meu XMBC de teste; a config do usuário é restaurada fora."""
import ctypes, ctypes.wintypes as w, json, os, re, sys, time
from PIL import Image, ImageDraw
u = ctypes.WinDLL("user32", use_last_error=True); g = ctypes.WinDLL("gdi32")
E = ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
XML = os.path.expandvars(r"%APPDATA%\Highresolution Enterprises\XMouseButtonControl\XMBCSettings.xml")
OUT = r"C:\Users\Sky\xmbc-blackbox\actions"; os.makedirs(OUT, exist_ok=True)

def find():
    top = []
    def f(h, l):
        b = ctypes.create_unicode_buffer(256); u.GetWindowTextW(h, b, 256)
        if b.value.startswith("X-Mouse Button Control - Setup"): top.append(h)
        return True
    u.EnumWindows(E(f), 0)
    kids = []
    def k(h, l):
        c = ctypes.create_unicode_buffer(64); u.GetClassNameW(h, c, 64)
        t = ctypes.create_unicode_buffer(64); u.GetWindowTextW(h, t, 64)
        r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
        kids.append((h, c.value, t.value, u.IsWindowVisible(h), r.top)); return True
    u.EnumChildWindows(top[0], E(k), 0)
    combos = sorted([x for x in kids if x[1] == "Virtual_ComboBox32" and x[3]], key=lambda x: x[4])
    apply_ = next(x for x in kids if x[1] == "Button" and x[2].replace("&", "") == "Apply")
    return combos, apply_[0]

def shot(h):
    r = w.RECT(); u.GetClientRect(h, ctypes.byref(r)); W, H = r.right, r.bottom
    dc = u.GetDC(h); mdc = g.CreateCompatibleDC(dc); bmp = g.CreateCompatibleBitmap(dc, W, H); g.SelectObject(mdc, bmp)
    u.PrintWindow(h, mdc, 3)
    class BI(ctypes.Structure): _fields_ = [("s", w.DWORD), ("w", w.LONG), ("h", w.LONG), ("p", w.WORD), ("b", w.WORD), ("c", w.DWORD), ("si", w.DWORD), ("x", w.LONG), ("y", w.LONG), ("u", w.DWORD), ("i", w.DWORD)]
    bi = BI(ctypes.sizeof(BI), W, -H, 1, 32, 0, 0, 0, 0, 0, 0)
    buf = ctypes.create_string_buffer(W * H * 4); g.GetDIBits(mdc, bmp, 0, H, buf, ctypes.byref(bi), 0)
    g.DeleteObject(bmp); g.DeleteDC(mdc); u.ReleaseDC(h, dc)
    return Image.frombuffer("RGBA", (W, H), buf, "raw", "BGRA", 0, 1).convert("RGB")

def code():
    t = open(XML, encoding="utf-8-sig").read()
    return int(re.search(r'<XLeft action="(\d+)"', t).group(1))

if __name__ == "__main__":
    combos, apply_ = find(); cb = combos[3][0]   # 4º combo visível = Mouse Button 4
    N = int(sys.argv[1]) if len(sys.argv) > 1 else 80
    rows, prev, same = [], None, 0
    for i in range(N):
        im = shot(cb)
        u.PostMessageW(apply_, 0xF5, 0, 0); time.sleep(0.5)   # BM_CLICK em Apply
        c = code()
        rows.append((i, c, im))
        if prev is not None and im.tobytes() == prev: same += 1
        else: same = 0
        prev = im.tobytes()
        if same >= 2: break
        u.PostMessageW(cb, 0x100, 0x28, 0); u.PostMessageW(cb, 0x101, 0x28, 0); time.sleep(0.25)
    rows = rows[:len(rows) - same]
    json.dump([(i, c) for i, c, _ in rows], open(os.path.join(OUT, "actions_map.json"), "w"))
    per = 14
    for n in range(0, len(rows), per):
        chunk = rows[n:n + per]; wd = chunk[0][2].width
        M = Image.new("RGB", (wd + 140, 30 * len(chunk)), "white"); d = ImageDraw.Draw(M)
        for j, (i, c, im) in enumerate(chunk):
            M.paste(im, (140, 30 * j + 4)); d.text((4, 30 * j + 9), "#%d  cod=%d" % (i, c), fill="black")
        M.save(os.path.join(OUT, "montage_%d.png" % (n // per)))
    print("itens:", len(rows)); print([(i, c) for i, c, _ in rows])
