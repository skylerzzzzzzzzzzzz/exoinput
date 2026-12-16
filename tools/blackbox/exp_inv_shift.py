"""(1) 'Invert scrolling' vale para a roda MAPEADA? (2) letra maiúscula nas teclas simuladas manda Shift?
Uso: python exp_inv_shift.py <inv|shift>. Perfil só para python.exe (janela da sonda). Config do usuário restaurada por quem chama (cmp)."""
import os, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import probe
from exp_opts import build, run, pump, mark, show, wheel, ms, sysstate, spi_set_speed, spi_set_mouse, spi_set_lines

def e_inv():
    for inv in ("false", "true"):
        for mapped in (False, True):
            btns = {"WheelUp": ("a", 2, 0), "WheelDown": ("b", 2, 0)} if mapped else None
            cfg = build(app=dict(InvertScrolling=inv), btns=btns)
            def body(r):
                pump(r, 0.5)
                for d in (120, -120):
                    t = mark(); wheel(d); pump(r, 0.6)
                    show(t, only=("key", "tk"), label="  Invert=%s  %s  roda física %+d:" % (inv, "MAPEADA (cima->a, baixo->b)" if mapped else "sem mapeamento", d))
            run(cfg, body)

def e_inv2():
    for seq in ((120, -120, 120, -120), (-120, 120, -120, 120), (120, 120, 120), (-120, -120, -120)):
        cfg = build(app=dict(InvertScrolling="true"))
        def body(r):
            pump(r, 0.5)
            for d in seq:
                t = mark(); wheel(d); pump(r, 0.5)
                show(t, only=("tk",), label="  Invert=true sem mapeamento, giro %+d (sequência %s):" % (d, seq))
        run(cfg, body)

def e_inv3():
    for mapped in (False, True):
        btns = {"WheelUp": ("a", 2, 0), "WheelDown": ("b", 2, 0)} if mapped else None
        cfg = build(app=dict(InvertScrolling="true"), btns=btns)
        def body(r):
            pump(r, 0.5); probe.move(1, 0); pump(r, 0.5); probe.move(-1, 0); pump(r, 0.5)   # o XMBC escolhe o perfil num evento de movimento
            for d in (120, -120, 120):
                t = mark(); wheel(d); pump(r, 0.5)
                show(t, only=("key", "tk"), label="  Invert=true %s, giro %+d (depois de mover):" % ("MAPEADA cima->a baixo->b" if mapped else "sem mapeamento", d))
        run(cfg, body)

def e_inv4():
    for inv in ("false", "true"):
        for pre in (False, True):
            cfg = build(app=dict(InvertScrolling=inv), btns={"WheelUp": ("a", 2, 0), "WheelDown": ("b", 2, 0)})
            def body(r):
                pump(r, 0.5)
                if pre: probe.move(1, 0); pump(r, 0.5); probe.move(-1, 0); pump(r, 0.5)
                out = []
                for d in (120, -120, 120, -120):
                    t = mark(); wheel(d); pump(r, 0.5)
                    keys = [e[2].split()[0] for e in probe.LOG if e[0] >= t and e[1] == "key" and e[2].endswith("down")]
                    tk = [e[2] for e in probe.LOG if e[0] >= t and e[1] == "tk"]
                    out.append("%+d->%s%s" % (d, ",".join(keys) or "-", ("|tk " + ",".join(tk)) if tk else ""))
                print("  Invert=%s %s: %s" % (inv, "move antes" if pre else "sem mover ", "  ".join(out)))
            run(cfg, body)

def e_inh():
    """Default com opções ligadas; perfil do app com as dele DESLIGADAS: o app herda o Default ou usa o próprio?"""
    cases = [
        ("Default Invert=true , app Invert=false", dict(InvertScrolling="true"), dict(InvertScrolling="false")),
        ("Default Invert=true , app Invert=true ", dict(InvertScrolling="true"), dict(InvertScrolling="true")),
        ("Default Invert=false, app Invert=false", dict(InvertScrolling="false"), dict(InvertScrolling="false")),
    ]
    for rodada, (nome, dflt, app) in enumerate(cases * 1):
        for warm in (0, 1):                     # a 1ª rodada depois de ligar o XMBC é ruidosa: a 2ª é a que vale
            spi_set_speed(10)
            cfg = build(default=dflt, app=app)
            def body(r):
                pump(r, 0.5); probe.move(1, 0); pump(r, 0.5); probe.move(-1, 0); pump(r, 0.5)
                out = []
                for d in (120, -120):
                    t = mark(); wheel(d); pump(r, 0.5)
                    tk = [e[2] for e in probe.LOG if e[0] >= t and e[1] == "tk"]
                    out.append("%+d->%s" % (d, ",".join(tk) or "-"))
                print("  %s%s: %s" % (nome, "  (aquecimento)" if not warm else "", "   ".join(out)))
            run(cfg, body)
    # velocidade: Default sobrescreve (3); app NÃO sobrescreve. Qual velocidade do sistema fica com o app ativo?
    for warm in (0, 1):
        spi_set_speed(10)
        cfg = build(default=dict(OverrideSpeed="true", Speed=3), app=dict(OverrideSpeed="false"))
        def body(r):
            pump(r, 0.5); probe.move(1, 0); pump(r, 0.6); probe.move(-1, 0); pump(r, 0.6)
            print("  Default Override Speed=3, app sem override: velocidade do Windows com o app ATIVO =", sysstate()["speed"], "(10 = própria/sistema, 3 = herdou)")
        run(cfg, body)

def e_shift():
    for keys in ("x", "a", "A"):
        cfg = build(btns={"XLeft": (keys, 2, 0)})
        def body(r):
            pump(r, 0.5); t = mark(); probe.click(1); pump(r, 0.8)
            show(t, only=("key",), label="  keys=%r no X1:" % keys)
        run(cfg, body)

if __name__ == "__main__":
    probe.start(); orig = sysstate()
    try: globals()["e_" + sys.argv[1]]()
    finally:
        spi_set_speed(orig["speed"]); spi_set_mouse(orig["epp"]); spi_set_lines(orig["lines"])
        print("restaurado:", sysstate(), "| original:", orig)
