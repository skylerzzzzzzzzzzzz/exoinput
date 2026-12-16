//! Daemon: captura mouses via evdev (EVIOCGRAB), reemite via uinput. Funciona em X11 e Wayland.
mod hub;
mod watcher;
use evdev::{uinput::VirtualDevice, AbsoluteAxisCode, AttributeSet, Device, EventType, InputEvent, KeyCode, LedCode, RelativeAxisCode};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::{thread, time::Duration};
use exoinput_core::edit::describe;
use exoinput_core::keyseq::{self, Step};
use exoinput_core::live::Live;
use exoinput_core::theme::Lang;
use exoinput_core::*;

/// Ordem dos locks: `eng` -> `repeat` -> `out` (e `hub` só enquanto `eng` está preso no `announce`, nunca o contrário).
/// As threads de repeat só pegam `out`; o laço do mouse nunca segura `eng` enquanto pega `out` (via `to_events`).
/// `bypass` espelha `eng.bypass()` para o laço do mouse não pegar `eng` a cada evento (movimento a 1000 Hz).
struct Shared { eng: Mutex<Engine>, out: Mutex<VirtualDevice>, repeat: Mutex<Option<Arc<AtomicBool>>>, bypass: AtomicBool, hub: Arc<hub::Hub> }

/// Avisa as UIs do botão apertado/solto e do que ele faz agora. Só botões do mouse; nada se ninguém ouve.
fn announce(sh: &Shared, e: &Engine, b: Button, down: bool) {
    if sh.hub.active() { sh.hub.send(&Live::Btn { b: format!("{b:?}"), down, action: describe(&e.action_for(b), Lang::En) }); }
}

const REPEAT_MS: u64 = 50; // shortcut: intervalo fixo, expor na config se precisar
const SCROLL_REPEAT_MS: u64 = 28; // medido no XMBC: rolagem repete a cada ~28 ms enquanto o botão está preso
const TAP_MS: u64 = 3;     // o XMBC segura a tecla ~3 ms entre descer e subir (medido); no mesmo lote, alguns jogos perdem a tecla

/// Relógio único do motor (ms desde a 1ª chamada).
fn now_ms() -> u64 {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

/// Nome do keyseq (sufixo evdev: `leftctrl`, `a`, `btn_left`) -> código.
fn code(n: &str) -> Option<KeyCode> {
    let u = n.to_uppercase();
    (if u.starts_with("BTN_") { u } else { format!("KEY_{u}") }).parse().ok()
}

fn seq(s: &str) -> Vec<Step> {
    let p = keyseq::parse(s);
    if !p.unknown.is_empty() { eprintln!("teclas simuladas: não entendi {:?} em {s:?}", p.unknown); }
    p.steps
}

/// Dorme em fatias de 5 ms olhando o stop (cancelar repeat não espera o WAIT/TAP inteiro). Devolve true se parou.
fn sleep_or_stop(ms: u64, stop: Option<&AtomicBool>) -> bool {
    let mut left = ms;
    while left > 0 {
        if stop.is_some_and(|s| s.load(Ordering::Relaxed)) { return true; }
        let d = left.min(5);
        thread::sleep(Duration::from_millis(d));
        left -= d;
    }
    stop.is_some_and(|s| s.load(Ordering::Relaxed))
}

/// Roda os passos. Esvazia `pending` antes (ordem dos eventos). Tecla ainda apertada no fim é solta: o XMBC exige {RELEASE}, mas tecla presa é pior que desvio.
/// `stop` (só no repeat) interrompe WAIT/TAP e não começa um passo novo; o que já desceu sobe no fim (sem tecla presa, sem repetição atrasada).
fn run_steps(sh: &Shared, pending: &mut Vec<InputEvent>, steps: &[Step], stop: Option<&AtomicBool>) {
    let flush = |buf: &mut Vec<InputEvent>| { if !buf.is_empty() { let _ = sh.out.lock().unwrap().emit(buf); buf.clear(); } };
    let mut buf = std::mem::take(pending);
    let (mut last_down, mut last_up) = (false, false);
    let mut held: Vec<KeyCode> = vec![];
    for s in steps {
        if stop.is_some_and(|s| s.load(Ordering::Relaxed)) { break; }
        match s {
            Step::Down(n) => { let Some(c) = code(n) else { continue }; if last_up { flush(&mut buf); } buf.push(k(c, 1)); if !held.contains(&c) { held.push(c); } (last_down, last_up) = (true, false); }
            Step::Up(n) => {
                let Some(c) = code(n) else { continue };
                if last_down { flush(&mut buf); sleep_or_stop(TAP_MS, stop); } // o XMBC segura a tecla ~3 ms (medido)
                buf.push(k(c, 0)); held.retain(|h| *h != c); (last_down, last_up) = (false, true);
            }
            Step::Wait(ms) => { flush(&mut buf); (last_down, last_up) = (false, false); if sleep_or_stop(*ms as u64, stop) { break; } }
            Step::Wheel(dx, dy) => buf.extend([(RelativeAxisCode::REL_HWHEEL, *dx), (RelativeAxisCode::REL_WHEEL, *dy)].into_iter().filter(|(_, v)| *v != 0).map(|(a, v)| rel(a, v))),
        }
    }
    buf.extend(held.iter().rev().map(|c| k(*c, 0)));
    flush(&mut buf);
}

/// Com {WAIT..}/{HOLD..} a sequência dorme: vai para outra thread (o XMBC também manda as teclas em thread própria) para o laço do mouse não parar.
fn send(sh: &Arc<Shared>, pending: &mut Vec<InputEvent>, steps: Vec<Step>) {
    if steps.iter().any(|s| matches!(s, Step::Wait(_))) { let sh = sh.clone(); thread::spawn(move || run_steps(&sh, &mut vec![], &steps, None)); }
    else { run_steps(sh, pending, &steps, None); }
}

fn btn_code(b: Button) -> Option<KeyCode> {
    Some(match b { Button::Left => KeyCode::BTN_LEFT, Button::Right => KeyCode::BTN_RIGHT, Button::Middle => KeyCode::BTN_MIDDLE,
        Button::X1 => KeyCode::BTN_SIDE, Button::X2 => KeyCode::BTN_EXTRA, _ => return None })
}
fn from_code(c: KeyCode) -> Option<Button> {
    [Button::Left, Button::Right, Button::Middle, Button::X1, Button::X2].into_iter().find(|b| btn_code(*b) == Some(c))
}
fn k(c: KeyCode, v: i32) -> InputEvent { InputEvent::new(EventType::KEY.0, c.0, v) }
fn rel(a: RelativeAxisCode, v: i32) -> InputEvent { InputEvent::new(EventType::RELATIVE.0, a.0, v) }

/// Traduz as primitivas do motor em eventos uinput. `orig` é o evento original (para `Out::Pass`).
fn to_events(sh: &Arc<Shared>, outs: Vec<Out>, orig: Option<InputEvent>) -> Vec<InputEvent> {
    let mut o = vec![];
    for out in outs {
        match out {
            Out::Pass => o.extend(orig),
            Out::Btn(b, d) => o.extend(btn_code(b).map(|c| k(c, d as i32))),
            Out::Tap(s) => send(sh, &mut o, seq(&s)),
            Out::KeyDown(s) => o.extend(keyseq::held_keys(&seq(&s)).iter().filter_map(|n| code(n)).map(|c| k(c, 1))),
            Out::KeyUp(s) => o.extend(keyseq::held_keys(&seq(&s)).iter().rev().filter_map(|n| code(n)).map(|c| k(c, 0))),
            Out::Media(m) => { let n = match m { MediaKey::VolUp => "volumeup", MediaKey::VolDown => "volumedown", MediaKey::Mute => "mute", MediaKey::PlayPause => "playpause", MediaKey::Next => "nextsong", MediaKey::Prev => "previoussong" };
                send(sh, &mut o, vec![Step::Down(n.into()), Step::Up(n.into())]); }
            // shortcut: atalhos padrão GNOME/KDE; trocar por IPC do compositor se o seu usar outros.
            Out::Window(w) => send(sh, &mut o, seq(match w { WindowOp::Close => "alt+f4", WindowOp::Maximize => "super+up", WindowOp::Minimize => "super+h", WindowOp::AlwaysOnTop => "alt+space" })),
            Out::Scroll(dx, dy) => o.extend([(RelativeAxisCode::REL_HWHEEL, dx), (RelativeAxisCode::REL_WHEEL, dy)].into_iter()
                .filter(|(_, v)| *v != 0).map(|(a, v)| rel(a, v))),
            Out::Run(cmd) => { let _ = std::process::Command::new("sh").arg("-c").arg(cmd).spawn(); }
            Out::RepeatStart(s) => {
                let stop = Arc::new(AtomicBool::new(false));
                if let Some(old) = sh.repeat.lock().unwrap().replace(stop.clone()) { old.store(true, Ordering::Relaxed); }
                let (sh, steps) = (sh.clone(), seq(&s));
                thread::spawn(move || while !stop.load(Ordering::Relaxed) {
                    run_steps(&sh, &mut vec![], &steps, Some(&stop));
                    if sleep_or_stop(REPEAT_MS, Some(&stop)) { break; }
                });
            }
            Out::ScrollRepeat(dx, dy) => {
                let stop = Arc::new(AtomicBool::new(false));
                if let Some(old) = sh.repeat.lock().unwrap().replace(stop.clone()) { old.store(true, Ordering::Relaxed); }
                let sh = sh.clone();
                thread::spawn(move || loop { // dorme antes de emitir: um toque curto não deve gerar rolagem extra
                    if sleep_or_stop(SCROLL_REPEAT_MS, Some(&stop)) { break; }
                    let ev: Vec<_> = [(RelativeAxisCode::REL_HWHEEL, dx), (RelativeAxisCode::REL_WHEEL, dy)].into_iter().filter(|(_, v)| *v != 0).map(|(a, v)| rel(a, v)).collect();
                    let _ = sh.out.lock().unwrap().emit(&ev);
                });
            }
            Out::RepeatStop => if let Some(s) = sh.repeat.lock().unwrap().take() { s.store(true, Ordering::Relaxed) },
        }
    }
    o
}

/// "Executar comando ao ativar o perfil": vem do config do próprio usuário, roda com as permissões dele. Não espera (mas colhe o processo).
fn run_hook(cmd: &str) {
    match std::process::Command::new("sh").args(["-c", cmd]).stdin(std::process::Stdio::null()).spawn() {
        Ok(mut ch) => { thread::spawn(move || { let _ = ch.wait(); }); }
        Err(e) => eprintln!("comando do perfil falhou: {e}"),
    }
}

/// Ponteiro absoluto que age como mouse: tablet do QEMU/VM, mesa digitalizadora em modo mouse. Telas touch (BTN_TOUCH) e canetas (BTN_TOOL_PEN) ficam de fora.
fn absolute_pointer(d: &Device) -> bool {
    let abs = d.supported_absolute_axes().is_some_and(|a| a.contains(AbsoluteAxisCode::ABS_X) && a.contains(AbsoluteAxisCode::ABS_Y));
    abs && d.supported_keys().is_some_and(|k| k.contains(KeyCode::BTN_LEFT) && !k.contains(KeyCode::BTN_TOUCH) && !k.contains(KeyCode::BTN_TOOL_PEN))
}

/// Dispositivo que o daemon captura: mouse relativo, ou ponteiro absoluto "de mouse".
fn wanted(d: &Device) -> bool {
    let abs = d.supported_absolute_axes().is_some_and(|a| a.contains(AbsoluteAxisCode::ABS_X) && a.contains(AbsoluteAxisCode::ABS_Y));
    let btn = d.supported_keys().is_some_and(|k| k.contains(KeyCode::BTN_LEFT));
    btn && if abs { absolute_pointer(d) } else { d.supported_relative_axes().is_some() }
}

/// Cópia do tablet só com os eixos absolutos (mesmos limites): a posição passa por aqui, os botões pelo mouse virtual, que é onde a ação mapeada sai.
/// Os botões existem só para o compositor tratar isto como ponteiro; nunca são emitidos aqui.
fn mirror_tablet(d: &Device) -> std::io::Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    [KeyCode::BTN_LEFT, KeyCode::BTN_RIGHT, KeyCode::BTN_MIDDLE].iter().for_each(|k| keys.insert(*k));
    let mut b = VirtualDevice::builder()?.name("exoinput virtual tablet").with_keys(&keys)?;
    for (axis, info) in d.get_absinfo()? { b = b.with_absolute_axis(&evdev::UinputAbsSetup::new(axis, info))?; }
    b.build()
}

/// Liga/desliga o Scroll Lock no motor, solta o que ficou preso e avisa as telas.
fn set_lock(sh: &Arc<Shared>, on: bool) {
    let (outs, byp) = { let mut e = sh.eng.lock().unwrap(); let o = e.set_lock(on); (o, e.bypass()) };
    sh.bypass.store(byp, Ordering::Relaxed);
    if !outs.is_empty() { let ev = to_events(sh, outs, None); if !ev.is_empty() { let _ = sh.out.lock().unwrap().emit(&ev); } }
    sh.hub.set_lock(on);
    eprintln!("Scroll Lock {}", if on { "ligado" } else { "desligado" });
}

/// Só observa um teclado (não captura): o único código que lê é o do Scroll Lock. `read_led`: no 1º teclado, parte do LED se já estiver aceso.
/// shortcut: conta as pressões em vez de ler o LED a cada vez; se outro programa mudar o LED (ex.: `{SCROLLLOCKON}`), o estado aqui desencontra até a próxima pressão.
fn watch_scroll_lock(mut dev: Device, sh: Arc<Shared>, read_led: bool) {
    if read_led && dev.get_led_state().is_ok_and(|l| l.contains(LedCode::LED_SCROLLL)) { set_lock(&sh, true); }
    loop {
        let evs: Vec<InputEvent> = match dev.fetch_events() { Ok(e) => e.collect(), Err(_) => return };
        for ev in evs {
            if ev.event_type() == EventType::KEY && ev.code() == KeyCode::KEY_SCROLLLOCK.0 && ev.value() == 1 {
                let on = !sh.eng.lock().unwrap().locked;
                set_lock(&sh, on);
            }
        }
    }
}

fn handle_device(mut dev: Device, sh: Arc<Shared>) {
    // cria a cópia antes de capturar: se falhar, o tablet continua livre para o sistema
    let mut tab = if absolute_pointer(&dev) { match mirror_tablet(&dev) { Ok(t) => Some(t), Err(e) => { eprintln!("tablet virtual falhou ({e}); {:?} fica livre", dev.name()); return; } } } else { None };
    if let Err(e) = dev.grab() { eprintln!("grab falhou: {e}"); return; }
    let mut acc = [0f32; 2]; // resto fracionário do movimento quando o cursor está lento
    let mut wacc = [0i32; 4]; // resto da roda escalada, em terços (eixos 8, 6, 11, 12)
    let mut last_wheel = [0u64; 2]; // última roda mapeada aceita (vertical, horizontal) para "ignorar repetidas"
    let mut sw = [false; 2]; // esquerdo/direito trocados desde o aperto (lembrado até soltar: mudar de perfil no meio não prende o botão)
    loop {
        let evs: Vec<InputEvent> = match dev.fetch_events() { Ok(e) => e.collect(), Err(e) => { eprintln!("device saiu: {e}"); return; } };
        let (mut o, mut abs) = (vec![], vec![]);
        let mut wheel_mapped = false;
        for ev in evs {
            let (t, c, v) = (ev.event_type(), ev.code(), ev.value());
            if t == EventType::SYNCHRONIZATION { continue; }
            if t == EventType::ABSOLUTE { abs.push(ev); continue; } // posição do tablet: passa direto para a cópia
            let byp = sh.bypass.load(Ordering::Relaxed); // Scroll Lock ligado (modo padrão): o XMBC não mexe em nada
            let (c, ev) = if t == EventType::KEY && (c == KeyCode::BTN_LEFT.0 || c == KeyCode::BTN_RIGHT.0) {
                let i = (c == KeyCode::BTN_RIGHT.0) as usize;
                if v == 1 { sw[i] = !byp && sh.eng.lock().unwrap().profile().opts.swap_buttons; }
                if sw[i] { let n = if i == 0 { KeyCode::BTN_RIGHT.0 } else { KeyCode::BTN_LEFT.0 }; (n, InputEvent::new(t.0, n, v)) } else { (c, ev) }
            } else { (c, ev) };
            if byp { o.push(ev); continue; } // (um botão trocado antes do Scroll Lock ainda solta o certo: `ev` já vem trocado)
            if t == EventType::KEY && v != 2 {
                if let Some(b) = from_code(KeyCode(c)) {
                    let outs = { let mut e = sh.eng.lock().unwrap(); let mut o = e.tick(now_ms()); announce(&sh, &e, b, v == 1); o.extend(e.handle(b, v == 1)); o }; // tick antes: o Held mede o tempo exato
                    o.extend(to_events(&sh, outs, Some(ev)));
                    continue;
                }
            }
            if t == EventType::KEY && v == 2 && from_code(KeyCode(c)).is_some() { continue; }
            if t == EventType::RELATIVE && (c == RelativeAxisCode::REL_WHEEL.0 || c == RelativeAxisCode::REL_HWHEEL.0) && v != 0 {
                // "Inverter rolagem" vale também para a roda MAPEADA (medido no XMBC): com ele ligado, girar para cima aciona o mapeamento de WheelDown
                let (press, release) = {
                    let mut eng = sh.eng.lock().unwrap();
                    let s = &eng.profile().scroll;
                    let inv = if c == RelativeAxisCode::REL_WHEEL.0 { s.invert } else { s.invert_h };
                    let b = match (c == RelativeAxisCode::REL_WHEEL.0, (v > 0) != inv) { (true, true) => Button::WheelUp, (true, false) => Button::WheelDown,
                        (false, true) => Button::WheelRight, (false, false) => Button::WheelLeft };
                    if eng.action_for(b) != Action::None { // roda mapeada: "ignorar rolagem repetida" descarta antes de qualquer efeito (camada, tecla...)
                        let horiz = c == RelativeAxisCode::REL_HWHEEL.0;
                        if let Some(ms) = eng.profile().opts.ignore_ms(horiz) {
                            let (i, now) = (horiz as usize, now_ms());
                            if now.saturating_sub(last_wheel[i]) < ms as u64 { wheel_mapped = true; continue; }
                            last_wheel[i] = now;
                        }
                    }
                    announce(&sh, &eng, b, true); announce(&sh, &eng, b, false); // a UI segura o brilho por um instante
                    (eng.handle(b, true), eng.handle(b, false)) // roda não tem "soltar"
                };
                // roda com "bloquear" desligado: o giro original passa uma vez só (o Pass do soltar sai)
                let release: Vec<Out> = release.into_iter().filter(|x| *x != Out::Pass).collect();
                if press != [Out::Pass] { wheel_mapped = true; o.extend(to_events(&sh, [press, release].concat(), Some(ev))); continue; }
            }
            // eventos hi-res duplicam o wheel; somem junto com o mapeado
            if wheel_mapped && t == EventType::RELATIVE && (c == 11 || c == 12) { continue; }
            if t == EventType::RELATIVE && (c == RelativeAxisCode::REL_X.0 || c == RelativeAxisCode::REL_Y.0) {
                let (outs, f) = { let mut e = sh.eng.lock().unwrap(); (e.moved(if c == RelativeAxisCode::REL_X.0 { v } else { 0 }, if c == RelativeAxisCode::REL_Y.0 { v } else { 0 }), e.speed()) }; // "mover" do chord/held + velocidade
                if !outs.is_empty() { o.extend(to_events(&sh, outs, None)); }
                if f != 1.0 {
                    let i = (c == RelativeAxisCode::REL_Y.0) as usize;
                    let x = v as f32 * f + acc[i];
                    let whole = x.trunc();
                    acc[i] = x - whole;
                    o.push(InputEvent::new(t.0, c, whole as i32));
                    continue;
                }
            }
            // roda sem mapeamento: inverte e escala conforme a aba Scrolling (giro inteiro e hi-res andam juntos)
            if t == EventType::RELATIVE && matches!(c, 6 | 8 | 11 | 12) {
                let i = [8, 6, 11, 12].iter().position(|x| *x == c).unwrap();
                let n = sh.eng.lock().unwrap().profile().scroll.pass(c == 6 || c == 12, v, &mut wacc[i]);
                if n != 0 { o.push(InputEvent::new(t.0, c, n)); }
                continue;
            }
            o.push(ev);
        }
        if let (Some(t), false) = (tab.as_mut(), abs.is_empty()) { let _ = t.emit(&abs); } // posição antes do botão: o clique cai onde o cursor está
        if !o.is_empty() { let _ = sh.out.lock().unwrap().emit(&o); }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    exoinput_core::migrate_old_config();
    let path = std::env::args().nth(1).ok_or("uso: exoinput <config.toml>")?;
    let cfg = Config::from_toml(&std::fs::read_to_string(&path)?)?;

    let mut keys = AttributeSet::<KeyCode>::new();
    (1..0x2ff).for_each(|c| keys.insert(KeyCode(c)));
    let mut rels = AttributeSet::<RelativeAxisCode>::new();
    [0, 1, 6, 8, 11, 12].iter().for_each(|c| rels.insert(RelativeAxisCode(*c)));
    let out = VirtualDevice::builder()?.name("exoinput virtual mouse").with_keys(&keys)?.with_relative_axes(&rels)?.build()?;
    let sh = Arc::new(Shared { eng: Mutex::new(Engine::new(cfg)), out: Mutex::new(out), repeat: Mutex::new(None), bypass: AtomicBool::new(false), hub: hub::Hub::start() });

    let s2 = sh.clone();
    let by = sh.eng.lock().unwrap().cfg.profile_by;
    thread::spawn(move || {
        let mut last: Option<String> = None;
        let mtime = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut seen = mtime();
        loop {
            // "Aplicar" na UI (ou editar o arquivo à mão) = recarregar. Config inválida: fica a anterior. O estado dos botões apertados é mantido.
            if mtime() != seen {
                seen = mtime();
                match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| Config::from_toml(&s).map_err(|e| e.to_string())) {
                    Ok(c) => { let byp = { let mut e = s2.eng.lock().unwrap(); e.set_config(c); e.bypass() }; s2.bypass.store(byp, Ordering::Relaxed); eprintln!("config recarregada"); s2.hub.send(&Live::Reload(true)); }
                    Err(e) => { eprintln!("config NÃO recarregada (continua a anterior): {e}"); s2.hub.send(&Live::Reload(false)); }
                }
            }
            let w = if by == ProfileBy::Cursor { watcher::at_cursor() } else { watcher::focused() };
            // sem janela em foco (ou foco ilegível) = perfil Default; manter o da janela anterior deixava o perfil de um app já fechado valendo
            let (name, cmd) = { let mut e = s2.eng.lock().unwrap(); e.set_window(w.unwrap_or_default()); s2.hub.set_profile(e.profile_name()); (e.profile_name().to_string(), e.profile().opts.run_command.clone()) };
            if last.as_deref() != Some(&name) {
                last = Some(name);
                if let Some(c) = cmd.filter(|c| !c.trim().is_empty()) { run_hook(&c); }
            }
            thread::sleep(Duration::from_millis(150));
        }
    });

    // Relógio do motor (chord: "soltar após N ms"). shortcut: poll de 20 ms, erro de até 20 ms no tempo.
    let s3 = sh.clone();
    thread::spawn(move || loop {
        let outs = s3.eng.lock().unwrap().tick(now_ms());
        if !outs.is_empty() {
            let ev = to_events(&s3, outs, None);
            if !ev.is_empty() { let _ = s3.out.lock().unwrap().emit(&ev); }
        }
        thread::sleep(Duration::from_millis(20));
    });

    // Hotplug: reenumera a cada 2s. shortcut: polling em vez de monitor udev (sem dependência extra); trocar se o custo importar.
    let live: Arc<Mutex<HashSet<PathBuf>>> = Default::default();
    let kbds: Arc<Mutex<HashSet<PathBuf>>> = Default::default();
    let first_kbd = AtomicBool::new(true);
    loop {
        for (p, d) in evdev::enumerate() {
            // teclado com Scroll Lock (nunca um dispositivo nosso): só observado
            if d.supported_keys().is_some_and(|k| k.contains(KeyCode::KEY_SCROLLLOCK)) && !d.name().is_some_and(|n| n.contains("exoinput")) && !wanted(&d) && kbds.lock().unwrap().insert(p.clone()) {
                let (s, l, read) = (sh.clone(), kbds.clone(), first_kbd.swap(false, Ordering::Relaxed));
                thread::spawn(move || { watch_scroll_lock(d, s, read); l.lock().unwrap().remove(&p); });
                continue;
            }
            if !wanted(&d) || d.name().is_some_and(|n| n.contains("exoinput")) { continue; }
            if !live.lock().unwrap().insert(p.clone()) { continue; }
            eprintln!("capturando {} ({:?})", d.name().unwrap_or("?"), p);
            let (s, l) = (sh.clone(), live.clone());
            thread::spawn(move || { handle_device(d, s); l.lock().unwrap().remove(&p); });
        }
        thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Todo nome que o parser de teclas pode produzir tem de existir no evdev: senão a tecla some em silêncio.
    #[test]
    fn every_keyseq_name_is_a_real_evdev_key() {
        for n in keyseq::all_names() { assert!(code(&n).is_some(), "{n} não é tecla do evdev"); }
        assert_eq!(code("btn_left"), Some(KeyCode::BTN_LEFT));
        assert_eq!(code("leftctrl"), Some(KeyCode::KEY_LEFTCTRL));
    }
}
