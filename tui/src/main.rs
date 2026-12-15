//! Editor TUI do config TOML. Uso: xmbc-tui <arquivo.toml>
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{prelude::*, widgets::*};
use xmbc_core::*;

mod theme;
use theme::{Lang, UiConfig};
use xmbc_core::edit::{self, MatcherField, BTNS};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Field { Value, Name, Matcher(MatcherField), Seed }

pub struct App {
    cfg: Config,
    ui: UiConfig,
    settings: bool,
    err: bool,
    sel: usize,   // 0 = default, i = profiles[i-1]
    layer: usize, // 0..5
    btn: usize,
    edit: Option<(Field, String)>,
    picker: Option<(Vec<String>, usize)>, // processos GUI; Enter preenche o matcher process
    msg: String,
    path: String,
}

impl App {
    fn new(cfg: Config, path: String) -> Self {
        Self { cfg, ui: UiConfig::load(), settings: false, err: false, sel: 0, layer: 0, btn: 0, edit: Option::None, picker: Option::None, msg: String::new(), path }
    }
    fn prof(&mut self) -> &mut Profile { edit::profile_mut(&mut self.cfg, self.sel) }
    fn action(&mut self) -> Action { edit::get_mapping(&mut self.cfg, self.sel, self.layer, BTNS[self.btn]) }
    fn set(&mut self, a: Action) { edit::set_mapping(&mut self.cfg, self.sel, self.layer, BTNS[self.btn], a) }
    /// Mensagem no rodapé; `err` a deixa vermelha (não depende do idioma do texto).
    fn say(&mut self, r: Result<&str, String>) {
        let l = self.ui.lang;
        (self.msg, self.err) = match r { Ok(s) => (s.into(), false), Err(e) => (format!("{}: {e}", l.t("erro", "error")), true) };
    }
    fn save_ui(&mut self) { if let Err(e) = self.ui.save() { self.say(Err(format!("ui.toml: {e}"))); } }
    fn commit(&mut self, f: Field, s: String) {
        match f {
            Field::Name => self.prof().name = s,
            Field::Matcher(m) => edit::set_matcher(self.prof(), m, s),
            Field::Seed => if theme::parse_hex(&s).is_some() { self.ui.seed = s; self.save_ui() } else { self.msg = self.ui.lang.t("seed inválida (use #RRGGBB)", "invalid seed (use #RRGGBB)").into(); self.err = true },
            Field::Value => match self.action() {
                Action::Keys { timing, .. } => self.set(Action::Keys { keys: s, timing }),
                Action::Run(_) => self.set(Action::Run(s)),
                _ => {}
            },
        }
    }
    fn open_matcher(&mut self, f: MatcherField) {
        let m = self.prof().matcher.clone();
        let cur = match f { MatcherField::Process => m.process, MatcherField::Title => m.title, MatcherField::Class => m.class };
        self.edit = Some((Field::Matcher(f), cur.unwrap_or_default()));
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
        if let Some((l, i)) = &mut self.picker {
            match k {
                KeyCode::Up => *i = (*i + l.len() - 1) % l.len(),
                KeyCode::Down => *i = (*i + 1) % l.len(),
                KeyCode::Enter => { let n = l[*i].clone(); self.picker = Option::None; self.commit(Field::Matcher(MatcherField::Process), n); }
                KeyCode::Esc | KeyCode::Char('m') => { self.picker = Option::None; self.open_matcher(MatcherField::Process); } // digitar manualmente
                _ => {}
            }
            return false;
        }
        if k == KeyCode::Char('i') { self.ui.lang = self.ui.lang.other(); self.save_ui(); return false; } // idioma, em qualquer tela
        if self.settings {
            match k {
                KeyCode::Char('t') => { self.ui.theme = if self.ui.theme == theme::ThemeKind::Default { theme::ThemeKind::Material3 } else { theme::ThemeKind::Default }; self.save_ui() }
                KeyCode::Char('d') => { self.ui.dark = !self.ui.dark; self.save_ui() }
                KeyCode::Char('e') => self.edit = Some((Field::Seed, self.ui.seed.clone())),
                KeyCode::Esc | KeyCode::Char('s') => self.settings = false,
                KeyCode::Char('q') => return true,
                _ => {}
            }
            return false;
        }
        let n = self.cfg.profiles.len() + 1;
        match k {
            KeyCode::Char('q') => return true,
            KeyCode::Char('s') => self.settings = true,
            KeyCode::Up => self.btn = (self.btn + 8) % 9,
            KeyCode::Down => self.btn = (self.btn + 1) % 9,
            KeyCode::Left => self.sel = (self.sel + n - 1) % n,
            KeyCode::Right => self.sel = (self.sel + 1) % n,
            KeyCode::Char(c @ '1'..='5') => self.layer = c as usize - '1' as usize,
            KeyCode::Char('c') => { let a = edit::next_kind(&self.action()); self.set(a) }
            KeyCode::Char('v') => { let a = edit::next_param(&self.action()); self.set(a) }
            KeyCode::Enter => match self.action() { Action::Keys { keys: s, .. } | Action::Run(s) => self.edit = Some((Field::Value, s)), _ => {} },
            KeyCode::Char('x') => if let Action::Slow { factor, sticky } = self.action() { self.set(Action::Slow { factor, sticky: !sticky }) },
            KeyCode::Char('a') => { self.sel = edit::add_profile(&mut self.cfg); self.edit = Some((Field::Name, self.ui.lang.t("novo", "new").into())); }
            KeyCode::Char('d') => self.sel = edit::delete_profile(&mut self.cfg, self.sel),
            KeyCode::Char('p') if self.sel > 0 => {
                let apps: Vec<String> = running_gui_apps().into_iter().map(|w| w.process).collect();
                if apps.is_empty() { self.open_matcher(MatcherField::Process) } else { self.picker = Some((apps, 0)) }
            }
            KeyCode::Char('t') if self.sel > 0 => self.open_matcher(MatcherField::Title),
            KeyCode::Char('l') if self.sel > 0 => self.open_matcher(MatcherField::Class),
            KeyCode::Char('w') => {
                // erros de escrita viram mensagem; nunca derrubam a TUI com edições não salvas
                let r = toml::to_string_pretty(&self.cfg).map_err(|e| e.to_string()).and_then(|t| std::fs::write(&self.path, t).map_err(|e| e.to_string()));
                let l = self.ui.lang;
                self.say(r.map(|_| l.t("salvo", "saved")));
            }
            _ => {}
        }
        false
    }
}

fn draw(f: &mut Frame, app: &mut App) {
    let st = theme::styles(app.ui.roles().as_ref());
    f.render_widget(Block::new().style(st.base), f.area());
    let bordered = |t: String| Block::bordered().title(t).border_style(st.border).style(st.base);
    let [top, body, foot] = Layout::vertical([Constraint::Length(5), Constraint::Min(11), Constraint::Length(3)]).areas(f.area());
    let l = app.ui.lang;
    let help = match (&app.edit, &app.picker, app.settings) {
        (Some((fl, b)), _, _) => format!("{} {fl:?}: {b}_  {}", l.t("editando", "editing"), l.t("(Enter ok, Esc cancela)", "(Enter ok, Esc cancels)")),
        (_, Some(_), _) => l.t("↑↓ escolher  Enter usa  m/Esc digitar manualmente", "↑↓ choose  Enter uses  m/Esc type it manually").into(),
        (_, _, true) => format!("{}  {}", l.t("t tema  d claro/escuro  e seed  i idioma  s/Esc volta  q sair", "t theme  d light/dark  e seed  i language  s/Esc back  q quit"), app.msg),
        _ => format!("{}  {}", l.t("←→ perfil  1-5 camada  ↑↓ botão  c tipo  v param  x sticky(Slow)  Enter texto  a/d perfil  p/t/l matcher  w salvar  s config  i idioma  q sair",
            "←→ profile  1-5 layer  ↑↓ button  c type  v param  x sticky(Slow)  Enter text  a/d profile  p/t/l matcher  w save  s settings  i language  q quit"), app.msg),
    };
    let hs = if app.err { st.error } else { st.base };
    f.render_widget(Paragraph::new(help).style(hs).block(bordered(String::new())), foot);
    if app.settings {
        let u = &app.ui;
        f.render_widget(Paragraph::new(format!("{}: {:?}\n{}: {}\nseed: {}\n{}: {}\n{}", l.t("tema", "theme"), u.theme, l.t("escuro", "dark"), u.dark, u.seed,
            l.t("idioma", "language"), if l == Lang::Pt { "PT" } else { "EN" }, l.t("(aproximação HSL do Material 3, não o HCT completo)", "(HSL approximation of Material 3, not the full HCT)")))
            .block(bordered(l.t("Configurações", "Settings").into())), top.union(body));
        return;
    }
    if let Some((list, i)) = &app.picker {
        let rows: Vec<ListItem> = list.iter().enumerate().map(|(n, s)| ListItem::new(s.clone()).style(if n == *i { st.selected } else { st.base })).collect();
        f.render_widget(List::new(rows).block(bordered(l.t("Apps gráficos em execução", "Running graphical apps").into())), top.union(body));
        return;
    }
    let names: Vec<String> = std::iter::once(&app.cfg.default).chain(&app.cfg.profiles).enumerate()
        .map(|(i, p)| if i == app.sel { format!("[{}]", p.name) } else { p.name.clone() }).collect();
    let (sel, layer) = (app.sel, app.layer);
    let m = app.prof().matcher.clone();
    let d = |o: &Option<String>| o.clone().unwrap_or("-".into());
    f.render_widget(Paragraph::new(format!("{}\nmatcher: process={} title={} class={}  | {} {}", names.join(" "), d(&m.process), d(&m.title), d(&m.class), l.t("camada", "layer"), layer + 1))
        .block(bordered(format!("{} (sel {sel})", l.t("Perfis", "Profiles")))), top);
    let rows: Vec<ListItem> = (0..9).map(|i| {
        let a = app.prof().layers[layer].get(&BTNS[i]).cloned().unwrap_or(Action::None);
        ListItem::new(format!("{:?} => {}", BTNS[i], edit::describe(&a, l))).style(if i == app.btn { st.selected } else { st.base })
    }).collect();
    f.render_widget(List::new(rows).block(bordered(l.t("Botões", "Buttons").into())), body);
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
    fn app() -> App { let mut a = App::new(Config::default(), "x".into()); a.ui = UiConfig { lang: Lang::Pt, ..UiConfig::default() }; a }

    #[test]
    fn edit_flow() {
        let mut a = app();
        for k in [KeyCode::Down, KeyCode::Down, KeyCode::Down] { a.key(k); }
        while !matches!(a.action(), Action::Keys { .. }) { a.key(KeyCode::Char('c')); } // X1 = Keys
        for k in [KeyCode::Enter, KeyCode::Char('a'), KeyCode::Char('b'), KeyCode::Enter] { a.key(k); }
        assert_eq!(a.action(), Action::Keys { keys: "ab".into(), timing: KeyTiming::Pressed });
        a.key(KeyCode::Char('v'));
        assert_eq!(a.action(), Action::Keys { keys: "ab".into(), timing: KeyTiming::Released });
        for _ in 0..8 { a.key(KeyCode::Char('v')); } // 9 timings dão a volta
        a.key(KeyCode::Char('a')); // novo perfil, edita nome
        for k in [KeyCode::Backspace, KeyCode::Char('f'), KeyCode::Enter, KeyCode::Char('p')] { a.key(k); }
        if a.picker.is_some() { a.key(KeyCode::Esc); } // sem apps GUI ou com: cai em digitação manual
        for k in [KeyCode::Char('x'), KeyCode::Enter] { a.key(k); }
        assert_eq!((a.sel, a.cfg.profiles[0].name.as_str(), a.cfg.profiles[0].matcher.process.as_deref()), (1, "novf", Some("x")));
    }

    #[test]
    fn picker_fills_process() {
        let mut a = app();
        a.key(KeyCode::Char('a')); a.key(KeyCode::Enter);
        a.picker = Some((vec!["firefox".into(), "gimp".into()], 0));
        a.key(KeyCode::Down); a.key(KeyCode::Enter);
        assert_eq!(a.cfg.profiles[0].matcher.process.as_deref(), Some("gimp"));
    }

    #[test]
    fn seed_validation() {
        let mut a = app();
        a.commit(Field::Seed, "nope".into());
        assert_eq!(a.ui.seed, "#6750A4");
    }
}
