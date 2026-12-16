#!/usr/bin/env python3
"""Roda a TUI num pty (com tela virtual pyte), aperta teclas e mostra a tela.
Uso: python3 tui_screen.py <exoinput-tui> <config.toml> <HOME> [teclas...]
Env: TUI_BG="Left,Right"  imprime a cor de fundo da linha de cada palavra; TUI_QUIET=1  só essas cores (sem a tela)."""
import fcntl, os, pty, select, struct, sys, termios, time, pyte
exe, cfg, home, keys = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
screen = pyte.Screen(150, 30); stream = pyte.ByteStream(screen)
pid, fd = pty.fork()
if pid == 0:
    os.environ.update(HOME=home, TERM="xterm-256color", LANG="C"); os.environ.pop("LC_ALL", None)
    os.execv(exe, [exe, cfg])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 150, 0, 0))

def pump(s=0.6):
    end = time.time() + s
    while time.time() < end:
        if select.select([fd], [], [], 0.05)[0]:
            try: stream.feed(os.read(fd, 65536))
            except OSError: return

def bg(word):
    """cor de fundo da 1ª célula da palavra (a linha do botão), para ver o brilho"""
    for y, line in enumerate(screen.display):
        x = line.find(word)
        if x >= 0: return screen.buffer[y][x].bg
    return None

def show(tag):
    words = [w for w in os.environ.get("TUI_BG", "").split(",") if w]
    if os.environ.get("TUI_QUIET"):
        print("%-14s %s" % (tag, "  ".join("%s=%s" % (w, bg(w)) for w in words))); return
    print("=== " + tag); print("\n".join(l.rstrip() for l in screen.display if l.strip()))
    for w in words: print("   [fundo de %s: %s]" % (w, bg(w)))

pump(1.0); show("inicio")
for k in keys:
    os.write(fd, {"ENTER": b"\r", "ESC": b"\x1b"}.get(k, k.encode())); pump(0.5); show("tecla " + k)
os.write(fd, b"q"); pump(0.3)
