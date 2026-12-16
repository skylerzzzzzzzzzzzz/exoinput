"""Os e2e dependem do Scroll Lock estar DESLIGADO: com o LED aceso o daemon sobe pausado e repassa tudo cru (parece bug, não é).
O LED é do teclado de verdade da máquina, e um teste (ou a pessoa) pode ter deixado ligado. Isto o apaga com um toque e avisa."""
import glob, time
from evdev import UInput, ecodes as e

def _on(): return any(open(f).read().strip() != "0" for f in glob.glob("/sys/class/leds/*scrolllock*/brightness"))

def ensure_off():
    if not _on(): return
    k = UInput({e.EV_KEY: [e.KEY_SCROLLLOCK]}, name="fake led reset"); time.sleep(0.5)
    k.write(e.EV_KEY, e.KEY_SCROLLLOCK, 1); k.syn(); k.write(e.EV_KEY, e.KEY_SCROLLLOCK, 0); k.syn(); time.sleep(0.5); k.close()
    print("AVISO: o LED de Scroll Lock estava ligado; apaguei para os testes (%s)" % ("ok" if not _on() else "NÃO consegui"))
