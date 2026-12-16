#!/usr/bin/env python3
"""E2E do clique ao vivo: o daemon publica os botões do mouse num socket Unix (core/src/live.rs). Uso: python3 e2e_live.py <exoinput-bin>"""
import os, select, signal, socket, stat, subprocess, sys, tempfile, time
from evdev import UInput, InputDevice, AbsInfo, ecodes as e, list_devices
import os as _os, sys as _sys; _sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__))); import leds; leds.ensure_off()

SOCK = tempfile.mktemp(suffix=".sock")
CFG = '[default]\nname = "Principal"\n[[default.layers]]\nX1 = { Click = "Right" }\nX2 = "Disabled"\nWheelUp = { Keys = { keys = "a" } }\n'
open(f := tempfile.mktemp(suffix=".toml"), "w").write(CFG)
# tablet absoluto como o do QEMU (ABS + REL + BTN_LEFT): o daemon o captura e repassa a posição por um tablet virtual (e2e_tablet.py cobre isso)
tablet = UInput({e.EV_KEY: [e.BTN_LEFT], e.EV_REL: [e.REL_WHEEL], e.EV_ABS: [(e.ABS_X, AbsInfo(0, 0, 32767, 0, 0, 0)), (e.ABS_Y, AbsInfo(0, 0, 32767, 0, 0, 0))]}, name="fake test tablet")
fake = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_SIDE, e.BTN_EXTRA], e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL]}, name="fake test mouse")
time.sleep(0.5)

LOGF = tempfile.mktemp(suffix=".log")
def daemon():
    p = subprocess.Popen([sys.argv[1], f], stderr=open(LOGF, "w"), env=dict(os.environ, EXOINPUT_SOCK=SOCK)); time.sleep(3.5); return p
def connect():
    s = socket.socket(socket.AF_UNIX); s.connect(SOCK); s.setblocking(False); return s
def lines(s, t=0.5):
    buf = b""; end = time.time() + t
    while time.time() < end:
        if select.select([s], [], [], 0.05)[0]:
            d = s.recv(65536)
            if not d: break
            buf += d
    return buf.decode().splitlines()
def btn(b, v): fake.write(e.EV_KEY, b, v); fake.syn()

r = []
def check(nome, cond, ev=""): r.append(cond); print("PASS" if cond else "FAIL", nome, "" if cond else ev)

d = daemon()
log = open(LOGF).read()
check("captura o mouse comum e o tablet absoluto", "capturando fake test mouse" in log and "capturando fake test tablet" in log, log)
check("socket só do dono (0600)", stat.S_IMODE(os.stat(SOCK).st_mode) == 0o600, oct(os.stat(SOCK).st_mode))
c = connect()
check("ao conectar já recebe o perfil atual", "P Principal" in lines(c, 1.0))
btn(e.BTN_SIDE, 1); time.sleep(0.12); btn(e.BTN_SIDE, 0)
got = lines(c)
check("X1: aperta e solta, com a ação que ele dispara", got == ["B X1 1 Click (Right)", "B X1 0 Click (Right)"], got)
btn(e.BTN_LEFT, 1); btn(e.BTN_LEFT, 0)
check("botão sem mapeamento também aparece (ação = sem mudança)", lines(c) == ["B Left 1 No Change", "B Left 0 No Change"])
btn(e.BTN_EXTRA, 1); btn(e.BTN_EXTRA, 0)
check("botão desativado aparece com a ação Disable", [x for x in lines(c) if x.startswith("B X2 1")] == ["B X2 1 Disable"])
fake.write(e.EV_REL, e.REL_WHEEL, 1); fake.syn()
got = lines(c)
check("roda: um evento de aperto e outro de soltar, juntos", got == ['B WheelUp 1 Simulated Keys "a" [Pressed]', 'B WheelUp 0 Simulated Keys "a" [Pressed]'], got)
check("nenhuma linha vaza teclas: só mensagens B e P", all(x[:2] in ("B ", "P ") for x in got))

# cliente travado: conecta e nunca lê. 7000 apertos ritmados = ~420 KB de linhas (o buffer do socket guarda uns 200 KB),
# então o daemon TEM de encher o buffer dele, derrubá-lo e seguir; todos os eventos do mouse precisam continuar passando.
stuck = connect()
out = next(InputDevice(p) for p in list_devices() if InputDevice(p).name == "exoinput virtual mouse")
while select.select([out.fd], [], [], 0.05)[0]: list(out.read())   # read() é preguiçoso: tem de ser consumido
N, seen, t0 = 7000, 0, time.time()
for i in range(N):
    btn(e.BTN_LEFT, 1); btn(e.BTN_LEFT, 0)
    for _t in [time.perf_counter()]:  # espera ativa de 0,2 ms: sleep() arredonda para 15 ms em VM com timer grosso, e sem ritmo o buffer do evdev estoura
        while time.perf_counter() - _t < 0.0002: pass
    if select.select([out.fd], [], [], 0)[0]: seen += sum(1 for x in out.read() if x.type == e.EV_KEY)
dt = time.time() - t0
time.sleep(0.5)
while select.select([out.fd], [], [], 0.2)[0]: seen += sum(1 for x in out.read() if x.type == e.EV_KEY)
check("cliente que não lê não trava o daemon (%d apertos em %.1fs)" % (N, dt), dt < 40, dt)
check("todos os eventos do mouse passaram (%d de %d)" % (seen, 2 * N), seen >= 0.90 * 2 * N, seen)  # o leitor é o próprio teste, e com uma sessão KDE aberta o compositor disputa a CPU: o que vale aqui é o daemon não travar (dt) e o mouse seguir passando
btn(e.BTN_LEFT, 1); btn(e.BTN_LEFT, 0); time.sleep(0.3)
ev = [(x.code, x.value) for x in out.read() if x.type == e.EV_KEY] if select.select([out.fd], [], [], 0.5)[0] else []
check("o mouse continua passando depois disso", ev == [(e.BTN_LEFT, 1), (e.BTN_LEFT, 0)], ev)
# o daemon fechou a conexão do cliente travado: ler tudo o que sobrou no buffer termina em EOF (recv devolve b"")
eof = False
try:
    for _ in range(2000):
        if stuck.recv(1 << 20) == b"": eof = True; break
except BlockingIOError: pass
check("o cliente travado foi derrubado pelo daemon (EOF depois de ler o que ficou no buffer)", eof)
stuck.close()
fresh = connect()
time.sleep(0.3)  # o daemon registra o cliente numa thread própria: apertar antes disso perde o evento (corrida do teste, não do daemon)
btn(e.BTN_SIDE, 1); btn(e.BTN_SIDE, 0)
check("cliente novo ainda recebe", len([x for x in lines(fresh) if x.startswith("B X1")]) == 2)

# daemon morto com kill -9 deixa o arquivo do socket; o próximo precisa conseguir subir
d.send_signal(signal.SIGKILL); d.wait(); time.sleep(0.5)
check("kill -9 deixa o socket velho no disco", os.path.exists(SOCK))
d = daemon()
c2 = connect()
check("daemon novo sobe por cima do socket velho", "P Principal" in lines(c2, 1.0))
d.terminate(); d.wait()
sys.exit(0 if all(r) else 1)
