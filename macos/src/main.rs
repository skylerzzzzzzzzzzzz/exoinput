//! Backend macOS: CGEventTap + CGEvent::post. NÃO COMPILADO/TESTADO (escrito num host Windows).
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    mac::run()
}

#[cfg(target_os = "macos")]
mod mac {
    use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
    use core_graphics::event::*;
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    use core_graphics::geometry::CGPoint;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::{thread, time::Duration};
    use xmbc_core::*;

    // Marca eventos injetados por nós para o tap não reprocessá-los (loop infinito).
    const MAGIC: i64 = 0x584D4243;
    const REPEAT_MS: u64 = 50; // mesmo intervalo do backend Linux

    // Estado global: o callback do tap é Fn + 'static e as threads de repeat precisam enxergá-lo.
    static REPEAT: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
    static DRAG: Mutex<Option<CGEventType>> = Mutex::new(None); // botão injetado preso -> mouseMoved vira *Dragged
    static MOVE: Mutex<([f64; 2], [f32; 2])> = Mutex::new(([0.; 2], [0.; 2])); // última posição, resto fracionário

    extern "C" {
        fn CGEventPost(tap: u32, ev: *mut c_void);
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::args().nth(1).ok_or("uso: xmbc <config.toml>")?;
        let eng = Mutex::new(Engine::new(Config::from_toml(&std::fs::read_to_string(path)?)?));
        use CGEventType::*;
        let types = vec![
            OtherMouseDown, OtherMouseUp, LeftMouseDown, LeftMouseUp, RightMouseDown, RightMouseUp, ScrollWheel,
            MouseMoved, LeftMouseDragged, RightMouseDragged, OtherMouseDragged,
        ];
        let tap = CGEventTap::new(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            types,
            move |_, t, ev| {
                if ev.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA) == MAGIC { return Some(ev.clone()); }
                if matches!(t, MouseMoved | LeftMouseDragged | RightMouseDragged | OtherMouseDragged) {
                    scale_move(t, ev, eng.lock().unwrap().speed());
                    return Some(ev.clone());
                }
                let (btn, down) = match t {
                    LeftMouseDown => (Some(Button::Left), true),
                    LeftMouseUp => (Some(Button::Left), false),
                    RightMouseDown => (Some(Button::Right), true),
                    RightMouseUp => (Some(Button::Right), false),
                    OtherMouseDown | OtherMouseUp => (
                        match ev.get_integer_value_field(EventField::MOUSE_EVENT_BUTTON_NUMBER) {
                            2 => Some(Button::Middle), 3 => Some(Button::X1), 4 => Some(Button::X2), _ => None,
                        },
                        matches!(t, OtherMouseDown),
                    ),
                    ScrollWheel => {
                        // shortcut: só o eixo vertical/horizontal dominante em linhas; trackpad dispara várias vezes.
                        let dy = ev.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_1);
                        let dx = ev.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_2);
                        (
                            if dy > 0 { Some(Button::WheelUp) } else if dy < 0 { Some(Button::WheelDown) }
                            else if dx > 0 { Some(Button::WheelLeft) } else if dx < 0 { Some(Button::WheelRight) } else { None },
                            true,
                        )
                    }
                    _ => (None, true),
                };
                let Some(b) = btn else { return Some(ev.clone()) };
                let wheel = matches!(b, Button::WheelUp | Button::WheelDown | Button::WheelLeft | Button::WheelRight);
                let mut e = eng.lock().unwrap();
                // shortcut: sem rastrear mudança de foco, consulta a cada aperto; trocar por observer se pesar.
                if down { if let Some(w) = focused() { e.set_window(w); } }
                let mut outs = e.handle(b, down);
                if wheel { outs.extend(e.handle(b, false)); } // roda não tem "soltar"
                drop(e);
                let pass = outs.contains(&Out::Pass);
                exec(outs);
                if pass { Some(ev.clone()) } else { None }
            },
        )
        .map_err(|_| "falha ao criar o event tap: conceda Accessibility e Input Monitoring (ver README)")?;

        let src = tap.mach_port.create_runloop_source(0).map_err(|_| "runloop source")?;
        CFRunLoop::get_current().add_source(&src, unsafe { kCFRunLoopCommonModes });
        tap.enable();
        CFRunLoop::run_current();
        Ok(())
    }

    /// Velocidade do cursor: reposiciona = última posição + delta*fator (com resto fracionário, como no Linux).
    /// shortcut: sem limitar à borda da tela nem multi-monitor; usa DELTA_X/Y inteiros do evento.
    fn scale_move(t: CGEventType, ev: &CGEvent, f: f32) {
        if t == CGEventType::MouseMoved { if let Some(d) = *DRAG.lock().unwrap() { ev.set_type(d); } }
        let mut m = MOVE.lock().unwrap();
        let p = ev.location();
        if f == 1.0 { *m = ([p.x, p.y], [0.; 2]); return; }
        let mut pos = m.0;
        for (i, field) in [EventField::MOUSE_EVENT_DELTA_X, EventField::MOUSE_EVENT_DELTA_Y].into_iter().enumerate() {
            let x = ev.get_integer_value_field(field) as f32 * f + m.1[i];
            let whole = x.trunc();
            m.1[i] = x - whole;
            pos[i] += whole as f64;
            ev.set_integer_value_field(field, whole as i64);
        }
        m.0 = pos;
        ev.set_location(CGPoint::new(pos[0], pos[1]));
    }

    /// Executa as primitivas do motor. `Out::Pass` é tratado pelo chamador (devolve o evento original).
    fn exec(outs: Vec<Out>) {
        let mut clicks = 0; // DoubleClick = down/up/down/up precisa de click-state 1,1,2,2
        for o in outs {
            match o {
                Out::Pass => {}
                Out::Btn(b, d) => { if d { clicks += 1 } btn(b, d, clicks.max(1)) }
                Out::Tap(s) => keys(&s, &[true, false]),
                Out::KeyDown(s) => keys(&s, &[true]),
                Out::KeyUp(s) => keys(&s, &[false]),
                Out::Media(m) => media(m),
                Out::Window(op) => match op {
                    WindowOp::Minimize => keys("cmd+m", &[true, false]),
                    WindowOp::Close => keys("cmd+w", &[true, false]),
                    // shortcut: "maximizar" = tela cheia via atalho; zoom real exige Accessibility API.
                    WindowOp::Maximize => keys("ctrl+cmd+f", &[true, false]),
                    WindowOp::AlwaysOnTop => eprintln!("AlwaysOnTop: sem equivalente no macOS"),
                },
                Out::Scroll(dx, dy) => {
                    if let Ok(e) = CGEvent::new_scroll_event(source(), ScrollEventUnit::LINE, 2, dy, dx, 0) { post(e) }
                }
                Out::Run(c) => { let _ = std::process::Command::new("sh").arg("-c").arg(c).spawn(); }
                Out::RepeatStart(s) => {
                    let stop = Arc::new(AtomicBool::new(false));
                    if let Some(old) = REPEAT.lock().unwrap().replace(stop.clone()) { old.store(true, Ordering::Relaxed); }
                    thread::spawn(move || while !stop.load(Ordering::Relaxed) {
                        keys(&s, &[true, false]);
                        thread::sleep(Duration::from_millis(REPEAT_MS));
                    });
                }
                Out::RepeatStop => if let Some(s) = REPEAT.lock().unwrap().take() { s.store(true, Ordering::Relaxed) },
            }
        }
    }

    fn source() -> CGEventSource { CGEventSource::new(CGEventSourceStateID::HIDSystemState).unwrap() }

    fn post(ev: CGEvent) {
        ev.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, MAGIC);
        ev.post(CGEventTapLocation::HID);
    }

    fn cursor() -> CGPoint { CGEvent::new(source()).map(|e| e.location()).unwrap_or(CGPoint::new(0., 0.)) }

    fn btn(b: Button, down: bool, count: i64) {
        use CGEventType::*;
        let (dt, ut, drag, mb, n) = match b {
            Button::Left => (LeftMouseDown, LeftMouseUp, LeftMouseDragged, CGMouseButton::Left, 0),
            Button::Right => (RightMouseDown, RightMouseUp, RightMouseDragged, CGMouseButton::Right, 1),
            Button::Middle => (OtherMouseDown, OtherMouseUp, OtherMouseDragged, CGMouseButton::Center, 2),
            Button::X1 => (OtherMouseDown, OtherMouseUp, OtherMouseDragged, CGMouseButton::Center, 3),
            Button::X2 => (OtherMouseDown, OtherMouseUp, OtherMouseDragged, CGMouseButton::Center, 4),
            _ => return, // roda como "clique" não faz sentido
        };
        // shortcut: um único botão preso por vez (o último vence); suficiente para click-drag.
        *DRAG.lock().unwrap() = if down { Some(drag) } else { None };
        if let Ok(e) = CGEvent::new_mouse_event(source(), if down { dt } else { ut }, cursor(), mb) {
            e.set_integer_value_field(EventField::MOUSE_EVENT_BUTTON_NUMBER, n);
            e.set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, count);
            post(e);
        }
    }

    /// `phases`: true = tecla desce, false = sobe.
    fn keys(spec: &str, phases: &[bool]) {
        let Some((code, flags)) = parse_keys(spec) else { eprintln!("tecla inválida: {spec}"); return };
        for &down in phases {
            if let Ok(e) = CGEvent::new_keyboard_event(source(), code, down) {
                e.set_flags(flags);
                post(e);
            }
        }
    }

    /// "ctrl+shift+c" -> (keycode ANSI, flags). Último token é a tecla.
    pub fn parse_keys(spec: &str) -> Option<(u16, CGEventFlags)> {
        let mut flags = CGEventFlags::empty();
        let mut code = None;
        for t in spec.split('+').map(|s| s.trim().to_lowercase()) {
            match t.as_str() {
                "ctrl" | "control" => flags |= CGEventFlags::CGEventFlagControl,
                "alt" | "opt" | "option" => flags |= CGEventFlags::CGEventFlagAlternate,
                "shift" => flags |= CGEventFlags::CGEventFlagShift,
                "cmd" | "command" | "meta" | "super" => flags |= CGEventFlags::CGEventFlagCommand,
                k => code = Some(keycode(k)?),
            }
        }
        code.map(|c| (c, flags))
    }

    // shortcut: só layout ANSI/US; layouts diferentes mudam as teclas de letra. Upgrade: UCKeyTranslate.
    fn keycode(k: &str) -> Option<u16> {
        const T: &[(&str, u16)] = &[
            ("a", 0), ("s", 1), ("d", 2), ("f", 3), ("h", 4), ("g", 5), ("z", 6), ("x", 7), ("c", 8), ("v", 9),
            ("b", 11), ("q", 12), ("w", 13), ("e", 14), ("r", 15), ("y", 16), ("t", 17),
            ("1", 18), ("2", 19), ("3", 20), ("4", 21), ("6", 22), ("5", 23), ("=", 24), ("9", 25), ("7", 26),
            ("-", 27), ("8", 28), ("0", 29), ("]", 30), ("o", 31), ("u", 32), ("[", 33), ("i", 34), ("p", 35),
            ("enter", 36), ("return", 36), ("l", 37), ("j", 38), ("'", 39), ("k", 40), (";", 41), ("\\", 42),
            (",", 43), ("/", 44), ("n", 45), (".", 47), ("m", 46), ("tab", 48), ("space", 49), ("`", 50),
            ("backspace", 51), ("escape", 53), ("esc", 53), ("delete", 117),
            ("f5", 96), ("f6", 97), ("f7", 98), ("f3", 99), ("f8", 100), ("f9", 101), ("f11", 103), ("f10", 109),
            ("f12", 111), ("home", 115), ("pageup", 116), ("f4", 118), ("end", 119), ("f2", 120),
            ("pagedown", 121), ("f1", 122), ("left", 123), ("right", 124), ("down", 125), ("up", 126),
        ];
        T.iter().find(|(n, _)| *n == k).map(|(_, c)| *c)
    }

    fn media(m: MediaKey) {
        use objc2_app_kit::{NSEvent, NSEventType};
        use objc2_foundation::CGPoint as P; // mesmo layout do CGPoint
        let nx = match m {
            MediaKey::VolUp => 0, MediaKey::VolDown => 1, MediaKey::Mute => 7,
            MediaKey::PlayPause => 16, MediaKey::Next => 17, MediaKey::Prev => 18,
        };
        for down in [true, false] {
            let data1 = (nx << 16) | ((if down { 0xA } else { 0xB }) << 8);
            let ev = unsafe {
                NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
                    NSEventType::SystemDefined, P { x: 0., y: 0. }, objc2_app_kit::NSEventModifierFlags(if down { 0xA00 } else { 0xB00 }),
                    0.0, 0, None, 8, data1, -1,
                )
            };
            if let Some(ev) = ev {
                // Não passa por post(): CGEvent é do NSEvent; o tap ignora de qualquer forma (tipo 14 não assinado).
                if let Some(cg) = unsafe { ev.CGEvent() } { unsafe { CGEventPost(0, cg as *mut c_void) } }
            }
        }
    }

    /// Janela em foco: app da frente via NSWorkspace; título = 1º janela layer 0 do mesmo pid.
    fn focused() -> Option<WindowInfo> {
        use core_foundation::base::TCFType;
        use core_foundation::dictionary::CFDictionary;
        use core_foundation::number::CFNumber;
        use core_foundation::string::CFString;
        use core_graphics::window::*;
        let app = unsafe { objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()? };
        let pid = unsafe { app.processIdentifier() } as i64;
        let mut w = WindowInfo {
            process: unsafe { app.localizedName() }.map(|s| s.to_string()).unwrap_or_default(),
            class: unsafe { app.bundleIdentifier() }.map(|s| s.to_string()).unwrap_or_default(),
            title: String::new(),
        };
        // Título vem vazio sem permissão de Screen Recording (macOS 10.15+).
        let list = copy_window_info(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID)?;
        for item in list.iter() {
            let d = unsafe { CFDictionary::<*const c_void, *const c_void>::wrap_under_get_rule(*item as _) };
            let get = |k: core_foundation::string::CFStringRef| d.find(k as *const c_void).map(|v| *v);
            let num = |k| get(k).and_then(|v| unsafe { CFNumber::wrap_under_get_rule(v as _) }.to_i64());
            if num(unsafe { kCGWindowOwnerPID }) == Some(pid) && num(unsafe { kCGWindowLayer }) == Some(0) {
                if let Some(t) = get(unsafe { kCGWindowName }) {
                    w.title = unsafe { CFString::wrap_under_get_rule(t as _) }.to_string();
                }
                break;
            }
        }
        Some(w)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn keys_parse() {
            let (c, f) = parse_keys("ctrl+c").unwrap();
            assert_eq!(c, 8);
            assert!(f.contains(CGEventFlags::CGEventFlagControl));
            assert!(parse_keys("ctrl+nope").is_none());
        }
    }
}
