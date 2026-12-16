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

/// Onde a edição de ação acontece: o mapeamento selecionado ou uma ação interna de Chord/Held.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Target { Main, ChordDefault, ChordMap(Button), HeldNormal, HeldStep(usize) }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Field { Value(Target), Name, Matcher(MatcherField), Seed, ScrollLines, OptSpeed, OptIgnV, OptIgnH, OptRun, OptDebounce, File(bool),
    ChordUnblock, ChordMovePx, HeldAbortPx, HeldStepMs(usize) }

pub struct App {
    cfg: Config,
    ui: UiConfig,
    ap: Appearance,
    settings: bool,
    err: bool,
    sel: usize,   // 0 = default, i = profiles[i-1]
    layer: usize, // 0..7 (0-4 camadas, 5 rolagem, 6 opções)
    btn: usize,
    row: usize,   // linha selecionada nas abas Rolagem/Opções e no editor de Chord/Held
    menu: Option<usize>, // ⋮ aberto, item selecionado
    act_edit: bool, // editor de Chord/Held aberto
    help: bool, // janelinha de atalhos aberta (K)
    help_scroll: usize,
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
        Self { cfg, ui: UiConfig::load(), ap: Appearance::new(), settings: false, err: false, sel: 0, layer: 0, btn: 0, row: 0, menu: Option::None, act_edit: false, help: false, help_scroll: 0,
            edit: Option::None, picker: Option::None, msg: String::new(), path, live: Client::start(|| {}), pulses: Pulses::default(), live_profile: String::new(), lock_on: false }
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
    /// Gravação atômica (temporário + rename): o daemon recarrega ao ver o arquivo mudar e não pode pegar um pela metade.
    fn save_cfg(&mut self) -> Result<(), String> {
        let t = toml::to_string_pretty(&self.cfg).map_err(|e| e.to_string())?;
        let tmp = format!("{}.tmp", self.path);
        if let Some(d) = std::path::Path::new(&self.path).parent() { let _ = std::fs::create_dir_all(d); }
        std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, &self.path)).map_err(|e| e.to_string())
    }
    fn target_action(&mut self, t: Target) -> Action {
        match t {
            Target::Main => self.action(),
            Target::ChordDefault => match self.action() { Action::Chord(c) => *c.default, o => o },
            Target::ChordMap(b) => match self.action() { Action::Chord(c) => c.map.get(&b).cloned().unwrap_or(Action::None), o => o },
            Target::HeldNormal => match self.action() { Action::Held(h) => *h.normal, o => o },
            Target::HeldStep(i) => match self.action() { Action::Held(h) => h.steps.get(i).map(|s| s.action.clone()).unwrap_or(Action::None), o => o },
        }
    }
    fn target_set(&mut self, t: Target, a: Action) {
        if t == Target::Main { self.set(a); return; }
        let mut top = self.action();
        match (&mut top, t) {
            (Action::Chord(c), Target::ChordDefault) => c.default = Box::new(a),
            (Action::Chord(c), Target::ChordMap(b)) => { if a == Action::None { c.map.remove(&b); } else { c.map.insert(b, a); } }
            (Action::Held(h), Target::HeldNormal) => h.normal = Box::new(a),
            (Action::Held(h), Target::HeldStep(i)) => if let Some(s) = h.steps.get_mut(i) { s.action = a; }
            _ => return,
        }
        self.set(top);
    }
    fn chord(&mut self, f: impl FnOnce(&mut ChordCfg)) {
        if let Action::Chord(mut c) = self.action() { f(&mut c); self.set(Action::Chord(c)); }
    }
    fn held(&mut self, f: impl FnOnce(&mut HeldCfg)) {
        if let Action::Held(mut h) = self.action() { f(&mut h); self.set(Action::Held(h)); }
    }
    fn open_value(&mut self, t: Target) {
        match self.target_action(t) {
            Action::Keys { keys, .. } | Action::Run(keys) => self.edit = Some((Field::Value(t), keys)),
            _ => {}
        }
    }
    fn parse_num(&mut self, s: &str) -> Option<u32> {
        let n = s.trim().parse().ok();
        if n.is_none() { let l = self.ui.lang; self.say(Err(l.t("número inválido (use inteiro)", "invalid number (use an integer)").into())); }
        n
    }
    fn commit(&mut self, f: Field, s: String) {
        match f {
            Field::Name => self.prof().name = s,
            Field::Matcher(m) => edit::set_matcher(self.prof(), m, s),
            Field::Seed => if theme::parse_hex(&s).is_some() { self.ui.seed = s; self.save_ui() } else { self.msg = self.ui.lang.t("seed inválida (use #RRGGBB)", "invalid seed (use #RRGGBB)").into(); self.err = true },
            Field::Value(t) => match self.target_action(t) {
                Action::Keys { timing, block, .. } => self.target_set(t, Action::Keys { keys: s, timing, block }),
                Action::Run(_) => self.target_set(t, Action::Run(s)),
                _ => {}
            },
            Field::ScrollLines => if let Some(n) = self.parse_num(&s) { self.prof().scroll.lines = n.clamp(1, 100); },
            Field::OptSpeed => if let Some(n) = self.parse_num(&s) { self.prof().opts.mouse_speed = Some(n.clamp(1, 20) as u8); },
            Field::OptIgnV => if let Some(n) = self.parse_num(&s) { self.prof().opts.ignore_v_ms = Some(n); },
            Field::OptIgnH => if let Some(n) = self.parse_num(&s) { self.prof().opts.ignore_h_ms = Some(n); },
            Field::OptRun => self.prof().opts.run_command = Some(s).filter(|c| !c.is_empty()),
            Field::OptDebounce => if let Some(n) = self.parse_num(&s) { self.prof().opts.debounce_ms = Some(n); },
            Field::File(export) => {
                let p = expand_home(&s);
                let l = self.ui.lang;
                let r: Result<String, String> = if export {
                    edit::export_profile(&mut self.cfg, self.sel).and_then(|t| {
                        if let Some(d) = std::path::Path::new(&p).parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
                        std::fs::write(&p, t).map_err(|e| e.to_string())
                    }).map(|_| l.t("perfil salvo", "profile saved").to_string())
                } else {
                    std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| edit::import_profile(&mut self.cfg, &t))
                        .map(|n| { self.sel = n; l.t("perfil carregado", "profile loaded").to_string() })
                };
                let r = r.map_err(|e| format!("{s}: {e}"));
                match &r { Ok(m) => self.say(Ok(m.as_str())), Err(e) => self.say(Err(e.clone())) }
            }
            Field::ChordUnblock => if let Some(n) = self.parse_num(&s) { self.chord(|c| c.unblock_after_ms = n); },
            Field::ChordMovePx => if let Some(n) = self.parse_num(&s) { self.chord(|c| c.move_px = n); },
            Field::HeldAbortPx => if let Some(n) = self.parse_num(&s) { self.held(|h| h.abort_px = n); },
            Field::HeldStepMs(i) => if let Some(n) = self.parse_num(&s) { self.held(|h| if let Some(st) = h.steps.get_mut(i) { st.ms = n; }); },
        }
    }
    fn open_matcher(&mut self, f: MatcherField) {
        let m = self.prof().matcher.clone();
        let cur = match f { MatcherField::Process => m.process, MatcherField::Title => m.title, MatcherField::Class => m.class };
        self.edit = Some((Field::Matcher(f), cur.unwrap_or_default()));
    }
    fn pane_rows(&self) -> usize { if self.layer == 5 { 3 } else { 6 } }
    fn pane_enter(&mut self) {
        match (self.layer, self.row) {
            (5, 0) => { let p = self.prof(); p.scroll.invert = !p.scroll.invert; }
            (5, 1) => { let p = self.prof(); p.scroll.invert_h = !p.scroll.invert_h; }
            (5, _) => { let v = self.prof().scroll.lines; self.edit = Some((Field::ScrollLines, v.to_string())); }
            (6, 0) => if let Some(v) = self.prof().opts.mouse_speed { self.edit = Some((Field::OptSpeed, v.to_string())); },
            (6, 1) => if let Some(v) = self.prof().opts.ignore_v_ms { self.edit = Some((Field::OptIgnV, v.to_string())); },
            (6, 2) => if let Some(v) = self.prof().opts.ignore_h_ms { self.edit = Some((Field::OptIgnH, v.to_string())); },
            (6, 3) => { let p = self.prof(); p.opts.swap_buttons = !p.opts.swap_buttons; }
            (6, 4) => if let Some(c) = self.prof().opts.run_command.clone() { self.edit = Some((Field::OptRun, c)); },
            (6, _) => if let Some(v) = self.prof().opts.debounce_ms { self.edit = Some((Field::OptDebounce, v.to_string())); },
            _ => {}
        }
    }
    fn pane_space(&mut self) {
        match (self.layer, self.row) {
            (5, 0) => { let p = self.prof(); p.scroll.invert = !p.scroll.invert; }
            (5, 1) => { let p = self.prof(); p.scroll.invert_h = !p.scroll.invert_h; }
            (6, 0) => { let p = self.prof(); p.opts.mouse_speed = if p.opts.mouse_speed.is_some() { None } else { Some(10) }; }
            (6, 1) => { let p = self.prof(); p.opts.ignore_v_ms = if p.opts.ignore_v_ms.is_some() { None } else { Some(200) }; }
            (6, 2) => { let p = self.prof(); p.opts.ignore_h_ms = if p.opts.ignore_h_ms.is_some() { None } else { Some(400) }; }
            (6, 3) => { let p = self.prof(); p.opts.swap_buttons = !p.opts.swap_buttons; }
            (6, 4) => { let p = self.prof(); p.opts.run_command = if p.opts.run_command.is_some() { None } else { Some(String::new()) }; }
            (6, _) => { let p = self.prof(); p.opts.debounce_ms = if p.opts.debounce_ms.is_some() { None } else { Some(50) }; }
            _ => {}
        }
    }
    fn menu_enabled(&self, i: usize) -> bool {
        match i { 1 => self.sel > 0, 2 => self.sel > 1, 3 => self.sel > 0 && self.sel < self.cfg.profiles.len(), _ => true }
    }
    fn menu_run(&mut self, i: usize) {
        if !self.menu_enabled(i) { return; }
        match i {
            0 => self.sel = edit::copy_profile(&mut self.cfg, self.sel),
            1 => self.sel = edit::delete_profile(&mut self.cfg, self.sel),
            2 => self.sel = edit::move_profile(&mut self.cfg, self.sel, true),
            3 => self.sel = edit::move_profile(&mut self.cfg, self.sel, false),
            4 => {
                let n: String = edit::profile_mut(&mut self.cfg, self.sel).name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
                self.edit = Some((Field::File(true), profiles_dir().join(format!("{n}.toml")).display().to_string()));
            }
            _ => self.edit = Some((Field::File(false), profiles_dir().display().to_string() + "/")),
        }
    }
    fn editor_key(&mut self, k: KeyCode) {
        match self.action() {
            Action::Chord(_) => self.chord_key(k),
            Action::Held(_) => self.held_key(k),
            _ => self.act_edit = false,
        }
    }
    fn chord_key(&mut self, k: KeyCode) {
        let row = self.row.min(13);
        let target = if row == 0 { Some(Target::ChordDefault) } else if row >= 5 { Some(Target::ChordMap(BTNS[row - 5])) } else { None };
        match k {
            KeyCode::Esc => { self.act_edit = false; self.row = 0; }
            KeyCode::Up => self.row = (row + 13) % 14,
            KeyCode::Down => self.row = (row + 1) % 14,
            KeyCode::Char('c') if target.is_some() => { let t = target.unwrap(); let a = edit::next_kind(&self.target_action(t)); self.target_set(t, a); }
            KeyCode::Char('v') if target.is_some() => { let t = target.unwrap(); let a = edit::next_param(&self.target_action(t)); self.target_set(t, a); }
            KeyCode::Char('x') if target.is_some() => { let t = target.unwrap(); if let Action::Slow { factor, sticky } = self.target_action(t) { self.target_set(t, Action::Slow { factor, sticky: !sticky }); } }
            KeyCode::Enter => match row {
                0 => self.open_value(Target::ChordDefault),
                1 => self.chord(|c| c.block = !c.block),
                2 => if let Action::Chord(c) = self.action() { self.edit = Some((Field::ChordUnblock, c.unblock_after_ms.to_string())); },
                3 => self.chord(|c| c.unblock_on_move = !c.unblock_on_move),
                4 => if let Action::Chord(c) = self.action() { self.edit = Some((Field::ChordMovePx, c.move_px.to_string())); },
                r => self.open_value(Target::ChordMap(BTNS[r - 5])),
            },
            KeyCode::Char(' ') => match row { 1 => self.chord(|c| c.block = !c.block), 3 => self.chord(|c| c.unblock_on_move = !c.unblock_on_move), _ => {} },
            KeyCode::Backspace | KeyCode::Delete if row >= 5 => self.target_set(Target::ChordMap(BTNS[row - 5]), Action::None),
            _ => {}
        }
    }
    fn held_key(&mut self, k: KeyCode) {
        let steps = match self.action() { Action::Held(h) => h.steps.len(), _ => 0 };
        let n = 4 + steps * 2;
        let row = self.row.min(n - 1);
        let target = if row == 0 { Some(Target::HeldNormal) } else if row >= 4 && (row - 4) % 2 == 1 { Some(Target::HeldStep((row - 4) / 2)) } else { None };
        match k {
            KeyCode::Esc => { self.act_edit = false; self.row = 0; }
            KeyCode::Up => self.row = (row + n - 1) % n,
            KeyCode::Down => self.row = (row + 1) % n,
            KeyCode::Char('c') if target.is_some() => { let t = target.unwrap(); let a = edit::next_kind(&self.target_action(t)); self.target_set(t, a); }
            KeyCode::Char('v') if target.is_some() => { let t = target.unwrap(); let a = edit::next_param(&self.target_action(t)); self.target_set(t, a); }
            KeyCode::Char('x') if target.is_some() => { let t = target.unwrap(); if let Action::Slow { factor, sticky } = self.target_action(t) { self.target_set(t, Action::Slow { factor, sticky: !sticky }); } }
            KeyCode::Char('a') if steps < 3 => {
                let ms = 500 * (steps as u32 + 1);
                self.held(|h| h.steps.push(HeldStep { ms, action: Action::None }));
                self.row = 4 + steps * 2;
            }
            KeyCode::Char('d') if row >= 4 && steps > 0 => {
                let i = (row - 4) / 2;
                self.held(|h| { if i < h.steps.len() { h.steps.remove(i); } });
                self.row = row.min(4 + (steps - 1) * 2 - 1);
            }
            KeyCode::Enter => match row {
                0 => self.open_value(Target::HeldNormal),
                1 => self.held(|h| h.wait_release = !h.wait_release),
                2 => self.held(|h| h.abort = match h.abort { HeldAbort::Off => HeldAbort::Normal, HeldAbort::Normal => HeldAbort::Last, HeldAbort::Last => HeldAbort::Off }),
                3 => if let Action::Held(h) = self.action() { self.edit = Some((Field::HeldAbortPx, h.abort_px.to_string())); },
                r if (r - 4) % 2 == 0 => {
                    let i = (r - 4) / 2;
                    if let Action::Held(h) = self.action() { if let Some(s) = h.steps.get(i) { self.edit = Some((Field::HeldStepMs(i), s.ms.to_string())); } }
                }
                r => self.open_value(Target::HeldStep((r - 4) / 2)),
            },
            KeyCode::Char(' ') if row == 1 => self.held(|h| h.wait_release = !h.wait_release),
            _ => {}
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
        if let Some(i) = &mut self.menu {
            match k {
                KeyCode::Up => *i = (*i + 5) % 6,
                KeyCode::Down => *i = (*i + 1) % 6,
                KeyCode::Esc | KeyCode::Char('g') => self.menu = Option::None,
                KeyCode::Enter => { let i = *i; self.menu = Option::None; self.menu_run(i); }
                _ => {}
            }
            return false;
        }
        if self.help {
            match k {
                KeyCode::Up => self.help_scroll = self.help_scroll.saturating_sub(1),
                KeyCode::Down => self.help_scroll += 1,
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('k') | KeyCode::Char('K') => { self.help = false; self.help_scroll = 0; }
                _ => {}
            }
            return false;
        }
        if matches!(k, KeyCode::Char('k') | KeyCode::Char('K')) { self.help = true; self.help_scroll = 0; return false; } // atalhos, em qualquer tela (fora de campo de texto)
        if self.act_edit { self.editor_key(k); return false; }
        if k == KeyCode::Char('u') { self.ui.tui_theme = !self.ui.tui_theme; self.save_ui(); return false; } // subtema da TUI liga/desliga, em qualquer tela
        if k == KeyCode::Char('i') { self.ui.lang = self.ui.lang.other(); self.save_ui(); return false; } // idioma, em qualquer tela
        if self.settings {
            match k {
                KeyCode::Char('t') => { self.ui.theme = match self.ui.theme { theme::ThemeKind::Default => theme::ThemeKind::Material3, theme::ThemeKind::Material3 => theme::ThemeKind::Matugen, theme::ThemeKind::Matugen => theme::ThemeKind::Gtk, theme::ThemeKind::Gtk => theme::ThemeKind::Qt, theme::ThemeKind::Qt => theme::ThemeKind::Default }; self.save_ui() }
                KeyCode::Char('d') | KeyCode::Char('m') => self.flip_dark(),
                KeyCode::Char('e') => self.edit = Some((Field::Seed, self.ui.seed.clone())),
                KeyCode::Char('b') => {
                    self.cfg.profile_by = match self.cfg.profile_by { ProfileBy::Focus => ProfileBy::Cursor, ProfileBy::Cursor => ProfileBy::Focus };
                    let r = self.save_cfg(); let l = self.ui.lang;
                    self.say(r.map(|_| l.t("salvo", "saved")));
                }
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
            KeyCode::Char('g') => self.menu = Some(0),
            KeyCode::Up if self.layer < 5 => self.btn = (self.btn + 8) % 9,
            KeyCode::Down if self.layer < 5 => self.btn = (self.btn + 1) % 9,
            KeyCode::Up => self.row = (self.row + self.pane_rows() - 1) % self.pane_rows(),
            KeyCode::Down => self.row = (self.row + 1) % self.pane_rows(),
            KeyCode::Left => { self.sel = (self.sel + n - 1) % n; self.row = 0; },
            KeyCode::Right => { self.sel = (self.sel + 1) % n; self.row = 0; },
            KeyCode::Char(c @ '1'..='7') => { self.layer = c as usize - '1' as usize; self.row = 0; }
            KeyCode::Char('c') if self.layer < 5 => { let a = edit::next_kind(&self.action()); self.set(a) }
            KeyCode::Char('v') if self.layer < 5 => { let a = edit::next_param(&self.action()); self.set(a) }
            KeyCode::Enter if self.layer < 5 => match self.action() {
                Action::Keys { .. } | Action::Run(_) => self.open_value(Target::Main),
                Action::Chord(_) | Action::Held(_) => { self.act_edit = true; self.row = 0; }
                _ => {}
            },
            KeyCode::Enter => self.pane_enter(),
            KeyCode::Char('x') if self.layer < 5 => if let Action::Slow { factor, sticky } = self.action() { self.set(Action::Slow { factor, sticky: !sticky }) },
            KeyCode::Char('a') => { self.sel = edit::add_profile(&mut self.cfg, self.ui.lang); self.edit = Some((Field::Name, self.ui.lang.t("novo", "new").into())); }
            KeyCode::Char('d') => self.sel = edit::delete_profile(&mut self.cfg, self.sel),
            KeyCode::Char('y') => self.sel = edit::copy_profile(&mut self.cfg, self.sel),
            KeyCode::Char(' ') if self.layer >= 5 => self.pane_space(),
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
                let r = self.save_cfg();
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
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let [main, foot] = Layout::vertical([Constraint::Min(8), Constraint::Length(3)]).areas(f.area());
    let up = app.live.connected();
    let (help, msg): (String, &str) = match (&app.edit, &app.picker, app.settings) {
        (Some((fl, b)), _, _) => (format!("{} {fl:?}: {b}_  {}", l.t("editando", "editing"), l.t("(Enter ok, Esc cancela)", "(Enter ok, Esc cancels)")), ""),
        (_, Some(_), _) => (l.t("↑↓ escolher  Enter usa  m/Esc digitar manualmente", "↑↓ choose  Enter uses  m/Esc type it manually").into(), ""),
        _ if app.help => (l.t("↑↓ rolar  Esc fecha", "↑↓ scroll  Esc closes").into(), &app.msg),
        (_, _, true) => (l.t("t tema  u subtema da TUI  m claro/escuro  b perfil por  s/Esc volta  K atalhos",
            "t theme  u TUI subtheme  m light/dark  b profile by  s/Esc back  K keys").into(), &app.msg),
        _ if app.act_edit => (l.t("↑↓ campo  c tipo  K atalhos", "↑↓ field  c type  K keys").into(), &app.msg),
        _ if app.menu.is_some() => (l.t("↑↓ escolher  Enter executa  Esc fecha", "↑↓ choose  Enter run  Esc close").into(), &app.msg),
        _ if app.layer == 5 || app.layer == 6 => (l.t("↑↓ campo  espaço alterna  Enter valor  K atalhos",
            "↑↓ field  space toggle  Enter value  K keys").into(), &app.msg),
        _ => (l.t("←→ perfil  espaço liga/desliga  1-5 camada  6 rolagem  7 opções  ↑↓ botão  c tipo  K atalhos",
            "←→ profile  space on/off  1-5 layer  6 scrolling  7 options  ↑↓ button  c type  K keys").into(), &app.msg),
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
        let mut txt = format!("{}  [u]  {}\n\n{}: {:?}\n{}: {}\nseed: {}\n{}: {}\n{}: {} ({})\n{}", l.t("subtema da TUI", "TUI subtheme"), switch_text(u.tui_theme, l), l.t("tema", "theme"), u.theme, l.t("escuro", "dark"), app.ap.dark, u.seed,
            l.t("idioma", "language"), if l == Lang::Pt { "PT" } else { "EN" },
            l.t("perfil por", "profile by"), match app.cfg.profile_by { ProfileBy::Focus => l.t("foco", "focus"), ProfileBy::Cursor => l.t("cursor", "cursor") },
            l.t("o daemon lê ao iniciar; reinicie para valer", "the daemon reads it at start; restart to apply"),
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
    if app.act_edit {
        let a = app.action();
        let pname = app.prof().name.clone();
        let mut items: Vec<(String, String)> = vec![];
        match &a {
            Action::Chord(c) => {
                items.push((l.t("Padrão (sem chord)", "Default (No Chord)").into(), edit::describe(&c.default, l)));
                items.push((l.t("Bloquear botão original", "Block original button").into(), switch_text(c.block, l)));
                items.push((l.t("Desbloquear após (ms, 0 = desliga)", "Unblock after (ms, 0 = off)").into(), c.unblock_after_ms.to_string()));
                items.push((l.t("Desbloquear ao mover", "Unblock on move").into(), switch_text(c.unblock_on_move, l)));
                items.push((l.t("Mover (px)", "Move (px)").into(), c.move_px.to_string()));
                for b in BTNS {
                    items.push((format!("{} {b:?}", l.t("Chord com", "Chord with")), c.map.get(&b).map_or_else(|| l.t("— (nenhum)", "— (none)").into(), |x| edit::describe(x, l))));
                }
            }
            Action::Held(h) => {
                items.push((l.t("Normal (clique normal)", "Normal (normal click)").into(), edit::describe(&h.normal, l)));
                items.push((l.t("Esperar soltar", "Wait for release").into(), switch_text(h.wait_release, l)));
                items.push((l.t("Abortar ao mover", "Abort on move").into(), match h.abort { HeldAbort::Off => l.t("Desligado", "Off"), HeldAbort::Normal => l.t("Normal", "Normal"), HeldAbort::Last => l.t("Última", "Last") }.into()));
                items.push((l.t("Abortar após mover (px)", "Abort after move (px)").into(), h.abort_px.to_string()));
                for (i, s) in h.steps.iter().enumerate() {
                    items.push((format!("{} {} — ms", l.t("Passo", "Step"), i + 1), s.ms.to_string()));
                    items.push((format!("{} {} — {}", l.t("Passo", "Step"), i + 1, l.t("ação", "action")), edit::describe(&s.action, l)));
                }
            }
            _ => {}
        }
        let sel = app.row;
        let visible = main.height.saturating_sub(3) as usize;
        let off = sel.saturating_sub(visible.saturating_sub(1));
        let rows: Vec<Row> = items.iter().enumerate().skip(off).take(visible).map(|(i, (k, v))|
            Row::new([Cell::from(k.clone()), Cell::from(v.clone()).style(bold)]).style(if i == sel { st.selected } else { st.base })).collect();
        let head = Row::new([l.t("Campo", "Field"), l.t("Valor", "Value")]).style(st.key);
        let title = format!("{} · {} · {:?}", edit::label(&a, l), pname, BTNS[app.btn]);
        f.render_widget(Table::new(rows, [Constraint::Length(34), Constraint::Min(20)]).header(head).block(bordered(lbl(&title))), main);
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

    // direita: abas (camadas + rolagem/opções, com o nome do perfil e o matcher no título) e a tabela
    let [tabs, table] = Layout::vertical([Constraint::Length(3), Constraint::Min(5)]).areas(right);
    let layer = app.layer;
    let sel_row = app.row;
    let m = app.prof().matcher.clone();
    let d = |o: &Option<String>| o.clone().unwrap_or("-".into());
    let title = format!("{} · process={} title={} class={}", app.prof().name, d(&m.process), d(&m.title), d(&m.class));
    let names: Vec<String> = (1..=7).map(|n| match n {
        6 => l.t("Rolagem", "Scrolling").to_string(),
        7 => l.t("Opções", "Options").to_string(),
        _ => format!("{} {n}", l.t("Camada", "Layer")),
    }).collect();
    f.render_widget(Tabs::new(names).select(layer).style(st.dim).highlight_style(st.selected).block(bordered(lbl(&title))), tabs);
    let now = Instant::now();
    if layer >= 5 {
        let p = app.prof();
        let row_style = |i: usize| if i == sel_row { st.selected } else { st.base };
        let mut rows: Vec<Row> = vec![];
        if layer == 5 {
            rows.push(Row::new([Cell::from(l.t("Inverter rolagem da roda", "Invert mouse wheel scrolling")), Cell::from(switch_text(p.scroll.invert, l)).style(bold)]).style(row_style(0)));
            rows.push(Row::new([Cell::from(l.t("Inverter rolagem horizontal (tilt)", "Invert horizontal (tilt) scrolling")), Cell::from(switch_text(p.scroll.invert_h, l)).style(bold)]).style(row_style(1)));
            rows.push(Row::new([Cell::from(l.t("Linhas por giro da roda (3 = sistema)", "Lines per wheel notch (3 = system)")), Cell::from(p.scroll.lines.to_string()).style(bold)]).style(row_style(2)));
        } else {
            let off = l.t("desligado", "off");
            rows.push(Row::new([Cell::from(l.t("Sobrescrever velocidade do mouse (1-20)", "Override mouse speed (1-20)")), Cell::from(p.opts.mouse_speed.map_or(off.to_string(), |v| v.to_string())).style(bold)]).style(row_style(0)));
            rows.push(Row::new([Cell::from(l.t("Ignorar rolagem vertical repetida (ms)", "Ignore repeated vertical scroll (ms)")), Cell::from(p.opts.ignore_v_ms.map_or(off.to_string(), |v| v.to_string())).style(bold)]).style(row_style(1)));
            rows.push(Row::new([Cell::from(l.t("Ignorar rolagem horizontal repetida (ms)", "Ignore repeated horizontal scroll (ms)")), Cell::from(p.opts.ignore_h_ms.map_or(off.to_string(), |v| v.to_string())).style(bold)]).style(row_style(2)));
            rows.push(Row::new([Cell::from(l.t("Trocar botões primário e secundário", "Switch primary and secondary mouse buttons")), Cell::from(if p.opts.swap_buttons { l.t("Trocados", "Switched") } else { l.t("Padrão", "Default") }).style(bold)]).style(row_style(3)));
            rows.push(Row::new([Cell::from(l.t("Executar comando ao ativar o perfil", "Run command when profile is activated")), Cell::from(p.opts.run_command.as_ref().map_or(off.to_string(), |c| format!("\"{c}\""))).style(bold)]).style(row_style(4)));
            rows.push(Row::new([Cell::from(l.t("Ignorar cliques repetidos (ms)", "Ignore repeated button clicks (ms)")), Cell::from(p.opts.debounce_ms.map_or(off.to_string(), |v| v.to_string())).style(bold)]).style(row_style(5)));
        }
        let head = Row::new([l.t("Opção", "Option"), l.t("Valor", "Value")]).style(st.key);
        let ptitle = if layer == 5 { l.t("Rolagem", "Scrolling") } else { l.t("Opções", "Options") };
        f.render_widget(Table::new(rows, [Constraint::Length(42), Constraint::Min(12)]).header(head).block(bordered(lbl(ptitle))), table);
    } else {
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
    if let Some(mi) = app.menu {
        let items: [(&str, bool); 6] = [
            (l.t("Copiar", "Copy"), true),
            (l.t("Excluir", "Delete"), app.menu_enabled(1)),
            (l.t("Subir", "Move up"), app.menu_enabled(2)),
            (l.t("Descer", "Move down"), app.menu_enabled(3)),
            (l.t("Salvar perfil em arquivo…", "Save profile to file…"), true),
            (l.t("Carregar perfil de arquivo…", "Load profile from file…"), true),
        ];
        let w = 38.min(main.width.saturating_sub(2));
        let h = (items.len() as u16 + 2).min(main.height);
        let area = Rect::new(main.x + (main.width - w) / 2, main.y + (main.height - h) / 2, w, h);
        f.render_widget(Clear, area);
        let rows: Vec<ListItem> = items.iter().enumerate().map(|(i, (s, on))|
            ListItem::new(format!(" {s}")).style(if i == mi { st.selected } else if *on { st.base } else { st.dim })).collect();
        f.render_widget(List::new(rows).block(bordered(lbl(l.t("Ações do perfil", "Profile actions")))), area);
    }
    if app.help {
        let bold = Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
        let sp = l.t("espaço", "Space");
        let head = |s: &str| ListItem::new(Line::from(Span::styled(s.to_string(), bold)));
        let row = |key: &str, desc: &str| ListItem::new(Line::from(vec![Span::styled(format!("{key:<10}"), st.key), Span::styled(desc.to_string(), st.base)]));
        let blank = || ListItem::new("");
        // uma tecla por linha; linha em branco entre os grupos
        let items: Vec<ListItem> = vec![
            head(l.t("Global", "Global")),
            row("u", l.t("subtema da TUI", "TUI subtheme")),
            row("i", l.t("idioma", "language")),
            row("m", l.t("claro/escuro", "light/dark")),
            row("q", l.t("sair", "quit")),
            row("K", l.t("abrir/fechar esta janela (Esc também)", "open/close this window (Esc too)")),
            blank(),
            head(l.t("Principal", "Main")),
            row("←→", l.t("perfil anterior/próximo", "previous/next profile")),
            row(sp, l.t("ligar/desligar perfil (ou opção nas abas 6/7)", "profile on/off (or option in tabs 6/7)")),
            row("1-5", l.t("camada 1-5", "layer 1-5")),
            row("6", l.t("aba Rolagem", "Scrolling tab")),
            row("7", l.t("aba Opções", "Options tab")),
            row("↑↓", l.t("botão (camada) ou campo (abas 6/7)", "button (layer) or field (tabs 6/7)")),
            row("c", l.t("tipo da ação", "action type")),
            row("v", l.t("próximo parâmetro", "next parameter")),
            row("Enter", l.t("editar texto / abrir o editor", "edit text / open the editor")),
            row("a", l.t("novo perfil", "new profile")),
            row("d", l.t("excluir perfil", "delete profile")),
            row("y", l.t("copiar perfil", "copy profile")),
            row("[ / ]", l.t("mover perfil na ordem", "move profile in order")),
            row("g", l.t("menu ⋮ (copiar, excluir, ordem, arquivo)", "⋮ menu (copy, delete, order, file)")),
            row("p", l.t("matcher: processo (lista de apps)", "matcher: process (app list)")),
            row("t", l.t("matcher: título da janela", "matcher: window title")),
            row("l", l.t("matcher: classe da janela", "matcher: window class")),
            row("w", l.t("salvar config.toml", "save config.toml")),
            row("s", l.t("configurações", "settings")),
            blank(),
            head(l.t("Configurações", "Settings")),
            row("t", l.t("tema", "theme")),
            row("e", l.t("seed da cor", "color seed")),
            row("b", l.t("perfil pela janela: foco/cursor", "profile by window: focus/cursor")),
            row("s / Esc", l.t("voltar", "back")),
            blank(),
            head(l.t("Editores", "Editors")),
            row("Chord: c", l.t("tipo da ação do chord", "chord action type")),
            row("Chord: v", l.t("próximo parâmetro do chord", "chord next parameter")),
            row("Delete", l.t("limpar entrada do chord", "clear chord entry")),
            row("Held: a", l.t("adicionar passo", "add step")),
            row("Held: d", l.t("remover passo", "remove step")),
            row("↑↓", l.t("campo (editores e abas 6/7)", "field (editors and tabs 6/7)")),
            row("Enter", l.t("texto / alternar", "text / toggle")),
            row(sp, l.t("alternar valor", "toggle value")),
            row("Esc", l.t("voltar do editor", "leave the editor")),
            row(l.t("menus", "menus"), l.t("↑↓ escolher, Enter executa, Esc fecha", "↑↓ choose, Enter runs, Esc closes")),
        ];
        let w = 76.min(main.width.saturating_sub(2));
        let h = (items.len() as u16 + 2).min(main.height);
        let visible = (h as usize).saturating_sub(2);
        let off = app.help_scroll.min(items.len().saturating_sub(visible));
        let area = Rect::new(main.x + (main.width - w) / 2, main.y + (main.height - h) / 2, w, h);
        f.render_widget(Clear, area);
        f.render_widget(List::new(items.into_iter().skip(off).take(visible)).block(bordered(lbl(l.t("Atalhos", "Keybinds")))), area);
    }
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

fn profiles_dir() -> std::path::PathBuf {
    UiConfig::path().and_then(|p| p.parent().map(|d| d.join("profiles"))).unwrap_or_else(|| "profiles".into())
}

fn expand_home(p: &str) -> String {
    match (p.strip_prefix("~/"), std::env::var("HOME")) { (Some(r), Ok(h)) => format!("{h}/{r}"), _ => p.into() }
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

    fn tmp(name: &str) -> String {
        let p = std::env::temp_dir().join(format!("exoinput-tui-{name}-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p.display().to_string()
    }

    #[test]
    fn k_opens_keybinds_and_footer_stops_at_c() {
        let mut a = app();
        let t = text(&screen(&mut a, 120, 44));
        assert!(t.contains("c tipo  K atalhos"), "rodapé curto com a dica do K");
        assert!(!t.contains("g menu"), "resto das teclas mora na janelinha");
        a.key(KeyCode::Char('K'));
        let t = text(&screen(&mut a, 120, 60));
        assert!(t.contains("Atalhos") && t.contains("menu ⋮") && t.contains("salvar config.toml"), "janelinha aberta com as teclas:\n{t}");
        a.ui.lang = Lang::En;
        let t = text(&screen(&mut a, 120, 60));
        assert!(t.contains("Keybinds") && t.contains("Space") && !t.contains("espaço"), "espaço em inglês vira Space:\n{t}");
        a.ui.lang = Lang::Pt; // o resto do teste usa os textos em português
        a.key(KeyCode::Esc);
        assert!(!text(&screen(&mut a, 120, 44)).contains("Atalhos"));
        a.key(KeyCode::Char('k'));
        assert!(text(&screen(&mut a, 120, 44)).contains("Atalhos")); // minúscula também abre
        // terminal baixo: rola com ↑↓ até o fim
        let t = text(&screen(&mut a, 120, 18));
        assert!(!t.contains("Editores"), "base fora de vista em tela baixa:\n{t}");
        for _ in 0..40 { a.key(KeyCode::Down); }
        let t = text(&screen(&mut a, 120, 18));
        assert!(t.contains("Editores"), "↑↓ rola até o fim:\n{t}");
        a.key(KeyCode::Char('k'));
        assert!(!text(&screen(&mut a, 120, 44)).contains("Atalhos"));
    }

    #[test]
    fn scrolling_and_options_edit_and_save() {
        let mut a = app();
        let path = tmp("scroll_opts");
        a.path = path.clone();
        a.key(KeyCode::Char('6'));
        assert_eq!(a.layer, 5);
        a.key(KeyCode::Enter); // inverter
        a.key(KeyCode::Down); a.key(KeyCode::Enter); // inverter horizontal
        a.key(KeyCode::Down); a.key(KeyCode::Enter); // linhas
        a.key(KeyCode::Backspace); a.key(KeyCode::Char('5')); a.key(KeyCode::Enter);
        assert_eq!((a.cfg.default.scroll.invert, a.cfg.default.scroll.invert_h, a.cfg.default.scroll.lines), (true, true, 5));
        let t = text(&screen(&mut a, 110, 26));
        assert!(t.contains("Rolagem") && t.contains("Inverter rolagem da roda"));
        a.key(KeyCode::Char('7'));
        assert_eq!((a.layer, a.row), (6, 0));
        a.key(KeyCode::Char(' ')); // mouse_speed liga em 10
        a.key(KeyCode::Enter); for _ in 0..2 { a.key(KeyCode::Backspace); } a.key(KeyCode::Char('8')); a.key(KeyCode::Enter);
        a.key(KeyCode::Down); a.key(KeyCode::Char(' ')); // ignore_v = 200
        a.key(KeyCode::Down); a.key(KeyCode::Char(' ')); // ignore_h = 400
        a.key(KeyCode::Down); a.key(KeyCode::Enter);     // swap
        a.key(KeyCode::Down); a.key(KeyCode::Char(' ')); a.key(KeyCode::Enter); // run_command
        for c in "echo oi".chars() { a.key(KeyCode::Char(c)); }
        a.key(KeyCode::Enter);
        a.key(KeyCode::Down); a.key(KeyCode::Char(' ')); // debounce = 50
        assert_eq!((a.cfg.default.opts.ignore_v_ms, a.cfg.default.opts.ignore_h_ms, a.cfg.default.opts.swap_buttons, a.cfg.default.opts.run_command.as_deref(), a.cfg.default.opts.debounce_ms),
            (Some(200), Some(400), true, Some("echo oi"), Some(50)));
        let t = text(&screen(&mut a, 110, 26));
        assert!(t.contains("Opções") && t.contains("Sobrescrever velocidade do mouse") && t.contains("Ignorar cliques repetidos"));
        a.key(KeyCode::Char('w'));
        assert!(!a.err, "{}", a.msg);
        let c = Config::from_toml(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(c.default.scroll, a.cfg.default.scroll);
        assert_eq!(c.default.opts, a.cfg.default.opts);
        assert_eq!(c.default.scroll.lines, 5);
        assert_eq!(c.default.opts.mouse_speed, Some(8));
        // limites
        a.commit(Field::ScrollLines, "300".into()); assert_eq!(a.cfg.default.scroll.lines, 100);
        a.commit(Field::OptSpeed, "0".into()); assert_eq!(a.cfg.default.opts.mouse_speed, Some(1));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn menu_saves_and_loads_profile_file() {
        let mut a = app();
        a.cfg.profiles.push(Profile { name: "Game".into(), scroll: Scroll { invert: true, ..Default::default() }, ..Default::default() });
        a.sel = 1;
        a.key(KeyCode::Char('g'));
        assert_eq!(a.menu, Some(0));
        let t = text(&screen(&mut a, 110, 26));
        for s in ["Ações do perfil", "Copiar", "Excluir", "Salvar perfil em arquivo…", "Carregar perfil de arquivo…"] { assert!(t.contains(s), "faltou {s:?} em\n{t}"); }
        a.key(KeyCode::Up); assert_eq!(a.menu, Some(5));
        a.key(KeyCode::Esc); assert_eq!(a.menu, None);
        a.key(KeyCode::Char('g'));
        for _ in 0..4 { a.key(KeyCode::Down); }
        assert_eq!(a.menu, Some(4));
        a.key(KeyCode::Enter);
        assert!(matches!(a.edit, Some((Field::File(true), _))), "{:?}", a.edit);
        let path = tmp("menu");
        if let Some((_, b)) = &mut a.edit { *b = path.clone(); }
        a.key(KeyCode::Enter);
        assert!(a.edit.is_none() && !a.err, "{}", a.msg);
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("name = \"Game\"") && saved.contains("invert = true"), "{saved}");
        a.key(KeyCode::Char('g'));
        for _ in 0..5 { a.key(KeyCode::Down); }
        assert_eq!(a.menu, Some(5));
        a.key(KeyCode::Enter);
        assert!(matches!(a.edit, Some((Field::File(false), _))), "{:?}", a.edit);
        if let Some((_, b)) = &mut a.edit { *b = path.clone(); }
        a.key(KeyCode::Enter);
        assert!(a.edit.is_none() && !a.err, "{}", a.msg);
        assert_eq!((a.cfg.profiles.len(), a.sel, a.cfg.profiles[1].name.as_str()), (2, 2, "Game"));
        assert!(a.cfg.profiles[1].scroll.invert);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn chord_and_held_editors_roundtrip() {
        let mut a = app();
        edit::set_mapping(&mut a.cfg, 0, 0, Button::Left, Action::Chord(ChordCfg::default()));
        a.key(KeyCode::Enter);
        assert!(a.act_edit);
        let t = text(&screen(&mut a, 110, 26));
        assert!(t.contains("Combinação de botões (Chording)") && t.contains("Padrão (sem chord)") && t.contains("Chord com WheelRight"), "{t}");
        for _ in 0..7 { a.key(KeyCode::Char('c')); } // None -> Keys
        a.key(KeyCode::Enter); a.key(KeyCode::Char('a')); a.key(KeyCode::Char('b')); a.key(KeyCode::Enter);
        a.key(KeyCode::Down); a.key(KeyCode::Enter); // block off
        a.key(KeyCode::Down); a.key(KeyCode::Enter); for _ in 0..3 { a.key(KeyCode::Backspace); } for c in "1200".chars() { a.key(KeyCode::Char(c)); } a.key(KeyCode::Enter);
        a.key(KeyCode::Down); a.key(KeyCode::Enter); // unblock_on_move off
        a.key(KeyCode::Down); a.key(KeyCode::Enter); a.key(KeyCode::Backspace); a.key(KeyCode::Char('9')); a.key(KeyCode::Enter);
        a.key(KeyCode::Down); for _ in 0..3 { a.key(KeyCode::Char('c')); } // Left chord = Click(Left)
        if let Action::Chord(c) = a.action() { assert_eq!(c.map.get(&Button::Left), Some(&Action::Click(Button::Left))); } else { panic!() }
        a.key(KeyCode::Delete);
        if let Action::Chord(c) = a.action() { assert!(c.map.is_empty(), "Delete limpa a entrada"); } else { panic!() }
        for _ in 0..8 { a.key(KeyCode::Down); } // linha WheelRight
        for _ in 0..3 { a.key(KeyCode::Char('c')); }
        a.key(KeyCode::Char('v')); // Click(Left) -> Click(Right)
        a.key(KeyCode::Esc);
        assert!(!a.act_edit);
        let mut map = std::collections::HashMap::new();
        map.insert(Button::WheelRight, Action::Click(Button::Right));
        let chord = ChordCfg { map, default: Box::new(Action::Keys { keys: "ab".into(), timing: KeyTiming::Pressed, block: true }), block: false, unblock_after_ms: 1200, unblock_on_move: false, move_px: 9 };
        assert_eq!(a.action(), Action::Chord(chord.clone()));

        edit::set_mapping(&mut a.cfg, 0, 0, Button::Left, Action::Held(HeldCfg::default()));
        a.key(KeyCode::Enter);
        assert!(a.act_edit);
        for _ in 0..7 { a.key(KeyCode::Char('c')); } // normal -> Keys
        a.key(KeyCode::Enter); a.key(KeyCode::Char('x')); a.key(KeyCode::Enter);
        a.key(KeyCode::Down); a.key(KeyCode::Enter); // wait_release off
        a.key(KeyCode::Down); a.key(KeyCode::Enter); a.key(KeyCode::Enter); // abort Off -> Normal -> Last
        a.key(KeyCode::Down); a.key(KeyCode::Enter); a.key(KeyCode::Backspace); a.key(KeyCode::Char('8')); a.key(KeyCode::Enter);
        a.key(KeyCode::Char('a')); // passo 1: 500 ms
        a.key(KeyCode::Enter); for _ in 0..3 { a.key(KeyCode::Backspace); } for c in "700".chars() { a.key(KeyCode::Char(c)); } a.key(KeyCode::Enter);
        a.key(KeyCode::Down); for _ in 0..3 { a.key(KeyCode::Char('c')); } // Click(Left)
        a.key(KeyCode::Char('a')); a.key(KeyCode::Char('a')); // passos 2 e 3
        if let Action::Held(h) = a.action() { assert_eq!(h.steps.iter().map(|s| s.ms).collect::<Vec<_>>(), vec![700, 1000, 1500]); } else { panic!() }
        a.key(KeyCode::Char('a')); // máximo 3
        if let Action::Held(h) = a.action() { assert_eq!(h.steps.len(), 3); } else { panic!() }
        a.key(KeyCode::Char('d')); // remove o passo selecionado (o 3º)
        a.key(KeyCode::Esc);
        let held = HeldCfg { normal: Box::new(Action::Keys { keys: "x".into(), timing: KeyTiming::Pressed, block: true }),
            steps: vec![HeldStep { ms: 700, action: Action::Click(Button::Left) }, HeldStep { ms: 1000, action: Action::None }],
            wait_release: false, abort: HeldAbort::Last, abort_px: 8 };
        assert_eq!(a.action(), Action::Held(held.clone()));

        edit::set_mapping(&mut a.cfg, 0, 0, Button::Right, Action::Chord(chord.clone()));
        let back = Config::from_toml(&toml::to_string_pretty(&a.cfg).unwrap()).unwrap();
        let mut back = back;
        assert_eq!(edit::get_mapping(&mut back, 0, 0, Button::Left), Action::Held(held));
        assert_eq!(edit::get_mapping(&mut back, 0, 0, Button::Right), Action::Chord(chord));
    }

    #[test]
    fn profile_by_toggles_and_persists() {
        let mut a = app();
        let path = tmp("profile_by");
        a.path = path.clone();
        a.key(KeyCode::Char('s'));
        assert!(a.settings);
        let t = text(&screen(&mut a, 100, 24));
        assert!(t.contains("perfil por") && t.contains("foco") && t.contains("reinicie"), "{t}");
        a.key(KeyCode::Char('b'));
        assert_eq!(a.cfg.profile_by, ProfileBy::Cursor);
        assert!(!a.err, "{}", a.msg);
        let saved = Config::from_toml(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.profile_by, ProfileBy::Cursor);
        a.ui.lang = Lang::En;
        let t = text(&screen(&mut a, 100, 24));
        assert!(t.contains("profile by") && t.contains("cursor") && t.contains("restart"), "{t}");
        a.key(KeyCode::Char('b'));
        assert_eq!(a.cfg.profile_by, ProfileBy::Focus);
        assert_eq!(Config::from_toml(&std::fs::read_to_string(&path).unwrap()).unwrap().profile_by, ProfileBy::Focus);
        let _ = std::fs::remove_file(&path);
    }
}
