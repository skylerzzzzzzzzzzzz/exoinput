//! Sintaxe de teclas simuladas do XMBC -> passos. Exemplos (do texto de ajuda do próprio XMBC): `{ALT}{F4}`, `{CTRL}A{CTRL}S`,
//! `{CTRL}bmy text{CTRL}b`, `{HOLDMS:50}r`, `{PRESS}abc{WAITMS100}{RELEASE}cba`. Também aceita o formato antigo do exoinput: `ctrl+c`.
//! Os nomes de tecla são sufixos de nome do evdev (`leftctrl`, `a`, `f4`, `btn_left`): o daemon só prefixa `KEY_`.
//! Modificador (`{CTRL}`...) vale só para a PRÓXIMA tecla (doc do XMBC). Maiúscula não vira Shift (o XMBC diz "CTRL+a" para `{CTRL}A`).
//! shortcut: sem {LAYER:..}, {RUN..}, {MSET..}/{MADD..}, {LOCK..}, {SC:n}/{VKC:n}, {CB:..}, {OD}/{OU}/{OR}: viram `unknown`; trocar se alguém precisar.

#[derive(Debug, Clone, PartialEq)]
pub enum Step { Down(String), Up(String), Wait(u32), Wheel(i32, i32) }

#[derive(Debug, Default, PartialEq)]
pub struct Parsed { pub steps: Vec<Step>, /// tags/caracteres que não entendi (o daemon registra no log, a GUI mostra em vermelho)
    pub unknown: Vec<String> }

const MODS: [(&str, &str); 9] = [("ctrl", "leftctrl"), ("rctrl", "rightctrl"), ("alt", "leftalt"), ("ralt", "rightalt"), ("shift", "leftshift"),
    ("rshift", "rightshift"), ("lwin", "leftmeta"), ("rwin", "rightmeta"), ("apps", "compose")];
const NAMED: [(&str, &str); 50] = [("del", "delete"), ("ins", "insert"), ("pgup", "pageup"), ("pgdn", "pagedown"), ("home", "home"), ("end", "end"),
    ("return", "enter"), ("enter", "enter"), ("escape", "esc"), ("esc", "esc"), ("backspace", "backspace"), ("tab", "tab"), ("prtscn", "sysrq"),
    ("pause", "pause"), ("break", "pause"), ("ctrlbreak", "pause"), ("space", "space"), ("capslock", "capslock"), ("numlock", "numlock"),
    ("scrolllock", "scrolllock"), ("up", "up"), ("down", "down"), ("left", "left"), ("right", "right"),
    ("num+", "kpplus"), ("num-", "kpminus"), ("num.", "kpdot"), ("num/", "kpslash"), ("num*", "kpasterisk"), ("numenter", "kpenter"),
    ("mediaplay", "playpause"), ("mediastop", "stopcd"), ("medianext", "nextsong"), ("mediaprev", "previoussong"),
    ("vol+", "volumeup"), ("vol-", "volumedown"), ("mute", "mute"), ("back", "back"), ("forward", "forward"), ("refresh", "refresh"),
    ("stop", "stop"), ("webhome", "homepage"), ("search", "search"), ("favorites", "favorites"), ("brightness+", "brightnessup"), ("brightness-", "brightnessdown"),
    ("lmb", "btn_left"), ("rmb", "btn_right"), ("mmb", "btn_middle"), ("mb4", "btn_side")];
const PUNCT: [(char, &str); 11] = [('.', "dot"), (',', "comma"), ('-', "minus"), ('=', "equal"), ('/', "slash"), (';', "semicolon"), ('\'', "apostrophe"),
    ('\\', "backslash"), ('[', "leftbrace"), (']', "rightbrace"), ('`', "grave")];

/// Nome de tecla (já em minúsculas, sem chaves) -> sufixo evdev. `None` = não conheço.
fn key(n: &str) -> Option<String> {
    if let Some((_, v)) = MODS.iter().chain(NAMED.iter()).find(|(k, _)| *k == n) { return Some((*v).into()); }
    if n == "mb5" || n == "xmb2" { return Some("btn_extra".into()); }
    if n == "xmb1" { return Some("btn_side".into()); }
    if let Some(d) = n.strip_prefix("num").filter(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit()) { return Some(format!("kp{d}")); }
    if let Some(f) = n.strip_prefix('f').and_then(|d| d.parse::<u8>().ok()).filter(|d| (1..=24).contains(d)) { return Some(format!("f{f}")); }
    let mut c = n.chars();
    match (c.next(), c.next()) { (Some(ch), None) if ch.is_ascii_alphanumeric() => Some(ch.to_string()), _ => None }
}
fn is_mod(evdev_name: &str) -> bool { MODS.iter().any(|(_, v)| *v == evdev_name) }

/// Todos os nomes que o parser pode devolver (o daemon testa que cada um vira um código de tecla real).
pub fn all_names() -> Vec<String> {
    let mut v: Vec<String> = MODS.iter().chain(NAMED.iter()).map(|(_, n)| (*n).to_string()).collect();
    v.extend(["btn_extra".into(), "volumeup".into()]);
    v.extend(PUNCT.iter().map(|(_, n)| (*n).to_string()));
    v.extend((b'a'..=b'z').chain(b'0'..=b'9').map(|c| (c as char).to_string()));
    v.extend((1..=24).map(|n| format!("f{n}")));
    v.extend((0..=9).map(|n| format!("kp{n}")));
    v.sort(); v.dedup(); v
}

struct B { steps: Vec<Step>, mods: Vec<String> }
impl B {
    /// Tecla com os modificadores pendentes à volta (valem só para ela).
    fn tap(&mut self, k: &str, hold_ms: u32) {
        let m = std::mem::take(&mut self.mods);
        self.steps.extend(m.iter().map(|x| Step::Down(x.clone())));
        self.steps.push(Step::Down(k.into()));
        if hold_ms > 0 { self.steps.push(Step::Wait(hold_ms)); }
        self.steps.push(Step::Up(k.into()));
        self.steps.extend(m.iter().rev().map(|x| Step::Up(x.clone())));
    }
}

pub fn parse(s: &str) -> Parsed {
    let mut p = Parsed::default();
    let t = s.trim();
    // formato antigo do exoinput: "ctrl+c", sem chaves. Um "+" sozinho é o caractere "+", não um separador.
    if !t.contains('{') && t.len() > 1 && t.contains('+') && !t.starts_with('+') && !t.ends_with('+') {
        let ks: Vec<String> = t.split('+').filter_map(|x| { let k = key(&x.trim().to_lowercase()).or_else(|| match x.trim().to_lowercase().as_str() { "super" | "win" | "meta" => Some("leftmeta".into()), _ => None }); if k.is_none() { p.unknown.push(x.into()); } k }).collect();
        p.steps = ks.iter().map(|k| Step::Down(k.clone())).chain(ks.iter().rev().map(|k| Step::Up(k.clone()))).collect();
        return p;
    }
    // um nome só ("enter", "f5", "esc") continua sendo a tecla, e não as letras e-n-t-e-r (compatível com o formato antigo)
    if !t.contains('{') && t.len() > 1 {
        if let Some(k) = key(&t.to_lowercase()).or_else(|| matches!(t.to_lowercase().as_str(), "super" | "win" | "meta").then(|| "leftmeta".to_string())) {
            let mut b = B { steps: vec![], mods: vec![] }; b.tap(&k, 0); p.steps = b.steps; return p;
        }
    }
    let mut b = B { steps: vec![], mods: vec![] };
    let mut hold = 0u32;     // {HOLDMS:n}: vale para a próxima tecla
    let mut press: Option<bool> = None; // {PRESS} / {RELEASE}: modo que vale para TODAS as teclas seguintes (o exemplo `{PRESS}abc` do XMBC aperta as três); shortcut: até o fim ou até a tag oposta, não medido
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '{' {
            let mut tag = String::new();
            let mut closed = false;
            for d in it.by_ref() { if d == '}' { closed = true; break; } tag.push(d); }
            if !closed { p.unknown.push(format!("{{{tag}")); break; }
            let low = tag.trim().to_lowercase();
            let (name, arg) = match low.split_once(':') { Some((a, b)) => (a.to_string(), b.to_string()), None => {
                // `{WAITMS100}` sem dois-pontos (assim está no exemplo do XMBC)
                let digits = low.trim_start_matches(|c: char| !c.is_ascii_digit()).len();
                if digits > 0 && (low.starts_with("waitms") || low.starts_with("holdms")) { (low[..low.len() - digits].to_string(), low[low.len() - digits..].to_string()) } else { (low.clone(), String::new()) } } };
            match name.as_str() {
                "waitms" => match arg.split_once('-') { // {WAITMS:x-y}: atraso aleatório; sem gerador aqui, usa a média
                    Some((x, y)) => match (x.parse::<u32>(), y.parse::<u32>()) { (Ok(x), Ok(y)) => p.steps.push(Step::Wait((x + y) / 2)), _ => p.unknown.push(tag) },
                    None => match arg.parse() { Ok(n) => p.steps.push(Step::Wait(n)), _ => p.unknown.push(tag) } },
                "wait" => match arg.parse::<u32>() { Ok(n) => p.steps.push(Step::Wait(n.saturating_mul(1000))), _ => p.unknown.push(tag) },
                "holdms" => match arg.parse() { Ok(n) => hold = n, _ => p.unknown.push(tag) },
                "hold" => match arg.parse::<u32>() { Ok(n) => hold = n.saturating_mul(1000), _ => p.unknown.push(tag) },
                "press" => press = Some(true), "release" => press = Some(false),
                "clear" => b.mods.clear(),
                "mwup" => p.steps.push(Step::Wheel(0, 1)), "mwdn" => p.steps.push(Step::Wheel(0, -1)),
                "tiltl" => p.steps.push(Step::Wheel(-1, 0)), "tiltr" => p.steps.push(Step::Wheel(1, 0)),
                n if n.len() == 4 && n.ends_with(['d', 'u']) && matches!(&n[..3], "lmb" | "rmb" | "mmb" | "mb4" | "mb5") => { // {LMBD} {LMBU}...
                    let k = key(&n[..3]).unwrap_or_else(|| "btn_extra".into());
                    p.steps.push(if n.ends_with('d') { Step::Down(k) } else { Step::Up(k) });
                }
                n => match key(n) {
                    Some(k) if is_mod(&k) && press.is_none() => b.mods.push(k),
                    Some(k) => match press {
                        Some(true) => p.steps.push(Step::Down(k)), Some(false) => p.steps.push(Step::Up(k)),
                        None => { b.steps.append(&mut p.steps); b.tap(&k, std::mem::take(&mut hold)); p.steps = std::mem::take(&mut b.steps); }
                    },
                    None => p.unknown.push(tag),
                },
            }
            continue;
        }
        let ch = c.to_ascii_lowercase();
        let k = if ch == ' ' { Some("space".to_string()) } else if let Some((_, n)) = PUNCT.iter().find(|(x, _)| *x == ch) { Some((*n).into()) } else { key(&ch.to_string()) };
        match k {
            Some(k) => match press {
                Some(true) => p.steps.push(Step::Down(k)), Some(false) => p.steps.push(Step::Up(k)),
                None => { b.steps.append(&mut p.steps); b.tap(&k, std::mem::take(&mut hold)); p.steps = std::mem::take(&mut b.steps); }
            },
            None => p.unknown.push(c.to_string()),
        }
    }
    p
}

/// Teclas que ficam apertadas no método "During" (segurar enquanto o botão está preso): as descidas, sem repetição, na ordem.
pub fn held_keys(steps: &[Step]) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for s in steps { if let Step::Down(k) = s { if !v.contains(k) { v.push(k.clone()); } } }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use Step::*;
    fn d(s: &str) -> Step { Down(s.into()) }
    fn u(s: &str) -> Step { Up(s.into()) }

    #[test]
    fn xmbc_examples_from_its_own_help_text() {
        assert_eq!(parse("{ALT}{F4}").steps, vec![d("leftalt"), d("f4"), u("f4"), u("leftalt")]);
        assert_eq!(parse("A").steps, parse("a").steps);                                // medido no XMBC (exp_inv_shift.py shift): `A` manda só a tecla A, sem Shift
        assert_eq!(parse("{CTRL}A{CTRL}S").steps, vec![d("leftctrl"), d("a"), u("a"), u("leftctrl"), d("leftctrl"), d("s"), u("s"), u("leftctrl")]);
        assert_eq!(parse("{HOLDMS:50}r").steps, vec![d("r"), Wait(50), u("r")]);
        assert_eq!(parse("{PRESS}abc{WAITMS100}{RELEASE}cba").steps, vec![d("a"), d("b"), d("c"), Wait(100), u("c"), u("b"), u("a")]);
        let w = parse("{CTRL}bmy text{CTRL}b").steps; // modificador só na tecla seguinte: "my text" sai sem Ctrl
        assert_eq!(&w[..4], &[d("leftctrl"), d("b"), u("b"), u("leftctrl")]);
        assert!(w.len() == 4 + 7 * 2 + 4 && w.contains(&d("space")) && !w[4..18].contains(&d("leftctrl")));
    }

    #[test]
    fn old_format_and_plain_names_keep_working() {
        assert_eq!(parse("ctrl+c").steps, vec![d("leftctrl"), d("c"), u("c"), u("leftctrl")]);
        assert_eq!(parse("super+up").steps, vec![d("leftmeta"), d("up"), u("up"), u("leftmeta")]);
        assert_eq!(parse("enter").steps, vec![d("enter"), u("enter")]);   // não vira e-n-t-e-r
        assert_eq!(parse("a").steps, vec![d("a"), u("a")]);
        assert_eq!(parse("+").steps, vec![]);                              // "+" sozinho: sem tecla própria aqui, mas sem lixo
        assert_eq!(parse("+").unknown, vec!["+"]);
        assert_eq!(parse("ab").steps.len(), 4);                            // texto simples: duas teclas
    }

    #[test]
    fn unknown_tags_are_reported_not_silently_dropped() {
        let p = parse("{LAYER:2}{BOGUS}{WAITMS:x}{CTRL");
        assert!(p.steps.is_empty());
        assert_eq!(p.unknown, vec!["LAYER:2", "BOGUS", "WAITMS:x", "{CTRL"]);
        assert_eq!(parse("é").unknown, vec!["é"]);
    }

    #[test]
    fn mouse_wheel_and_numpad_tags() {
        assert_eq!(parse("{LMB}").steps, vec![d("btn_left"), u("btn_left")]);
        assert_eq!(parse("{RMBD}{RMBU}").steps, vec![d("btn_right"), u("btn_right")]);
        assert_eq!(parse("{MWUP}{TILTL}").steps, vec![Wheel(0, 1), Wheel(-1, 0)]);
        assert_eq!(parse("{NUM5}{NUM+}").steps, vec![d("kp5"), u("kp5"), d("kpplus"), u("kpplus")]);
        assert_eq!(parse("{WAIT:2}").steps, vec![Wait(2000)]);
        assert_eq!(parse("{WAITMS:100-300}").steps, vec![Wait(200)]);
    }

    #[test]
    fn held_keys_for_the_during_method() {
        assert_eq!(held_keys(&parse("{CTRL}A").steps), vec!["leftctrl", "a"]);
        assert_eq!(held_keys(&parse("ctrl+shift+t").steps), vec!["leftctrl", "leftshift", "t"]);
    }

    #[test]
    fn every_name_is_lowercase_ascii_without_spaces() {
        for n in all_names() { assert!(n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'), "{n}"); }
    }
}
