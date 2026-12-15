//! Editor GUI (egui) do config TOML. Uso: xmbc-gui [config.toml] (padrão ~/.config/xmbc/config.toml)
use eframe::egui::{self, Color32};
use std::fmt::Debug;
use std::mem::discriminant as disc;
use xmbc_core::edit::{self, MatcherField, BTNS, MEDIA, TIMINGS, WINOPS};
use xmbc_core::theme::{parse_hex, Roles, ThemeKind, UiConfig};
use xmbc_core::*;

fn c32((r, g, b): (u8, u8, u8)) -> Color32 { Color32::from_rgb(r, g, b) }

/// Papéis M3 -> Visuals do egui: botões preenchidos com primary, cantos de 12px.
fn visuals(r: &Roles, dark: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (primary, on_primary, on_surface, outline) = (c32(r.primary), c32(r.on_primary), c32(r.on_surface), c32(r.outline));
    v.panel_fill = c32(r.surface);
    v.window_fill = c32(r.surface_container);
    v.extreme_bg_color = c32(r.surface_container);
    v.faint_bg_color = c32(r.surface_container);
    v.error_fg_color = c32(r.error);
    v.selection.bg_fill = primary;
    v.selection.stroke.color = on_primary;
    let rad = egui::CornerRadius::same(12);
    v.window_corner_radius = rad;
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke.color = outline;
    w.noninteractive.fg_stroke.color = on_surface;
    for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] { s.corner_radius = rad; }
    w.noninteractive.corner_radius = rad;
    // Botões "tonais" do M3: fundo = surface_container misturado com primary, texto on_surface.
    // O egui usa fg_stroke de `inactive` também para texto solto (abas, menus, checkbox), então tem de contrastar com a superfície.
    let tonal = |t: f32| c32(r.surface_container).lerp_to_gamma(primary, t);
    for (s, t) in [(&mut w.inactive, 0.2), (&mut w.hovered, 0.28), (&mut w.active, 0.36), (&mut w.open, 0.2)] {
        s.weak_bg_fill = tonal(t); s.bg_fill = s.weak_bg_fill; s.fg_stroke.color = on_surface;
    }
    v
}

fn label(a: &Action) -> &'static str {
    use Action::*;
    match a {
        None => "No Change", Inherit => "Same As Default Profile", Disabled => "Disable", Keys { .. } => "Simulated Keys",
        Chord(_) => "Button Chording", Held(_) => "Button Held", Click(_) => "Click", DoubleClick(_) => "Double Click", DoubleClickDrag(_) => "Double Click Drag",
        StickyHold(_) => "Sticky Button (click-drag)", Scroll { .. } => "Wheel / Tilt", Slow { .. } => "Slow Down",
        CycleSpeed(_) => "Cycle Speed", Media(_) => "Media", Window(_) => "Window Operation", Layer(_) => "Go To Layer",
        NextLayer => "Next Layer", PrevLayer => "Previous Layer", Run(_) => "Run",
    }
}

fn pick<T: PartialEq + Copy + Debug>(ui: &mut egui::Ui, id: impl std::hash::Hash + Debug, cur: &mut T, list: &[T]) {
    egui::ComboBox::from_id_salt(id).selected_text(format!("{cur:?}")).show_ui(ui, |ui| {
        for x in list { ui.selectable_value(cur, *x, format!("{x:?}")); }
    });
}

/// Edita os parâmetros da ação; devolve a ação (possivelmente alterada).
fn params(ui: &mut egui::Ui, id: usize, mut a: Action) -> Action {
    use Action::*;
    match &mut a {
        Keys { keys, timing } => { ui.text_edit_singleline(keys); pick(ui, (id, "t"), timing, &TIMINGS); }
        Click(b) | DoubleClick(b) | DoubleClickDrag(b) | StickyHold(b) => pick(ui, (id, "b"), b, &BTNS),
        Scroll { dx, dy } => { ui.label("dx"); ui.add(egui::DragValue::new(dx)); ui.label("dy"); ui.add(egui::DragValue::new(dy)); }
        Slow { factor, sticky } => { ui.add(egui::DragValue::new(factor).range(0.05..=1.0).speed(0.01)); ui.checkbox(sticky, "sticky"); }
        CycleSpeed(v) => {
            for f in v.iter_mut() { ui.add(egui::DragValue::new(f).range(0.05..=4.0).speed(0.01)); }
            if ui.small_button("+").clicked() { v.push(1.0); }
            if v.len() > 1 && ui.small_button("−").clicked() { v.pop(); }
        }
        Media(m) => pick(ui, (id, "m"), m, &MEDIA),
        Window(w) => pick(ui, (id, "w"), w, &WINOPS),
        Layer(n) => { ui.add(egui::DragValue::new(n).range(1..=5)); }
        Run(s) => { ui.text_edit_singleline(s); }
        // shortcut: sub-mapa do chord só editável no TOML; construir editor aninhado se for necessário.
        Chord(m) => { ui.label(format!("{} entradas (edite no TOML)", m.map.len())); }
        Held(h) => { ui.label(format!("{} passos (edite no TOML)", h.steps.len())); }
        _ => {}
    }
    a
}

struct App {
    cfg: Config,
    path: String,
    ui: UiConfig,
    applied: Option<UiConfig>,
    seed_buf: String,
    settings: bool,
    sel: usize,
    layer: usize,
    picker: Option<MatcherField>,
    apps: Vec<WindowInfo>,
    kinds: Vec<Action>,
    msg: String,
}

impl App {
    fn new(cfg: Config, path: String) -> Self {
        let ui = UiConfig::load();
        // todos os tipos de Action com valores padrão, percorrendo o ciclo da lógica compartilhada
        let mut kinds = vec![Action::None];
        loop { let k = edit::next_kind(kinds.last().unwrap()); if k == Action::None { break; } kinds.push(k); }
        Self { cfg, path, seed_buf: ui.seed.clone(), ui, applied: Option::None, settings: false, sel: 0, layer: 0, picker: Option::None, apps: vec![], kinds, msg: String::new() }
    }

    fn save(&mut self) {
        self.msg = match toml::to_string_pretty(&self.cfg).map_err(|e| e.to_string()).and_then(|t| {
            if let Some(d) = std::path::Path::new(&self.path).parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
            std::fs::write(&self.path, t).map_err(|e| e.to_string())
        }) { Ok(_) => "salvo".into(), Err(e) => format!("erro: {e}") };
    }

    fn load(&mut self) {
        // erro mantém a config em memória, para não perder edições
        self.msg = match std::fs::read_to_string(&self.path).map_err(|e| e.to_string()).and_then(|s| Config::from_toml(&s).map_err(|e| e.to_string())) {
            Ok(c) => { self.cfg = c; self.sel = 0; "carregado".into() }
            Err(e) => format!("erro: {e}"),
        };
    }

    fn save_ui(&mut self) { if let Err(e) = self.ui.save() { self.msg = format!("erro ui.toml: {e}"); } }

    fn matcher_row(&mut self, ui: &mut egui::Ui, f: MatcherField, name: &str) {
        let m = &self.cfg.profiles[self.sel - 1].matcher;
        let mut s = match f { MatcherField::Process => &m.process, MatcherField::Title => &m.title, MatcherField::Class => &m.class }.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(name);
            if ui.text_edit_singleline(&mut s).changed() { edit::set_matcher(edit::profile_mut(&mut self.cfg, self.sel), f, s); }
            if ui.button("Pick running app").clicked() { self.apps = running_gui_apps(); self.picker = Some(f); }
        });
    }

    fn picker_window(&mut self, ctx: &egui::Context) {
        let Some(f) = self.picker else { return };
        let (mut open, mut chosen) = (true, Option::None);
        egui::Window::new("Apps gráficos em execução").open(&mut open).show(ctx, |ui| {
            // shortcut: running_gui_apps só preenche `process` (title/class exigiriam compositor/X11); trocar quando existir.
            let vals: Vec<String> = self.apps.iter().map(|w| match f { MatcherField::Process => &w.process, MatcherField::Title => &w.title, MatcherField::Class => &w.class }.clone()).filter(|s| !s.is_empty()).collect();
            if vals.is_empty() { ui.label("Nenhum valor disponível para este campo (digite manualmente)."); }
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| for v in vals { if ui.button(&v).clicked() { chosen = Some(v); } });
        });
        if let Some(v) = chosen { edit::set_matcher(edit::profile_mut(&mut self.cfg, self.sel), f, v); open = false; }
        if !open { self.picker = Option::None; }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let before = self.ui.clone();
        egui::Window::new("Configurações").open(&mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Tema");
                ui.selectable_value(&mut self.ui.theme, ThemeKind::Default, "Default");
                ui.selectable_value(&mut self.ui.theme, ThemeKind::Material3, "Material 3");
            });
            ui.checkbox(&mut self.ui.dark, "Escuro");
            ui.horizontal(|ui| {
                ui.label("Seed");
                let mut rgb = parse_hex(&self.ui.seed).map(|(r, g, b)| [r, g, b]).unwrap_or([0x67, 0x50, 0xA4]);
                if ui.color_edit_button_srgb(&mut rgb).changed() { self.seed_buf = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]); self.ui.seed = self.seed_buf.clone(); }
                if ui.text_edit_singleline(&mut self.seed_buf).changed() && parse_hex(&self.seed_buf).is_some() { self.ui.seed = self.seed_buf.clone(); }
            });
            if parse_hex(&self.seed_buf).is_none() { ui.colored_label(ui.visuals().error_fg_color, "seed inválida (use #RRGGBB)"); }
            ui.small("Aproximação HSL do Material 3, não o HCT completo.");
        });
        if self.ui != before { self.save_ui(); }
        self.settings = open;
    }

    fn buttons_table(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("btns").striped(true).num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
            for (i, b) in BTNS.iter().enumerate() {
                ui.label(format!("{b:?}"));
                let cur = edit::get_mapping(&mut self.cfg, self.sel, self.layer, *b);
                let mut next = cur.clone();
                egui::ComboBox::from_id_salt(("kind", i)).width(210.0).selected_text(label(&cur)).show_ui(ui, |ui| {
                    for k in &self.kinds {
                        if ui.selectable_label(disc(k) == disc(&cur), label(k)).clicked() && disc(k) != disc(&cur) { next = k.clone(); }
                    }
                });
                ui.horizontal(|ui| { next = params(ui, i, next.clone()); });
                ui.end_row();
                if next != cur { edit::set_mapping(&mut self.cfg, self.sel, self.layer, *b, next); }
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        if self.applied.as_ref() != Some(&self.ui) {
            ctx.set_visuals(match self.ui.roles() { Some(r) => visuals(&r, self.ui.dark), None if self.ui.dark => egui::Visuals::dark(), None => egui::Visuals::light() });
            self.applied = Some(self.ui.clone());
        }
        egui::Panel::top("top").show(ui, |ui| ui.horizontal(|ui| {
            if ui.button("Salvar").clicked() { self.save(); }
            if ui.button("Carregar").clicked() { self.load(); }
            if ui.button("⚙").on_hover_text("Configurações").clicked() { self.settings = true; }
            let err = self.msg.starts_with("erro");
            ui.colored_label(if err { ui.visuals().error_fg_color } else { ui.visuals().text_color() }, &self.msg);
        }));
        egui::Panel::left("profiles").show(ui, |ui| {
            ui.heading("Perfis");
            let names: Vec<String> = std::iter::once(&self.cfg.default).chain(&self.cfg.profiles).map(|p| p.name.clone()).collect();
            for (i, n) in names.iter().enumerate() { ui.selectable_value(&mut self.sel, i, n); }
            ui.horizontal(|ui| {
                if ui.button("Adicionar").clicked() { self.sel = edit::add_profile(&mut self.cfg); }
                if ui.add_enabled(self.sel > 0, egui::Button::new("Excluir")).clicked() { self.sel = edit::delete_profile(&mut self.cfg, self.sel); }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            if self.sel > 0 {
                ui.horizontal(|ui| {
                    ui.label("Nome");
                    let p = edit::profile_mut(&mut self.cfg, self.sel);
                    ui.text_edit_singleline(&mut p.name);
                });
                for (f, n) in [(MatcherField::Process, "Process"), (MatcherField::Title, "Title"), (MatcherField::Class, "Class")] { self.matcher_row(ui, f, n); }
                ui.separator();
            }
            ui.horizontal(|ui| for l in 0..5 { ui.selectable_value(&mut self.layer, l, format!("Camada {}", l + 1)); });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().show(ui, |ui| self.buttons_table(ui));
        });
        self.picker_window(ctx);
        if self.settings { self.settings_window(ctx); }
    }
}

fn main() -> eframe::Result {
    let path = std::env::args().nth(1).unwrap_or_else(|| {
        let h = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
        format!("{h}/.config/xmbc/config.toml")
    });
    // arquivo inexistente = config vazia; inválido aborta para não sobrescrevê-lo ao salvar
    let cfg = match std::fs::read_to_string(&path) {
        Ok(s) => Config::from_toml(&s).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(1) }),
        Err(_) => Config::default(),
    };
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([980.0, 640.0]), ..Default::default() };
    eframe::run_native("XMBC", opts, Box::new(|_| Ok(Box::new(App::new(cfg, path)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lum(c: Color32) -> f32 {
        let f = |x: u8| { let x = x as f32 / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn contrast(a: Color32, b: Color32) -> f32 { let (x, y) = (lum(a), lum(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }

    #[test]
    fn m3_visuals() {
        for dark in [true, false] {
            let r = xmbc_core::theme::roles("#6750A4", dark).unwrap();
            let v = visuals(&r, dark);
            assert_eq!(v.panel_fill, c32(r.surface));
            assert_eq!(v.window_corner_radius, egui::CornerRadius::same(12));
            let w = &v.widgets;
            // texto solto (abas, menus, checkbox) sobre a superfície e sobre a janela/popup; botões sobre o fundo tonal; selecionado sobre primary
            assert!(contrast(w.inactive.fg_stroke.color, v.panel_fill) >= 4.5, "texto/superfície dark={dark}");
            assert!(contrast(w.inactive.fg_stroke.color, v.window_fill) >= 4.5, "texto/popup dark={dark}");
            for s in [&w.inactive, &w.hovered, &w.active, &w.open] {
                assert!(contrast(s.fg_stroke.color, s.weak_bg_fill) >= 4.5, "botão dark={dark}");
            }
            assert!(contrast(v.selection.stroke.color, v.selection.bg_fill) >= 4.5, "selecionado dark={dark}");
        }
    }
}
