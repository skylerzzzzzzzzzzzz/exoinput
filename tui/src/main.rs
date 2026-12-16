//! Editor TUI do config TOML, com o mesmo layout da GUI. Uso: exoinput-tui <arquivo.toml>
//! Visual: `~/.config/exoinput/theme.toml` (seção [tui], cores; recarrega sozinho). Clique ao vivo: socket do daemon.
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{prelude::*, widgets::*};
use std::time::{Duration, Instant};
use exoinput_core::*;

mod theme;
use theme::{Lang, UiConfig};
use exoinput_core::edit::{self, MatcherField, BTNS};
use exoinput_core::live::{Client, Live, Pulses};
use exoinput_core::look::Appearance;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Field { Value, Name, Matcher(MatcherField), Seed }

pub struct App {
    cfg: Config,
    ui: UiConfig,
    ap: Appearance,
    settings: bool,
    err: bool,
    sel: usize,   // 0 = default, i = profiles[i-1]
    layer: usize, // 0..5
    btn: usize,
    edit: Option<(Field, String)>,
    picker: Option<(Vec<String>, usize)>, // processos GUI; Enter preenche o matcher process
    msg: String,
    path: String,
    live: Client,
    pulses: Pulses,
    live_profile: String,
    /// Scroll Lock ligado no daemon
    lock_on: bool,
}

impl App {
    fn new(cfg: Config, path: String) -> Self {
        Self { cfg, ui: UiConfig::load(), ap: Appearance::new(), settings: false, err: false, sel: 0, layer: 0, btn: 0, edit: Option::None, picker: Option::None,
            msg: String::new(), path, live: Client::start(|| {}), pulses: Pulses::default(), live_profile: String::new(), lock_on: false }
    }
    fn prof(&mut self) -> &mut Profile { edit::profile_mut(&mut self.cfg, self.sel) }
    fn action(&mut self) -> Action { edit::get_mapping(&mut self.cfg, self.sel, self.layer, BTNS[self.btn]) }
    fn set(&mut self, a: Action) { edit::set_mapping(&mut self.cfg, self.sel, self.layer, BTNS[self.btn], a) }
    /// Mensagem no rodapé; `err` a deixa vermelha (não depende do idioma do texto).
    fn say(&mut self, r: Result<&str, String>) {
        let l = self.ui.lang;
        (self.msg, self.err) = match r { Ok(s) => (s.into(), false), Err(e) => (format!("{}: {e}", l.t("erro", "error")), true) };
    }
    /// Nos temas GTK/Qt quem decide é o sistema.
    fn flip_dark(&mut self) {
        let adw = self.ui.theme == theme::ThemeKind::Gtk && self.ui.gtk_source == theme::GtkSource::Adwaita; // Adwaita escuro existe: segue o switch do app
        if self.ui.theme.is_system() && !adw { self.say(Ok(self.ui.lang.t("claro/escuro segue o tema do sistema", "light/dark follows the system theme"))); return; }
        self.ui.dark = !self.ui.dark; self.save_ui()
    }
    fn save_ui(&mut self) { if let Err(e) = self.ui.save() { self.say(Err(format!("ui.toml: {e}"))); } }
    /// Traz os eventos do daemon e as mudanças do theme.toml; true = a tela precisa de novo desenho com pressa (brilho em andamento).
    fn tick(&mut self) -> bool {
        for e in self.live.poll() { match e { Live::Profile(n) => self.live_profile = n, Live::Lock(on) => self.lock_on = on, e => self.pulses.apply(&e) } }
        self.ap.update(&self.ui);
        self.pulses.active(Instant::now())
    }
    fn commit(&mut self, f: Field, s: String) {
        match f {
            Field::Name => self.prof().name = s,
            Field::Matcher(m) => edit::set_matcher(self.prof(), m, s),
            Field::Seed => if theme::parse_hex(&s).is_some() { self.ui.seed = s; self.save_ui() } else { self.msg = self.ui.lang.t("seed inválida (use #RRGGBB)", "invalid seed (use #RRGGBB)").into(); self.err = true },
            Field::Value => match self.action() {
                Action::Keys { timing, block, .. } => self.set(Action::Keys { keys: s, timing, block }),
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
        if k == KeyCode::Char('u') { self.ui.tui_theme = !self.ui.tui_theme; self.save_ui(); return false; } // subtema da TUI liga/desliga, em qualquer tela
        if k == KeyCode::Char('i') { self.ui.lang = self.ui.lang.other(); self.save_ui(); return false; } // idioma, em qualquer tela
        if self.settings {
            match k {
                KeyCode::Char('t') => { self.ui.theme = match self.ui.theme { theme::ThemeKind::Default => theme::ThemeKind::Material3, theme::ThemeKind::Material3 => theme::ThemeKind::Matugen, theme::ThemeKind::Matugen => theme::ThemeKind::Gtk, theme::ThemeKind::Gtk => theme::ThemeKind::Qt, theme::ThemeKind::Qt => theme::ThemeKind::Default }; self.save_ui() }
                KeyCode::Char('d') | KeyCode::Char('m') => self.flip_dark(),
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
            KeyCode::Char('m') => self.flip_dark(), // claro/escuro
            KeyCode::Up => self.btn = (self.btn + 8) % 9,
            KeyCode::Down => self.btn = (self.btn + 1) % 9,
            KeyCode::Left => self.sel = (self.sel + n - 1) % n,
            KeyCode::Right => self.sel = (self.sel + 1) % n,
            KeyCode::Char(c @ '1'..='5') => self.layer = c as usize - '1' as usize,
            KeyCode::Char('c') => { let a = edit::next_kind(&self.action()); self.set(a) }
            KeyCode::Char('v') => { let a = edit::next_param(&self.action()); self.set(a) }
            KeyCode::Enter => match self.action() { Action::Keys { keys: s, .. } | Action::Run(s) => self.edit = Some((Field::Value, s)), _ => {} },
            KeyCode::Char('x') => if let Action::Slow { factor, sticky } = self.action() { self.set(Action::Slow { factor, sticky: !sticky }) },
            KeyCode::Char('a') => { self.sel = edit::add_profile(&mut self.cfg, self.ui.lang); self.edit = Some((Field::Name, self.ui.lang.t("novo", "new").into())); }
            KeyCode::Char('d') => self.sel = edit::delete_profile(&mut self.cfg, self.sel),
            KeyCode::Char('y') => self.sel = edit::copy_profile(&mut self.cfg, self.sel),
            KeyCode::Char(' ') if self.sel > 0 => { let p = self.prof(); p.disabled = !p.disabled; }
            KeyCode::Char('[') => self.sel = edit::move_profile(&mut self.cfg, self.sel, true),
            KeyCode::Char(']') => self.sel = edit::move_profile(&mut self.cfg, self.sel, false),
            KeyCode::Char('p') if self.sel > 0 => {
                let apps: Vec<String> = running_gui_apps().into_iter().map(|w| w.process).collect();
                if apps.is_empty() { self.open_matcher(MatcherField::Process) } else { self.picker = Some((apps, 0)) }
            }
            KeyCode::Char('t') if self.sel > 0 => self.open_matcher(MatcherField::Title),
            KeyCode::Char('l') if self.sel > 0 => self.open_matcher(MatcherField::Class),
            KeyCode::Char('w') => {
                // erros de escrita viram mensagem; nunca derrubam a TUI com edições não salvas
                // gravação atômica (temporário + rename): o daemon recarrega ao ver o arquivo mudar e não pode pegar um pela metade
                let r = toml::to_string_pretty(&self.cfg).map_err(|e| e.to_string()).and_then(|t| { let tmp = format!("{}.tmp", self.path); if let Some(d) = std::path::Path::new(&self.path).parent() { let _ = std::fs::create_dir_all(d); } std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, &self.path)).map_err(|e| e.to_string()) });
                let l = self.ui.lang;
                self.say(r.map(|_| l.t("salvo", "saved")));
            }
            _ => {}
        }
        false
    }
}

fn draw(f: &mut Frame, app: &mut App) {
    let l = app.ui.lang;
    let look = app.ap.look.clone();
    let st = theme::styles(app.ui.tui_theme.then_some(app.ap.roles.as_ref()).flatten(), look.window.opacity < 1.0);
    let bt = theme::border_type(&look.tui.border);
    f.render_widget(Block::new().style(st.base), f.area());
    let (cl, cr) = theme::title_caps(bt);
    let bordered = |title: Vec<Span<'static>>| {
        let mut v = vec![Span::styled("─", st.border), Span::styled(cl, st.title)];
        v.extend(title);
        v.push(Span::styled(cr, st.title));
        Block::bordered().border_type(bt).border_style(st.border).style(st.base).title(Line::from(v))
    };
    let lbl = |s: &str| vec![Span::styled(s.to_string(), st.title)];
    let [main, foot] = Layout::vertical([Constraint::Min(8), Constraint::Length(3)]).areas(f.area());
    let up = app.live.connected();
    let (help, msg): (String, &str) = match (&app.edit, &app.picker, app.settings) {
        (Some((fl, b)), _, _) => (format!("{} {fl:?}: {b}_  {}", l.t("editando", "editing"), l.t("(Enter ok, Esc cancela)", "(Enter ok, Esc cancels)")), ""),
        (_, Some(_), _) => (l.t("↑↓ escolher  Enter usa  m/Esc digitar manualmente", "↑↓ choose  Enter uses  m/Esc type it manually").into(), ""),
        (_, _, true) => (l.t("t tema  u subtema da TUI  m claro/escuro  e seed  i idioma  s/Esc volta  q sair", "t theme  u TUI subtheme  m light/dark  e seed  i language  s/Esc back  q quit").into(), &app.msg),
        _ => (l.t("←→ perfil  espaço liga/desliga  1-5 camada  ↑↓ botão  c tipo  v param  Enter texto  a/d/y perfil  [ ] ordem  p/t/l matcher  w salvar  s config  m claro/escuro  i idioma  q sair",
            "←→ profile  space on/off  1-5 layer  ↑↓ button  c type  v param  Enter text  a/d/y profile  [ ] order  p/t/l matcher  w save  s settings  m light/dark  i language  q quit").into(), &app.msg),
    };
    let hs = if app.err { st.error } else { st.base };
    let live = (if up { l.t("● ao vivo", "● live") } else { l.t("○ daemon desligado", "○ daemon off") }).to_string();
    let mut paused = String::new();
    if app.lock_on && app.cfg.scroll_lock != ScrollLock::Off {
        paused = if app.cfg.scroll_lock == ScrollLock::All { l.t(" · SCROLL LOCK: ExoInput pausado", " · SCROLL LOCK: ExoInput paused") } else { l.t(" · SCROLL LOCK: desativados voltam", " · SCROLL LOCK: disabled buttons back") }.into();
    }
    // btop: a tecla em destaque, a descrição apagada (só nos textos de atalhos; edição, erro e mensagem seguem simples)
    let hints = app.edit.is_none() && app.picker.is_none() && !app.err;
    let line = if hints { hint_line(&help, msg, &st) } else { Line::from(format!("{help}  {msg}")).style(hs) };
    let mut status = lbl(&live);
    if !paused.is_empty() { status.push(Span::styled(paused, st.error.add_modifier(Modifier::BOLD))); } // aviso em erro/highlight, como no btop
    f.render_widget(Paragraph::new(line).style(hs).wrap(Wrap { trim: true }).block(bordered(status)), foot);
    if app.settings {
        let u = &app.ui;
        let mut txt = format!("{}  [u]  {}\n\n{}: {:?}\n{}: {}\nseed: {}\n{}: {}\n{}", l.t("subtema da TUI", "TUI subtheme"), switch_text(u.tui_theme, l), l.t("tema", "theme"), u.theme, l.t("escuro", "dark"), app.ap.dark, u.seed,
            l.t("idioma", "language"), if l == Lang::Pt { "PT" } else { "EN" },
            l.t("(aproximação HSL do Material 3, não o HCT completo; use matugen para o real)", "(HSL approximation of Material 3, not the full HCT; use matugen for the real one)"));
        if let Some(o) = app.ap.sys_origin(l).filter(|_| u.theme.is_system()) { txt += &format!("\n{}: {o}", l.t("cores de", "colors from")); }
        if let Some(p) = app.ap.source() { txt += &format!("\n{}: {}", l.t("cores de", "colors from"), p.display()); }
        for w in &app.ap.warnings { txt += &format!("\n⚠ {}", w.t(l)); }
        f.render_widget(Paragraph::new(txt).style(st.base).block(bordered(lbl(l.t("Configurações", "Settings")))), main);
        return;
    }
    if let Some((list, i)) = &app.picker {
        let rows: Vec<ListItem> = list.iter().enumerate().map(|(n, s)| ListItem::new(s.clone()).style(if n == *i { st.selected } else { st.base })).collect();
        f.render_widget(List::new(rows).block(bordered(lbl(l.t("Apps gráficos em execução", "Running graphical apps")))), main);
        return;
    }
    let [side, right] = Layout::horizontal([Constraint::Length(look.tui.sidebar_width.min(main.width / 2)), Constraint::Min(20)]).areas(main);

    // sidebar: caixa de ligado/desligado, nome, resumo do matcher e o ● do perfil ativo agora
    let items: Vec<ListItem> = std::iter::once(&app.cfg.default).chain(&app.cfg.profiles).enumerate().map(|(i, p)| {
        let dot = if up && app.live_profile == p.name { "●" } else { " " };
        let on = if i == 0 { "   " } else if p.disabled { "[ ]" } else { "[x]" };
        let name = Style::new().add_modifier(Modifier::BOLD | if p.disabled { Modifier::CROSSED_OUT } else { Modifier::empty() });
        let sub = edit::matcher_summary(&p.matcher, i == 0, l);
        let row = if i == app.sel { st.selected } else { st.base };
        ListItem::new(vec![
            Line::from(vec![Span::raw(format!("{dot}{on} ")), Span::styled(p.name.clone(), name)]),
            Line::from(Span::styled(format!("     {sub}"), if i == app.sel { st.selected } else { st.dim })),
        ]).style(row)
    }).collect();
    f.render_widget(List::new(items).block(bordered(lbl(l.t("Perfis", "Profiles")))), side);

    // direita: abas de camada (com o nome do perfil e o matcher no título) e a tabela de botões
    let [tabs, table] = Layout::vertical([Constraint::Length(3), Constraint::Min(5)]).areas(right);
    let layer = app.layer;
    let m = app.prof().matcher.clone();
    let d = |o: &Option<String>| o.clone().unwrap_or("-".into());
    let title = format!("{} · process={} title={} class={}", app.prof().name, d(&m.process), d(&m.title), d(&m.class));
    let names: Vec<String> = (1..=5).map(|n| format!("{} {n}", l.t("Camada", "Layer"))).collect();
    f.render_widget(Tabs::new(names).select(layer).style(st.dim).highlight_style(st.selected).block(bordered(lbl(&title))), tabs);
    let now = Instant::now();
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let rows: Vec<Row> = (0..9).map(|i| {
        let a = app.prof().layers[layer].get(&BTNS[i]).cloned().unwrap_or(Action::None);
        let name = format!("{:?}", BTNS[i]);
        let lvl = app.pulses.level(&name, now);
        let act = Cell::from(edit::describe(&a, l)).style(bold);
        let act = if a == Action::None && i != app.btn && lvl <= 0.0 { act.style(st.dim.add_modifier(Modifier::DIM)) } else { act }; // sem ação: apagado, como o btop faz com o que não importa
        Row::new(vec![Cell::from(name).style(bold), act]).style(st.pulse(lvl, i == app.btn))
    }).collect();
    let head = Row::new([l.t("Botão", "Button"), l.t("Ação", "Action")]).style(st.key);
    f.render_widget(Table::new(rows, [Constraint::Length(12), Constraint::Min(20)]).header(head).block(bordered(lbl(l.t("Botões", "Buttons")))), table);
}

/// "tecla descrição  tecla descrição ...": a tecla em negrito na cor de destaque, a descrição apagada.
fn hint_line(s: &str, msg: &str, st: &theme::Styles) -> Line<'static> {
    let mut v = vec![];
    for seg in s.split("  ").filter(|x| !x.is_empty()) {
        let k = if seg.starts_with("[ ]") { 3 } else { seg.find(' ').unwrap_or(seg.len()) }; // "[ ] ordem": a tecla é o par de colchetes
        v.push(Span::styled(seg[..k].to_string(), st.key));
        v.push(Span::styled(format!("{}  ", &seg[k..]), st.dim));
    }
    if !msg.is_empty() { v.push(Span::styled(msg.to_string(), st.base)); }
    Line::from(v)
}

/// Chave liga/desliga em texto: `◖━━●◗ ligado` / `◖●━━◗ desligado` (mesma ideia do switch da GUI).
fn switch_text(on: bool, l: Lang) -> String {
    if on { format!("◖━━●◗ {}", l.t("LIGADO", "ON")) } else { format!("◖●━━◗ {}", l.t("DESLIGADO", "OFF")) }
}

fn main() -> std::io::Result<()> {
    exoinput_core::migrate_old_config();
    // sem argumento, o mesmo config padrão da GUI
    let path = std::env::args().nth(1).unwrap_or_else(|| {
        let h = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
        format!("{h}/.config/exoinput/config.toml")
    });
    // arquivo inexistente = config vazia; arquivo inválido aborta para não sobrescrevê-lo ao salvar
    let cfg = match std::fs::read_to_string(&path) {
        Ok(s) => Config::from_toml(&s).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(1) }),
        Err(_) => Config::default(),
    };
    let mut app = App::new(cfg, path);
    let mut term = ratatui::init();
    let r = loop {
        let animating = app.tick();
        if let Err(e) = term.draw(|f| draw(f, &mut app)) { break Err(e); }
        // com algo brilhando redesenha a ~30 quadros/s; parado, só a cada 250 ms (para ver o daemon e o theme.toml)
        match event::poll(Duration::from_millis(if animating { 33 } else { 250 })) {
            Ok(true) => match event::read() {
                Ok(Event::Key(k)) if k.kind == KeyEventKind::Press => if app.key(k.code) { break Ok(()) },
                Err(e) => break Err(e),
                _ => {}
            },
            Ok(false) => {}
            Err(e) => break Err(e),
        }
    };
    ratatui::restore();
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    fn app() -> App {
        std::env::set_var("EXOINPUT_SOCK", "/nonexistent/exoinput-test.sock"); // não conecta no daemon de quem roda os testes (a tela diria "ao vivo")
        let mut a = App::new(Config::default(), "x".into());
        a.ui = UiConfig { lang: Lang::Pt, ..UiConfig::default() };
        a.ap = Appearance::with_path(None);   // não lê o theme.toml de quem roda os testes
        a
    }
    fn screen(a: &mut App, w: u16, h: u16) -> Buffer {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, a)).unwrap();
        t.backend().buffer().clone()
    }
    fn text(b: &Buffer) -> String { (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n") }
    fn row_of<'a>(t: &'a str, needle: &str) -> u16 { t.lines().position(|l| l.contains(needle)).unwrap_or_else(|| panic!("sem {needle:?} em\n{t}")) as u16 }

    #[test]
    fn edit_flow() {
        let mut a = app();
        for k in [KeyCode::Down, KeyCode::Down, KeyCode::Down] { a.key(k); }
        while !matches!(a.action(), Action::Keys { .. }) { a.key(KeyCode::Char('c')); } // X1 = Keys
        for k in [KeyCode::Enter, KeyCode::Char('a'), KeyCode::Char('b'), KeyCode::Enter] { a.key(k); }
        assert_eq!(a.action(), Action::Keys { keys: "ab".into(), timing: KeyTiming::Pressed, block: true });
        a.key(KeyCode::Char('v'));
        assert_eq!(a.action(), Action::Keys { keys: "ab".into(), timing: KeyTiming::Released, block: true });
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

    #[test]
    fn profile_keys_toggle_copy_and_reorder() {
        let mut a = app();
        for n in ["a", "b"] { a.key(KeyCode::Char('a')); for k in [KeyCode::Backspace, KeyCode::Backspace, KeyCode::Backspace, KeyCode::Backspace, KeyCode::Char(n.chars().next().unwrap()), KeyCode::Enter] { a.key(k); } }
        let names = |a: &App| a.cfg.profiles.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(",");
        assert_eq!((names(&a), a.sel), ("a,b".into(), 2));
        a.key(KeyCode::Char('[')); assert_eq!((names(&a), a.sel), ("b,a".into(), 1));
        a.key(KeyCode::Char(']')); assert_eq!((names(&a), a.sel), ("a,b".into(), 2));
        a.key(KeyCode::Char(' ')); assert!(a.cfg.profiles[1].disabled);
        a.key(KeyCode::Char(' ')); assert!(!a.cfg.profiles[1].disabled);
        a.key(KeyCode::Char('y')); assert_eq!((names(&a), a.sel), ("a,b,b 2".into(), 3));
        a.sel = 0; a.key(KeyCode::Char(' ')); assert!(!a.cfg.default.disabled);              // o Default não desliga
    }

    #[test]
    fn layout_has_sidebar_tabs_and_table() {
        let mut a = app();
        a.cfg.default.name = "Default".into();
        a.cfg.profiles.push(Profile { name: "Firefox".into(), matcher: Matcher { process: Some("firefox".into()), ..Default::default() }, disabled: true, ..Default::default() });
        let t = text(&screen(&mut a, 110, 26));
        for s in ["Perfis", "todos os apps", "Firefox", "[ ]", "Camada 1", "Camada 5", "Botão", "Left", "WheelRight", "Sem mudança", "daemon desligado"] { assert!(t.contains(s), "faltou {s:?} em\n{t}"); }
        // a sidebar fica à esquerda das abas e da tabela (mesmo layout da GUI)
        assert!(row_of(&t, "Firefox") > row_of(&t, "Default"));
        let col = |s: &str| t.lines().find(|l| l.contains(s)).and_then(|l| l.find(s)).unwrap();
        assert!(col("Firefox") < col("Left"), "sidebar deve estar à esquerda da tabela");
        a.ui.lang = Lang::En;
        let t = text(&screen(&mut a, 110, 26));
        for s in ["Profiles", "all apps", "Layer 1", "Button", "No Change", "daemon off"] { assert!(t.contains(s), "faltou {s:?} em\n{t}"); }
    }

    #[test]
    fn pressed_button_row_is_tinted_then_fades() {
        let mut a = app();
        a.ui = UiConfig { theme: theme::ThemeKind::Material3, ..a.ui.clone() };
        a.ap.update(&a.ui);
        let find = |b: &Buffer, name: &str| { let t = text(b); (row_of(&t, name), t.lines().nth(row_of(&t, name) as usize).unwrap().find(name).unwrap() as u16) };
        let idle = screen(&mut a, 110, 26);
        let (y, x) = find(&idle, "Right");
        a.pulses.apply(&Live::Btn { b: "Right".into(), down: true, action: "x".into() });
        let lit = screen(&mut a, 110, 26);
        assert_ne!(lit[(x, y)].bg, idle[(x, y)].bg, "linha do Right devia mudar de cor");
        let (yl, xl) = find(&lit, "Left");
        assert_eq!(lit[(xl, yl)].bg, idle[(xl, yl)].bg, "só a linha apertada acende");
        a.pulses.apply(&Live::Btn { b: "Right".into(), down: false, action: "x".into() });
        std::thread::sleep(Duration::from_millis(520));                                      // 120 ms mínimos + 350 ms de fade
        assert_eq!(screen(&mut a, 110, 26)[(x, y)].bg, idle[(x, y)].bg, "apagou");
    }

    fn lum((r, g, b): (u8, u8, u8)) -> f32 {
        let f = |x: u8| { let x = x as f32 / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
    }
    fn rgb(c: Color) -> (u8, u8, u8) { match c { Color::Rgb(r, g, b) => (r, g, b), o => panic!("esperava Rgb, veio {o:?}") } }

    /// Regressão: apertar o botão da linha SELECIONADA deixava texto escuro sobre a tinta escura. O texto tem de ter contraste nos dois temas.
    #[test]
    fn pressed_and_selected_row_stays_readable() {
        for dark in [true, false] {
            let mut a = app();
            a.ui = UiConfig { theme: theme::ThemeKind::Material3, dark, ..a.ui.clone() };
            a.ap.update(&a.ui);
            a.pulses.apply(&Live::Btn { b: "Left".into(), down: true, action: "x".into() });  // Left = linha selecionada (btn 0)
            let b = screen(&mut a, 110, 26);
            let t = text(&b);
            let (y, x) = (row_of(&t, "Left"), t.lines().nth(row_of(&t, "Left") as usize).unwrap().find("Left").unwrap() as u16);
            let (fg, bg) = (rgb(b[(x, y)].fg), rgb(b[(x, y)].bg));
            let (l1, l2) = (lum(fg).max(lum(bg)), lum(fg).min(lum(bg)));
            assert!((l1 + 0.05) / (l2 + 0.05) >= 4.5, "dark={dark} fg={fg:?} bg={bg:?}");
        }
    }

    #[test]
    fn transparency_leaves_the_terminal_background_alone() {
        let mut a = app();
        a.ui = UiConfig { theme: theme::ThemeKind::Material3, ..a.ui.clone() };
        a.ap.update(&a.ui);
        let solid = screen(&mut a, 100, 24);
        a.ap.look.window.opacity = 0.5;
        let clear = screen(&mut a, 100, 24);
        assert_ne!(solid[(50, 12)].bg, Color::Reset);
        assert_eq!(clear[(50, 12)].bg, Color::Reset);
    }

    #[test]
    fn border_style_comes_from_theme_toml() {
        let mut a = app();
        assert!(text(&screen(&mut a, 100, 24)).contains('╭'));                                // rounded (padrão)
        a.ap.look.tui.border = "double".into();
        let d = text(&screen(&mut a, 100, 24));
        assert!(d.contains('╔') && d.contains("╗Perfis╔"));                                    // título encaixado no traço da borda (btop), também no duplo
        a.ap.look.tui.sidebar_width = 40;
        let t = text(&screen(&mut a, 100, 24));
        let line = t.lines().find(|l| l.contains("Perfis")).unwrap();
        let (cs, from) = (line.chars().collect::<Vec<_>>(), line[..line.find("Perfis").unwrap()].chars().count());
        assert!(from + cs[from..].iter().position(|c| *c == '╗').unwrap() >= 39);            // sidebar mais larga (coluna do canto, depois do título)
    }

    /// btop: título/colchetes e cabeçalho em destaque, valores em negrito, seleção com o fundo do primary e aviso de pausa em erro.
    #[test]
    fn btop_visuals_follow_theme_roles() {
        let mut a = app();
        a.ui = UiConfig { theme: theme::ThemeKind::Material3, ..a.ui.clone() };
        a.ap.update(&a.ui);
        let r = a.ap.roles.clone().unwrap();
        let role = |x: (u8, u8, u8)| Color::Rgb(x.0, x.1, x.2);
        let b = screen(&mut a, 110, 26);
        let at = |b: &Buffer, s: &str| {
            let t = text(b);
            let y = row_of(&t, s);
            let line = t.lines().nth(y as usize).unwrap();
            let x = line[..line.find(s).unwrap()].chars().count() as u16;           // find() é em bytes; acentos e box-drawing contam 1 coluna
            let c = &b[(x, y)];
            (c.fg, c.bg, c.modifier)
        };
        let (fg, _, m) = at(&b, "Perfis");                                          // título dentro da borda
        assert_eq!(fg, role(r.primary)); assert!(m.contains(Modifier::BOLD));
        assert_eq!(b[(0, 0)].fg, role(r.outline), "borda apagada");
        let (fg, _, m) = at(&b, "Botão");                                           // cabeçalho da tabela
        assert_eq!(fg, role(r.primary)); assert!(m.contains(Modifier::BOLD));
        let (fg, bg, m) = at(&b, "Middle");                                         // valor: normal (on_surface), negrito
        assert_eq!((fg, bg), (role(r.on_surface), role(r.surface))); assert!(m.contains(Modifier::BOLD));
        let (fg, bg, m) = at(&b, "Left");                                           // linha selecionada: primary + on_primary
        assert_eq!((fg, bg), (role(r.on_primary), role(r.primary))); assert!(m.contains(Modifier::BOLD));
        a.lock_on = true;                                                           // scroll_lock padrão = All
        let (fg, _, m) = at(&screen(&mut a, 110, 26), "ExoInput pausado");
        assert_eq!(fg, role(r.error)); assert!(m.contains(Modifier::BOLD), "aviso de pausa em erro");
    }
}
