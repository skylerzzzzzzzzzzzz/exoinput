//! Editor TUI do config TOML. Uso: xmbc-tui <arquivo.toml>
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{prelude::*, widgets::*};
use std::collections::HashMap;
use xmbc_core::*;

use Button::*;
const BTNS: [Button; 9] = [Left, Right, Middle, X1, X2, WheelUp, WheelDown, WheelLeft, WheelRight];
const MEDIA: [MediaKey; 6] = [MediaKey::VolUp, MediaKey::VolDown, MediaKey::Mute, MediaKey::PlayPause, MediaKey::Next, MediaKey::Prev];
const WINOPS: [WindowOp; 4] = [WindowOp::Minimize, WindowOp::Maximize, WindowOp::Close, WindowOp::AlwaysOnTop];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Field { Value, Name, Process, Title, Class }

pub struct App {
    cfg: Config,
    sel: usize,   // 0 = default, i = profiles[i-1]
    layer: usize, // 0..5
    btn: usize,
    edit: Option<(Field, String)>,
    msg: String,
    path: String,
}

fn next<T: PartialEq + Copy>(l: &[T], c: T) -> T { l[(l.iter().position(|x| *x == c).unwrap_or(0) + 1) % l.len()] }

const TIMINGS: [KeyTiming; 9] = [KeyTiming::Pressed, KeyTiming::Released, KeyTiming::During, KeyTiming::PressedThread, KeyTiming::ReleasedThread,
    KeyTiming::Repeat, KeyTiming::StickyRepeat, KeyTiming::StickyHold, KeyTiming::Both];
const FACTORS: [f32; 4] = [0.5, 0.25, 0.1, 0.75];
const CYCLES: [&[f32]; 3] = [&[1.0, 0.5, 0.25], &[1.0, 0.5], &[1.0, 0.25, 0.1]];

/// Próximo tipo de Action, com valores padrão (volta a None no fim).
fn next_kind(a: &Action) -> Action {
    use Action::*;
    match a {
        None => Inherit, Inherit => Disabled, Disabled => Click(Left), Click(_) => DoubleClick(Left), DoubleClick(_) => Hold(Left),
        Hold(_) => StickyHold(Left), StickyHold(_) => Keys { keys: String::new(), timing: KeyTiming::default() },
        // shortcut: Chord criado vazio, sub-mapa só editável no TOML
        Keys { .. } => Chord(HashMap::new()), Chord(_) => Scroll { dx: 0, dy: -1 },
        // shortcut: Scroll fixo em dy=-1, ajustar dx/dy direto no TOML
        Scroll { .. } => Slow { factor: FACTORS[0], sticky: false }, Slow { .. } => CycleSpeed(CYCLES[0].to_vec()),
        CycleSpeed(_) => Media(MEDIA[0]), Media(_) => Window(WINOPS[0]), Window(_) => Layer(1),
        Layer(_) => NextLayer, NextLayer => PrevLayer, PrevLayer => Run(String::new()), Run(_) => None,
    }
}
/// Troca o parâmetro da variante (botão/timing/fator/mídia/janela/camada).
fn next_param(a: &Action) -> Action {
    use Action::*;
    match a {
        Click(b) => Click(next(&BTNS, *b)), DoubleClick(b) => DoubleClick(next(&BTNS, *b)),
        Hold(b) => Hold(next(&BTNS, *b)), StickyHold(b) => StickyHold(next(&BTNS, *b)),
        Keys { keys, timing } => Keys { keys: keys.clone(), timing: next(&TIMINGS, *timing) },
        Slow { factor, sticky } => Slow { factor: next(&FACTORS, *factor), sticky: *sticky },
        CycleSpeed(v) => CycleSpeed(CYCLES[(CYCLES.iter().position(|c| *c == &v[..]).unwrap_or(CYCLES.len() - 1) + 1) % CYCLES.len()].to_vec()),
        Media(m) => Media(next(&MEDIA, *m)), Window(w) => Window(next(&WINOPS, *w)),
        Layer(n) => Layer(n % 5 + 1), o => o.clone(),
    }
}

impl App {
    fn new(cfg: Config, path: String) -> Self { Self { cfg, sel: 0, layer: 0, btn: 0, edit: Option::None, msg: String::new(), path } }
    fn prof(&mut self) -> &mut Profile {
        let p = if self.sel == 0 { &mut self.cfg.default } else { &mut self.cfg.profiles[self.sel - 1] };
        if p.layers.len() < 5 { p.layers.resize_with(5, HashMap::new); }
        p
    }
    fn action(&mut self) -> Action {
        let (l, b) = (self.layer, BTNS[self.btn]);
        self.prof().layers[l].get(&b).cloned().unwrap_or(Action::None)
    }
    fn set(&mut self, a: Action) {
        let (l, b) = (self.layer, BTNS[self.btn]);
        let m = &mut self.prof().layers[l];
        if a == Action::None { m.remove(&b); } else { m.insert(b, a); }
    }
    fn commit(&mut self, f: Field, s: String) {
        let o = if s.is_empty() { Option::None } else { Some(s.clone()) };
        match f {
            Field::Name => self.prof().name = s,
            Field::Process => self.prof().matcher.process = o,
            Field::Title => self.prof().matcher.title = o,
            Field::Class => self.prof().matcher.class = o,
            Field::Value => match self.action() {
                Action::Keys { timing, .. } => self.set(Action::Keys { keys: s, timing }),
                Action::Run(_) => self.set(Action::Run(s)),
                _ => {}
            },
        }
    }
    /// Retorna true para sair.
    pub fn key(&mut self, k: KeyCode) -> bool {
        if let Some((f, buf)) = &mut self.edit {
            match k {
                KeyCode::Char(c) => buf.push(c),
                KeyCode::Backspace => { buf.pop(); }
                KeyCode::Esc => self.edit = Option::None,
                KeyCode::Enter => { let (f, b) = (*f, std::mem::take(buf)); self.edit = Option::None; self.commit(f, b); }
                _ => {}
            }
            return false;
        }
        let n = self.cfg.profiles.len() + 1;
        match k {
            KeyCode::Char('q') => return true,
            KeyCode::Up => self.btn = (self.btn + 8) % 9,
            KeyCode::Down => self.btn = (self.btn + 1) % 9,
            KeyCode::Left => self.sel = (self.sel + n - 1) % n,
            KeyCode::Right => self.sel = (self.sel + 1) % n,
            KeyCode::Char(c @ '1'..='5') => self.layer = c as usize - '1' as usize,
            KeyCode::Char('c') => { let a = next_kind(&self.action()); self.set(a) }
            KeyCode::Char('v') => { let a = next_param(&self.action()); self.set(a) }
            KeyCode::Enter => match self.action() { Action::Keys { keys: s, .. } | Action::Run(s) => self.edit = Some((Field::Value, s)), _ => {} },
            KeyCode::Char('x') => if let Action::Slow { factor, sticky } = self.action() { self.set(Action::Slow { factor, sticky: !sticky }) },
            KeyCode::Char('a') => {
                self.cfg.profiles.push(Profile { name: "novo".into(), ..Default::default() });
                self.sel = n;
                self.edit = Some((Field::Name, "novo".into()));
            }
            KeyCode::Char('d') if self.sel > 0 => { self.cfg.profiles.remove(self.sel - 1); self.sel -= 1; }
            KeyCode::Char(c @ ('p' | 't' | 'l')) if self.sel > 0 => {
                let (f, m) = (match c { 'p' => Field::Process, 't' => Field::Title, _ => Field::Class }, self.prof().matcher.clone());
                let cur = match f { Field::Process => m.process, Field::Title => m.title, _ => m.class };
                self.edit = Some((f, cur.unwrap_or_default()));
            }
            KeyCode::Char('s') => {
                // erros de escrita viram mensagem; nunca derrubam a TUI com edições não salvas
                self.msg = match toml::to_string_pretty(&self.cfg).map_err(|e| e.to_string())
                    .and_then(|t| std::fs::write(&self.path, t).map_err(|e| e.to_string())) {
                    Ok(_) => "salvo".into(), Err(e) => format!("erro: {e}"),
                };
            }
            _ => {}
        }
        false
    }
}

fn draw(f: &mut Frame, app: &mut App) {
    let [top, body, foot] = Layout::vertical([Constraint::Length(5), Constraint::Min(11), Constraint::Length(3)]).areas(f.area());
    let names: Vec<String> = std::iter::once(&app.cfg.default).chain(&app.cfg.profiles).enumerate()
        .map(|(i, p)| if i == app.sel { format!("[{}]", p.name) } else { p.name.clone() }).collect();
    let (sel, layer) = (app.sel, app.layer);
    let m = app.prof().matcher.clone();
    let d = |o: &Option<String>| o.clone().unwrap_or("-".into());
    f.render_widget(Paragraph::new(format!("{}\nmatcher: process={} title={} class={}  | camada {}", names.join(" "), d(&m.process), d(&m.title), d(&m.class), layer + 1))
        .block(Block::bordered().title(format!("Perfis (sel {sel})"))), top);
    let rows: Vec<ListItem> = (0..9).map(|i| {
        let a = app.prof().layers[layer].get(&BTNS[i]).cloned().unwrap_or(Action::None);
        let s = format!("{:?} => {:?}", BTNS[i], a);
        ListItem::new(if i == app.btn { s.black().on_cyan() } else { s.into() })
    }).collect();
    f.render_widget(List::new(rows).block(Block::bordered().title("Botões")), body);
    let help = match &app.edit {
        Some((fl, b)) => format!("editando {fl:?}: {b}_  (Enter ok, Esc cancela)"),
        Option::None => format!("←→ perfil  1-5 camada  ↑↓ botão  c tipo  v param  x sticky(Slow)  Enter texto  a/d perfil  p/t/l matcher  s salvar  q sair  {}", app.msg),
    };
    f.render_widget(Paragraph::new(help).block(Block::bordered()), foot);
}

fn main() -> std::io::Result<()> {
    let path = std::env::args().nth(1).unwrap_or_else(|| { eprintln!("uso: xmbc-tui <config.toml>"); std::process::exit(2) });
    // arquivo inexistente = config vazia; arquivo inválido aborta para não sobrescrevê-lo ao salvar
    let cfg = match std::fs::read_to_string(&path) {
        Ok(s) => Config::from_toml(&s).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(1) }),
        Err(_) => Config::default(),
    };
    let mut app = App::new(cfg, path);
    let mut term = ratatui::init();
    let r = loop {
        if let Err(e) = term.draw(|f| draw(f, &mut app)) { break Err(e); }
        match event::read() {
            Ok(Event::Key(k)) if k.kind == KeyEventKind::Press => if app.key(k.code) { break Ok(()) },
            Err(e) => break Err(e),
            _ => {}
        }
    };
    ratatui::restore();
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_flow() {
        let mut a = App::new(Config::default(), "x".into());
        for k in [KeyCode::Down, KeyCode::Down, KeyCode::Down] { a.key(k); }
        while !matches!(a.action(), Action::Keys { .. }) { a.key(KeyCode::Char('c')); } // X1 = Keys
        for k in [KeyCode::Enter, KeyCode::Char('a'), KeyCode::Char('b'), KeyCode::Enter] { a.key(k); }
        assert_eq!(a.action(), Action::Keys { keys: "ab".into(), timing: KeyTiming::Pressed });
        a.key(KeyCode::Char('v'));
        assert_eq!(a.action(), Action::Keys { keys: "ab".into(), timing: KeyTiming::Released });
        for _ in 0..8 { a.key(KeyCode::Char('v')); } // 9 timings dão a volta
        a.key(KeyCode::Char('a')); // novo perfil, edita nome
        for k in [KeyCode::Backspace, KeyCode::Char('f'), KeyCode::Enter, KeyCode::Char('p'), KeyCode::Char('x'), KeyCode::Enter] { a.key(k); }
        assert_eq!((a.sel, a.cfg.profiles[0].name.as_str(), a.cfg.profiles[0].matcher.process.as_deref()), (1, "novf", Some("x")));
    }

    #[test]
    fn kinds_cycle_and_slow() {
        let (mut a, mut n) = (Action::None, 0);
        loop { a = next_kind(&a); n += 1; if a == Action::None { break; } assert!(n < 30); }
        assert_eq!(n, 18); // todas as variantes, de volta a None
        assert_eq!(next_param(&Action::Slow { factor: 0.5, sticky: true }), Action::Slow { factor: 0.25, sticky: true });
    }
}
