#!/usr/bin/env python3
"""Roda a TUI num pty, aperta teclas e imprime a tela (pyte). Uso: python3 tui_screen.py <xmbc-tui> <config.toml> <HOME> [teclas...]"""
import os, pty, select, sys, time, fcntl, termios, struct, pyte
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
def show(tag):
    print("=== " + tag); print("\n".join(l.rstrip() for l in screen.display if l.strip()))
pump(1.0); show("inicio")
for k in keys:
    os.write(fd, {"ENTER": b"\r", "ESC": b"\x1b"}.get(k, k.encode())); pump(0.5); show("tecla " + k)
os.write(fd, b"q"); pump(0.3)
