//! Editor GUI (egui) do config TOML. Uso: exoinput-gui [config.toml] (padrão ~/.config/exoinput/config.toml)
//! Visual: `~/.config/exoinput/theme.toml` (recarrega sozinho; ver docs/look.md). Clique ao vivo: socket do daemon.
use eframe::egui::{self, Color32};
use std::fmt::Debug;
use std::mem::discriminant as disc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use exoinput_core::edit::{self, MatcherField, BTNS, MEDIA, TIMINGS, WINOPS};
use exoinput_core::keyseq;
use exoinput_core::live::{Client, Live, Pulses};
use exoinput_core::look::{self, Appearance};
use exoinput_core::theme::{parse_hex, GtkSource, Lang, QtSource, Roles, ThemeKind, UiConfig};
use exoinput_core::*;

mod m3;
mod tabs;

/// Abas depois das 5 camadas (o índice de `App::layer` passa de 4 nelas).
const SCROLL_TAB: usize = 5;
const OPTS_TAB: usize = 6;

fn c32((r, g, b): (u8, u8, u8)) -> Color32 { Color32::from_rgb(r, g, b) }

/// Cor do botão apertado quando não há papéis M3 (tema Default).
const DEFAULT_HIGHLIGHT: Color32 = Color32::from_rgb(0xff, 0xb8, 0x6c);
/// Quanto da cor de destaque tinge a linha (o texto continua legível: testado abaixo).
const ROW_TINT: f32 = 0.28;

/// Papéis M3 -> Visuals do egui: botões tonais, cantos arredondados; `opacity` < 1 deixa os painéis translúcidos.
/// `neutral` (temas GTK/Qt): botões em cinza do sistema, como no libadwaita/Breeze, em vez de tingidos com a cor de destaque (M3).
/// `adwaita` (GTK -> Adwaita): seleção em pílula cinza (não azul chapada) e linhas/bordas bem mais claras, como no libadwaita.
/// `style`/`style_rad`: application style Qt lido do kdeglobals (Darkly/Breeze/Fusion/Windows), medido na VM com o KCM real
/// em cada estilo (janela 34,34,34): Darkly/Breeze = pílula cheia ~7% sem borda (raio 9/5); Fusion = 13%, raio 3, borda 1px 15%;
/// Windows 9x = quadrado (raio 0), 7%, borda/bevel 1px 15%; Darkly = aba ligada em pílula cinza (não destaque).
fn visuals(r: &Roles, dark: bool, radius: u8, opacity: f32, neutral: bool, adwaita: bool, style: exoinput_core::system::Style, style_rad: u8) -> egui::Visuals {
    use exoinput_core::system::Style;
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (primary, on_primary, on_surface, outline) = (c32(r.primary), c32(r.on_primary), c32(r.on_surface), c32(r.outline));
    let mixc = exoinput_core::system::mix;
    let qt = if neutral && !adwaita { style } else { Style::Other };
    // (raio do widget, preenchimento repouso/hover/apertado, largura da borda, cor da borda, entrada preenchida (>=0) ou lisa, seleção cinza?)
    let (wrad, a0, a1, a2, bw, border, entry_fill, sel_grey) = match qt {
        Style::Darkly => (style_rad.min(9), 0.07, 0.11, 0.17, 0.0, c32(mixc(r.surface, r.on_surface, 0.15)), 0.07, true),
        Style::Breeze => (5, 0.07, 0.11, 0.17, 0.0, c32(mixc(r.surface, r.on_surface, 0.15)), 0.07, false),
        Style::Fusion => (3, 0.13, 0.21, 0.09, 1.0, c32(mixc(r.surface, r.on_surface, 0.15)), -1.0, false),
        Style::Windows => (0, 0.07, 0.11, 0.04, 1.0, c32(mixc(r.surface, r.on_surface, 0.15)), -1.0, false),
        Style::Other if adwaita => (radius.min(9), 0.08, 0.12, 0.24, 1.0, c32(r.outline), 0.10, true),
        Style::Other if neutral => (radius.min(9), 0.09, 0.126, 0.162, 1.0, outline, -1.0, false),
        Style::Other => (radius, 0.0, 0.08, 0.16, 1.0, outline, -1.0, false),
    };
    // Adwaita: borda de controle = @borders (RGB(0 0 6/15%)); separadores/cartões ainda mais claros (cartão do libadwaita quase não tem borda)
    let line = if adwaita || qt != Style::Other { c32(mixc(r.outline, r.surface, 0.55)) } else { c32(mixc(r.outline, r.surface, 0.62)) };
    v.panel_fill = c32(r.surface).gamma_multiply(opacity);
    v.window_fill = c32(r.surface_container);
    v.extreme_bg_color = if entry_fill >= 0.0 { c32(mixc(r.surface_container, r.on_surface, entry_fill)) } else { c32(r.surface_container) }; // Adwaita/Darkly/Breeze: entrada preenchida; Fusion/Windows/M3: campo liso com borda
    v.faint_bg_color = c32(r.surface_container);
    v.error_fg_color = c32(r.error);
    v.selection.bg_fill = if sel_grey { c32(mixc(r.surface_container, r.on_surface, if qt == Style::Darkly { 0.13 } else { 0.24 })) } else { primary }; // Darkly/Adwaita: pílula cinza; M3/Fusion/Windows/Breeze: destaque
    v.selection.stroke.color = if sel_grey { on_surface } else { on_primary };
    v.window_corner_radius = egui::CornerRadius::same(radius);
    let rad = egui::CornerRadius::same(wrad);

    let w = &mut v.widgets;
    w.noninteractive.bg_stroke.color = if adwaita || qt != Style::Other { line } else if neutral { outline } else { c32(r.outline_variant) }; // GTK/Qt instalado mantém outline; Adwaita/estilos Qt usam linha suave
    w.noninteractive.fg_stroke.color = on_surface;
    for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] { s.corner_radius = rad; }
    // contorno dos controles: 1px (ou 0 nos estilos de pílula cheia); sem ele a caixa desligada de um checkbox some no fundo
    for s in [&mut w.inactive, &mut w.hovered] { s.bg_stroke = egui::Stroke::new(bw, border); }
    w.noninteractive.corner_radius = rad;
    // Botões "tonais" do M3 = secondary-container (texto on_secondary_container) com camada de estado; nos GTK/Qt ficam em cinza do sistema.
    // O egui usa fg_stroke de `inactive` também para texto solto (abas, menus, checkbox), então tem de contrastar com a superfície.
    let tonal = |t: f32| if neutral { c32(r.surface_container).lerp_to_gamma(on_surface, t) } else { c32(r.secondary_container).lerp_to_gamma(c32(r.on_secondary_container), t) };
    // fundo dos botões: M3 = secondary-container; Adwaita 1.10 = currentColor 10% (hover 15%, apertado 30%); Qt = tokens do app style; outros neutros = cinza do tema
    for (s, a) in [(&mut w.inactive, a0), (&mut w.hovered, a1), (&mut w.active, a2), (&mut w.open, a0)] {
        s.weak_bg_fill = tonal(a); s.bg_fill = s.weak_bg_fill; s.fg_stroke.color = on_surface;
    }
    v
}

/// Tema Default (sem papéis M3): o do egui, mas com texto de contraste decente (o cinza padrão é fraco demais).
fn plain_visuals(dark: bool, radius: u8, opacity: f32) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.widgets.noninteractive.fg_stroke.color = Color32::from_gray(if dark { 215 } else { 30 });
    v.panel_fill = v.panel_fill.gamma_multiply(opacity);
    v.window_corner_radius = egui::CornerRadius::same(radius);
    v
}

/// (arredondamento, espessura, linhas) de cada `[tui] border`; "double" desenha dois contornos.
fn border_style(border: &str) -> (f32, f32, u8) { match border { "plain" => (0.0, 1.0, 1), "double" => (0.0, 1.0, 2), "thick" => (0.0, 3.0, 1), _ => (7.0, 1.0, 1) } }

/// Prévia da TUI com as cores do tema atual, a borda escolhida e fonte monoespaçada (a TUI usa a do terminal).
/// A moldura é desenhada com linhas: glifos de caixa na monoespaçada do egui saem desalinhados.
fn tui_preview(ui: &mut egui::Ui, roles: Option<&Roles>, border: &str, l: Lang) {
    let col = |f: fn(&Roles) -> (u8, u8, u8), d: Color32| roles.map_or(d, |r| c32(f(r)));
    let (bg, fg, sel_bg, sel_fg, dim) = (col(|r| r.surface, Color32::from_gray(24)), col(|r| r.on_surface, Color32::from_gray(220)),
        col(|r| r.primary, Color32::from_rgb(0, 205, 205)), col(|r| r.on_primary, Color32::BLACK), col(|r| r.on_surface_variant, Color32::GRAY));
    let font = egui::FontId::monospace(14.0);
    let ch = ui.fonts_mut(|f| f.row_height(&font));
    let (rect, _) = ui.allocate_exact_size(egui::vec2(240.0, ch * 4.0 + 28.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, bg);
    let (round, w, lines) = border_style(border);
    let outer = rect.shrink(6.0);
    for i in 0..lines {
        p.rect_stroke(outer.shrink(i as f32 * 3.0), round, egui::Stroke::new(w, dim), egui::StrokeKind::Inside);
    }
    let title = l.t("Perfis", "Profiles");
    let tpos = egui::pos2(outer.left() + 12.0, outer.top() - ch / 2.0);
    let tw = p.layout_no_wrap(title.into(), font.clone(), dim).size().x;
    p.rect_filled(egui::Rect::from_min_size(tpos, egui::vec2(tw + 4.0, ch)), 0.0, bg);
    p.text(tpos + egui::vec2(2.0, 0.0), egui::Align2::LEFT_TOP, title, font.clone(), fg); // título claro sobre a borda apagada, como na TUI
    for (i, name) in ["Default", "Firefox"].iter().enumerate() {
        let row = egui::Rect::from_min_size(egui::pos2(outer.left() + 10.0, outer.top() + 12.0 + ch * i as f32 * 1.2), egui::vec2(outer.width() - 20.0, ch));
        if i == 0 { p.rect_filled(row, 0.0, sel_bg); }
        p.text(row.left_top() + egui::vec2(6.0, 0.0), egui::Align2::LEFT_TOP, name, font.clone(), if i == 0 { sel_fg } else { fg });
    }
}

/// Abre o theme.toml no editor padrão; se o arquivo não existe, cria com o modelo comentado (nunca sobrescreve).
fn open_look_file() -> Result<(), String> {
    let p = look::path().ok_or("sem HOME")?;
    if !p.exists() {
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&p, look::TEMPLATE).map_err(|e| e.to_string())?;
    }
    std::process::Command::new("xdg-open").arg(&p).spawn().map(drop).map_err(|e| format!("xdg-open: {e}"))
}

fn profiles_dir() -> std::path::PathBuf {
    UiConfig::path().and_then(|p| p.parent().map(|d| d.join("profiles"))).unwrap_or_else(|| "profiles".into())
}

fn expand_home(p: &str) -> String {
    match (p.strip_prefix("~/"), std::env::var("HOME")) { (Some(r), Ok(h)) => format!("{h}/{r}"), _ => p.into() }
}

/// Fonte do sistema pelo fontconfig (`fc-match`); None = fica com a do egui. shortcut: sem fontconfig não há fonte própria.
fn system_font(family: &str) -> Option<(Vec<u8>, u32)> {
    let q = if family.is_empty() { "sans-serif" } else { family };
    let o = std::process::Command::new("fc-match").args(["-f", "%{file}|%{index}", q]).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout).into_owned();
    let (file, idx) = s.rsplit_once('|')?;
    let idx: u32 = idx.trim().parse().unwrap_or(0);
    // Fonte variável (ex.: Adwaita Sans): o fontconfig devolve o peso como índice de instância nomeada (>= 0x10000), que o harfrust do egui não lê; usa a Regular
    if idx >= 0x10000 { return None; }
    Some((std::fs::read(file).ok()?, idx))
}

fn apply_font(ctx: &egui::Context, family: &str, size: f32, m3: bool, bold_buttons: bool) {
    let mut fd = egui::FontDefinitions::default();
    m3::install(&mut fd, m3 && family.is_empty()); // Roboto é a fonte do M3, a menos que o theme.toml/sistema peça outra
    if let Some((bytes, index)) = system_font(family).filter(|_| !m3 || !family.is_empty()) {
        let mut data = egui::FontData::from_owned(bytes);
        data.index = index;
        fd.font_data.insert("sys".into(), Arc::new(data));
        fd.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "sys".into()); // os símbolos continuam caindo nas fontes do egui
    }
    // Família "bold": títulos e rótulos fortes. M3 = Roboto Medium; sistemas = o negrito da mesma família (Adwaita Sans Bold, Cantarell Bold...), com o texto normal como reserva.
    let mut stack = fd.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if m3 && family.is_empty() { stack = vec!["roboto-medium".into(), "roboto".into()]; }
    else {
        let q = if family.is_empty() { "sans-serif:bold".to_string() } else { format!("{family}:bold") };
        if let Some((bytes, index)) = system_font(&q) {
            let mut data = egui::FontData::from_owned(bytes);
            data.index = index;
            fd.font_data.insert("sysbold".into(), Arc::new(data));
            stack.insert(0, "sysbold".into());
        }
    }
    fd.families.insert(egui::FontFamily::Name("bold".into()), stack);
    ctx.set_fonts(fd);
    // UM tamanho de fonte no app inteiro (Small, Button, Monospace... iguais); hierarquia por peso e cor. Só o título de página é maior e em negrito.
    ctx.all_styles_mut(|s| { // todos os temas (claro e escuro têm estilos separados)
        for (ts, f) in s.text_styles.iter_mut() {
            f.size = if *ts == egui::TextStyle::Heading { (size * 1.25).round() } else { size };
            if *ts == egui::TextStyle::Heading || (bold_buttons && *ts == egui::TextStyle::Button) { f.family = egui::FontFamily::Name("bold".into()); }
        }
        // espaço para respirar e alvos de clique de 32 px; o tamanho não depende do tema
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.menu_margin = egui::Margin::same(8);
        s.spacing.window_margin = egui::Margin::same(16);
        for w in [&mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active] { w.expansion = 0.0; } // sem "pulo" ao passar o mouse
    });
}

/// Combo sem contorno: egui desenha o botão do combo com uma borda; como os chips/pílulas do resto da UI são só fundo tonal, zeramos o stroke só aqui.
pub(crate) fn bare_combo<R>(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] { s.bg_stroke = egui::Stroke::NONE; }
        f(ui)
    }).inner
}

/// Texto secundário: mesmo tamanho do resto, só mais apagado.
/// Chave liga/desliga para os temas sem Material 3 (o M3 usa `m3::switch`): trilho arredondado, bolinha que desliza; ligada usa `accent` (no Adwaita, o azul do tema).
fn toggle(ui: &mut egui::Ui, on: &mut bool, accent: Color32) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(46.0, 26.0), egui::Sense::click()); // libadwaita: trilho 46x26, padding 3, bolinha 20
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, ""));
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.12);
    let (r, x) = (rect.height() / 2.0, egui::lerp(rect.left() + 13.0..=rect.right() - 13.0, t));
    ui.painter().rect(rect, r, if *on { accent } else { ui.visuals().widgets.inactive.weak_bg_fill }, egui::Stroke::new(1.0, ui.visuals().widgets.inactive.bg_stroke.color), egui::StrokeKind::Inside);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 10.0, Color32::from_gray(0xf4));
    resp
}

/// Linha "chave + rótulo": switch do M3 no tema Material 3, chave simples nos outros (nunca checkbox: é um liga/desliga).
fn switch_row(ui: &mut egui::Ui, m3: &Option<Roles>, accent: Color32, on: &mut bool, label: &str) {
    ui.horizontal(|ui| {
        match m3 { Some(r) => { m3::switch(ui, r, on, false); } None => { toggle(ui, on, accent); } }
        ui.label(label);
    });
}

fn note(ui: &mut egui::Ui, s: impl Into<String>) { ui.add(egui::Label::new(egui::RichText::new(s).weak()).wrap()); }

fn pick<T: PartialEq + Copy + Debug>(ui: &mut egui::Ui, id: impl std::hash::Hash + Debug, cur: &mut T, list: &[T]) {
    bare_combo(ui, |ui| egui::ComboBox::from_id_salt(id).selected_text(format!("{cur:?}")).show_ui(ui, |ui| {
        for x in list { ui.selectable_value(cur, *x, format!("{x:?}")); }
    }));
}

/// Edita os parâmetros da ação; devolve a ação (possivelmente alterada).
fn params(ui: &mut egui::Ui, id: usize, mut a: Action, l: Lang) -> Action {
    use Action::*;
    match &mut a {
        Keys { keys, timing, block } => {
            // formato do XMBC ({CTRL}A, {ALT}{F4}, {HOLDMS:50}r) ou ctrl+c; o que não for entendido fica vermelho (o daemon também o registra no log)
            let bad = keyseq::parse(keys).unknown;
            let mut te = egui::TextEdit::singleline(keys).hint_text("{CTRL}A   ctrl+c").desired_width(170.0);
            if !bad.is_empty() { te = te.text_color(ui.visuals().error_fg_color); }
            let r = ui.add(te);
            if !bad.is_empty() { r.on_hover_text(format!("{}: {}", l.t("não entendi", "not understood"), bad.join("  "))); }
            pick(ui, (id, "t"), timing, &TIMINGS);
            ui.checkbox(block, l.t("Bloquear o botão original", "Block original mouse input")).on_hover_text(l.t("Desmarcado: o botão do mouse passa junto com as teclas (Left -> C dispara Left e C)", "Unticked: the mouse button goes through along with the keys (Left -> C fires Left and C)"));
        }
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
        Chord(m) => {
            // editor aninhado: ações do chord usam o mesmo `params` (ids derivados do id da linha)
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(l.t("Default (No Chord)", "Default (No Chord)")).weak());
                let d = params(ui, id.wrapping_mul(131).wrapping_add(1), (*m.default).clone(), l);
                *m.default = d;
                ui.checkbox(&mut m.block, l.t("Bloquear o botão até o chord se definir", "Block original button until chord is set"));
                ui.horizontal(|ui| {
                    ui.label(l.t("Soltar após", "Unblock after"));
                    ui.add(egui::DragValue::new(&mut m.unblock_after_ms).range(0..=10_000).speed(10));
                    ui.label(l.t("ms (0 = desligado)", "ms (0 = off)"));
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut m.unblock_on_move, l.t("Soltar ao mover", "Unblock on move"));
                    ui.add(egui::DragValue::new(&mut m.move_px).range(1..=100));
                    ui.label("px");
                });
                ui.label(egui::RichText::new(l.t("Chord (botão → ação enquanto o principal está preso)", "Chord (button → action while the main button is held)")).weak());
                for (bi, b) in BTNS.iter().enumerate() {
                    let mut has = m.map.contains_key(b);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut has, format!("{b:?}")).changed() {
                            if has { m.map.insert(*b, Action::Click(*b)); } else { m.map.remove(b); }
                        }
                    });
                    if has {
                        ui.indent(("chord", id, bi), |ui| {
                            let cur = m.map.get(b).cloned().unwrap_or(Action::None);
                            let na = params(ui, id.wrapping_mul(131).wrapping_add(10 + bi), cur.clone(), l);
                            if na != cur { m.map.insert(*b, na); }
                        });
                    }
                }
                if !m.map.is_empty() && ui.small_button(l.t("Limpar chord", "Clear chord")).clicked() { m.map.clear(); }
            });
        }
        Held(h) => {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(l.t("Clique normal", "Normal click")).weak());
                let n = params(ui, id.wrapping_mul(131).wrapping_add(2), (*h.normal).clone(), l);
                *h.normal = n;
                ui.checkbox(&mut h.wait_release, l.t("Segurar a última ação até soltar", "Wait for release after the last action"));
                ui.horizontal(|ui| {
                    ui.label(l.t("Se mover o mouse", "On mouse move"));
                    pick(ui, (id, "abort"), &mut h.abort, &[HeldAbort::Off, HeldAbort::Normal, HeldAbort::Last]);
                    ui.label(">");
                    ui.add(egui::DragValue::new(&mut h.abort_px).range(1..=100));
                    ui.label("px");
                });
                ui.label(egui::RichText::new(l.t("Passos (ação depois de segurar N ms)", "Steps (action after holding N ms)")).weak());
                let mut rm: Option<usize> = Option::None; // `None` aqui é a Action::None importada pelo `use Action::*`
                for (si, st) in h.steps.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut st.ms).range(1..=60_000).speed(10));
                        ui.label("ms");
                        if ui.small_button("−").on_hover_text(l.t("Remover passo", "Remove step")).clicked() { rm = Some(si); }
                    });
                    ui.indent(("heldstep", id, si), |ui| {
                        let na = params(ui, id.wrapping_mul(131).wrapping_add(20 + si), st.action.clone(), l);
                        st.action = na;
                    });
                }
                if let Some(i) = rm { h.steps.remove(i); }
                if h.steps.len() < 3 && ui.small_button(l.t("+ passo", "+ step")).clicked() {
                    h.steps.push(HeldStep { ms: h.steps.last().map_or(500, |s| s.ms.saturating_add(500)), action: Action::None });
                }
                if h.steps.is_empty() { ui.label(l.t("Sem passos: o botão faz o clique normal.", "No steps: the button does the normal click.")); }
            });
        }
        _ => {}
    }
    a
}

struct App {
    cfg: Config,
    path: String,
    ui: UiConfig,
    ap: Appearance,
    font_key: Option<(String, u32, bool, bool)>,
    seed_buf: String,
    settings: bool,
    /// Scroll Lock ligado no daemon
    lock_on: bool,
    /// "Aplicar" clicado e ainda sem resposta do daemon
    applying: Option<Instant>,
    /// valor do slider de escala (só vira `ui.scale` ao soltar) e o zoom já aplicado ao egui
    scale_buf: f32,
    applied_scale: f32,
    err: bool,
    sel: usize,
    layer: usize,
    /// "Salvar/Carregar perfil em arquivo": (exportar?, caminho digitado)
    file: Option<(bool, String)>,
    picker: Option<MatcherField>,
    /// Mapeamento aberto na janela do editor de Chord/Button Held (índice em `BTNS`)
    editor: Option<usize>,
    apps: Vec<WindowInfo>,
    kinds: Vec<Action>,
    msg: String,
    live: Client,
    pulses: Pulses,
    live_profile: String,
}

impl App {
    fn new(cfg: Config, path: String, ctx: &egui::Context) -> Self {
        let ui = UiConfig::load();
        // todos os tipos de Action com valores padrão, percorrendo o ciclo da lógica compartilhada
        let mut kinds = vec![Action::None];
        loop { let k = edit::next_kind(kinds.last().unwrap()); if k == Action::None { break; } kinds.push(k); }
        ctx.options_mut(|o| o.zoom_with_keyboard = false); // o zoom é o da tela de configurações, que persiste
        let s0 = ui.scale();
        if (s0 - 1.0).abs() > 1e-4 { ctx.set_zoom_factor(s0); }
        let wake = ctx.clone();
        Self { cfg, path, seed_buf: ui.seed.clone(), ui, ap: Appearance::new(), font_key: None, settings: false, lock_on: false, applying: None, scale_buf: s0, applied_scale: s0, err: false, sel: 0, layer: 0, file: Option::None, picker: Option::None, editor: Option::None,
            apps: vec![], kinds, msg: String::new(), live: Client::start(move || wake.request_repaint()), pulses: Pulses::default(), live_profile: String::new() }
    }

    /// Papéis de cor quando o tema é Material 3 (liga ícones, Roboto e componentes do M3).
    fn m3(&self) -> Option<Roles> { self.ui.theme.is_m3().then(|| self.ap.roles.clone()).flatten() }

    /// Cor do botão apertado.
    fn accent(&self) -> Color32 { self.ap.roles.as_ref().map_or(DEFAULT_HIGHLIGHT, |r| c32(r.highlight)) }
    /// Destaque do tema: cor do "ligado" nos switches neutros e dos botões principais.
    fn on_color(&self) -> Color32 { self.ap.roles.as_ref().map_or(DEFAULT_HIGHLIGHT, |r| c32(r.primary)) }

    fn apply_look(&mut self, ctx: &egui::Context) {
        let l = &self.ap.look;
        let (fam, size) = self.ap.font();
        let adw = self.ui.theme == ThemeKind::Gtk && self.ui.gtk_source == GtkSource::Adwaita;
        let key = (fam, size.to_bits(), self.ui.theme.is_m3(), adw);
        if self.font_key.as_ref() != Some(&key) { apply_font(ctx, &key.0, size, key.2, key.3); self.font_key = Some(key); }
        let dark = self.ap.dark;
        // cantos: theme.toml; nos temas do sistema vale o raio do tema (botões até 9; janela/popups). Adwaita 1.10: janela/popover 15, botão 9, cartão 12.
        let rad = if adw { 15 } else if self.ui.theme.is_system() { self.ap.radius().unwrap_or(l.window.radius).max(12) } else { l.window.radius };
        let style = if self.ui.theme == ThemeKind::Qt && self.ui.qt_source == QtSource::Kde { self.ap.style() } else { exoinput_core::system::Style::Other };
        let v = match &self.ap.roles {
            Some(r) => visuals(r, dark, rad, l.window.opacity, self.ui.theme.is_system(), adw, style, self.ap.radius().unwrap_or(9)),
            None => plain_visuals(dark, rad, l.window.opacity),
        };
        let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
        ctx.set_theme(theme);
        ctx.set_visuals_of(theme, v);
    }

    /// Mensagem na barra do topo; `err` a deixa vermelha (não depende do idioma do texto).
    fn say(&mut self, r: Result<&str, String>) {
        let l = self.ui.lang;
        (self.msg, self.err) = match r { Ok(s) => (s.into(), false), Err(e) => (format!("{}: {e}", l.t("erro", "error")), true) };
    }

    fn save(&mut self) {
        let r = toml::to_string_pretty(&self.cfg).map_err(|e| e.to_string()).and_then(|t| {
            if let Some(d) = std::path::Path::new(&self.path).parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
            let tmp = format!("{}.tmp", self.path); // atômico: o daemon recarrega ao ver o arquivo mudar e não pode pegar um arquivo pela metade
            std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, &self.path)).map_err(|e| e.to_string())
        });
        let l = self.ui.lang;
        match r {
            Ok(()) if self.live.connected() => { self.applying = Some(Instant::now()); self.say(Ok(l.t("aplicando…", "applying…"))); }
            Ok(()) => self.say(Ok(l.t("salvo; o daemon está desligado, vale quando ele ligar", "saved; the daemon is off, it applies when it starts"))),
            Err(e) => self.say(Err(e)),
        }
    }

    fn load(&mut self) {
        // erro mantém a config em memória, para não perder edições
        let r = std::fs::read_to_string(&self.path).map_err(|e| e.to_string()).and_then(|s| Config::from_toml(&s).map_err(|e| e.to_string()));
        let l = self.ui.lang;
        let r = r.map(|c| { self.cfg = c; self.sel = 0; l.t("carregado", "loaded") });
        self.say(r);
    }

    fn save_ui(&mut self) { if let Err(e) = self.ui.save() { self.say(Err(format!("ui.toml: {e}"))); } }

    fn matcher_row(&mut self, ui: &mut egui::Ui, f: MatcherField, name: &str) {
        let m = &self.cfg.profiles[self.sel - 1].matcher;
        let mut s = match f { MatcherField::Process => &m.process, MatcherField::Title => &m.title, MatcherField::Class => &m.class }.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(name);
            if ui.text_edit_singleline(&mut s).changed() { edit::set_matcher(edit::profile_mut(&mut self.cfg, self.sel), f, s); }
            if ui.button(self.ui.lang.t("Escolher app em execução", "Pick running app")).clicked() { self.apps = running_gui_apps(); self.picker = Some(f); }
        });
    }

    fn picker_window(&mut self, ctx: &egui::Context) {
        let Some(f) = self.picker else { return };
        let l = self.ui.lang;
        let (mut open, mut chosen) = (true, Option::None);
        egui::Window::new(l.t("Apps gráficos em execução", "Running graphical apps")).open(&mut open).show(ctx, |ui| {
            // shortcut: running_gui_apps só preenche `process` (title/class exigiriam compositor/X11); trocar quando existir.
            let vals: Vec<String> = self.apps.iter().map(|w| match f { MatcherField::Process => &w.process, MatcherField::Title => &w.title, MatcherField::Class => &w.class }.clone()).filter(|s| !s.is_empty()).collect();
            if vals.is_empty() { ui.label(l.t("Nenhum valor disponível para este campo (digite manualmente).", "No value available for this field (type it manually).")); }
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| for v in vals { if ui.button(&v).clicked() { chosen = Some(v); } });
        });
        if let Some(v) = chosen { edit::set_matcher(edit::profile_mut(&mut self.cfg, self.sel), f, v); open = false; }
        if !open { self.picker = Option::None; }
    }

    /// Cartão de uma seção das configurações (lista "boxed" no estilo do libadwaita).
    fn card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(title).family(egui::FontFamily::Name("bold".into())));
        egui::Frame::group(ui.style()).corner_radius(12).inner_margin(16).fill(ui.visuals().faint_bg_color).show(ui, |ui| { ui.set_width(ui.available_width()); body(ui); });
    }

    /// Configurações em tela cheia, com a seta de voltar no canto superior esquerdo (Esc também volta).
    fn settings_page(&mut self, ui: &mut egui::Ui) {
        let l = self.ui.lang;
        let (m3, before, acc) = (self.m3(), self.ui.clone(), self.on_color());
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.settings = false; }
        egui::Panel::top("set_top").frame(egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(16, 12))).show(ui, |ui| ui.horizontal(|ui| {
            let back = match &m3 { Some(r) => m3::pill(ui, r, Some(m3::ic::BACK), "", false), None => ui.button("←") }.on_hover_text(l.t("Voltar (Esc)", "Back (Esc)"));
            if back.clicked() { self.settings = false; }
            ui.heading(l.t("Configurações", "Settings"));
        }));
        egui::CentralPanel::default().frame(egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::symmetric(24, 16))).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                Self::card(ui, l.t("Aparência", "Appearance"), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (k, n) in [(ThemeKind::Default, "Default"), (ThemeKind::Material3, "Material 3"), (ThemeKind::Matugen, "Matugen (wallpaper)"), (ThemeKind::Gtk, "GTK"), (ThemeKind::Qt, "Qt / KDE")] {
                            let r = match &m3 { Some(r) => m3::chip(ui, r, self.ui.theme == k, n), None => ui.selectable_label(self.ui.theme == k, n) };
                            if r.clicked() { self.ui.theme = k; }
                        }
                    });
                    if self.ui.theme == ThemeKind::Gtk {
                        // um ou outro: Adwaita (padrão do GNOME, fonte Adwaita Sans) ou o tema GTK instalado
                        ui.horizontal_wrapped(|ui| {
                            for (v, n) in [(GtkSource::Adwaita, l.t("Adwaita", "Adwaita")), (GtkSource::Installed, l.t("GTK instalado", "Installed GTK"))] {
                                let r = match &m3 { Some(r) => m3::chip(ui, r, self.ui.gtk_source == v, n), None => ui.selectable_label(self.ui.gtk_source == v, n) };
                                if r.clicked() { self.ui.gtk_source = v; }
                            }
                        });
                    }
                    if self.ui.theme == ThemeKind::Qt {
                        // um ou outro: paleta do qt6ct/qt5ct (Qt instalado) ou o tema aplicado no KDE (kdeglobals)
                        ui.horizontal_wrapped(|ui| {
                            for (v, n) in [(QtSource::Installed, l.t("Qt instalado", "Installed Qt")), (QtSource::Kde, l.t("KDE aplicado", "Applied KDE"))] {
                                let r = match &m3 { Some(r) => m3::chip(ui, r, self.ui.qt_source == v, n), None => ui.selectable_label(self.ui.qt_source == v, n) };
                                if r.clicked() { self.ui.qt_source = v; }
                            }
                        });
                    }
                    let adw = self.ui.theme == ThemeKind::Gtk && self.ui.gtk_source == GtkSource::Adwaita;
                    if self.ui.theme.is_system() {
                        note(ui, format!("{}: {}", l.t("cores, fonte e claro/escuro vêm do sistema", "colors, font and light/dark come from the system"), self.ap.sys_origin(l).unwrap_or_else(|| "…".into())));
                    }
                    // Adwaita escuro existe: só nesse tema do sistema o switch claro/escuro do app vale (no GTK instalado e no Qt manda o sistema)
                    if !self.ui.theme.is_system() || adw { switch_row(ui, &m3, acc, &mut self.ui.dark, l.t("Escuro", "Dark")); }
                    if self.ui.theme.is_m3() { note(ui, l.t("Material 3: fonte Roboto, ícones e componentes do M3 (só neste tema).", "Material 3: Roboto font, icons and M3 components (this theme only).")); }
                    if self.ui.theme == ThemeKind::Matugen {
                        match self.ap.source() {
                            Some(p) => note(ui, format!("{}: {}", l.t("cores de", "colors from"), p.display())),
                            None => note(ui, l.t("lendo o wallpaper…", "reading the wallpaper…")),
                        };
                    } else if !self.ui.theme.is_system() {
                        ui.horizontal(|ui| {
                            ui.label("Seed");
                            let mut rgb = parse_hex(&self.ui.seed).map(|(r, g, b)| [r, g, b]).unwrap_or([0x67, 0x50, 0xA4]);
                            if ui.color_edit_button_srgb(&mut rgb).changed() { self.seed_buf = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]); self.ui.seed = self.seed_buf.clone(); }
                            if ui.add(egui::TextEdit::singleline(&mut self.seed_buf).desired_width(110.0)).changed() && parse_hex(&self.seed_buf).is_some() { self.ui.seed = self.seed_buf.clone(); }
                        });
                        if parse_hex(&self.seed_buf).is_none() { ui.colored_label(ui.visuals().error_fg_color, l.t("seed inválida (use #RRGGBB)", "invalid seed (use #RRGGBB)")); }
                        note(ui, l.t("Aproximação HSL do Material 3, não o HCT completo. Use Matugen para o HCT de verdade.", "HSL approximation of Material 3, not the full HCT. Use Matugen for the real thing."));
                    }
                    for w in &self.ap.warnings { ui.colored_label(ui.visuals().error_fg_color, format!("⚠ {}", w.t(l))); }
                    note(ui, l.t("Temas só mudam cores e fonte. O layout muda só no theme.toml.", "Themes only change colors and font. Layout changes only in theme.toml."));
                });
                Self::card(ui, l.t("Subtema da TUI", "TUI subtheme"), |ui| {
                    let label = format!("{}: {}", l.t("Subtema da TUI", "TUI subtheme"), if self.ui.tui_theme { l.t("ligado (usa as cores do tema)", "on (uses the theme colors)") } else { l.t("desligado (cores do terminal)", "off (terminal colors)") });
                    switch_row(ui, &m3, acc, &mut self.ui.tui_theme, &label);
                    note(ui, l.t("Ligado: cores do tema escolhido acima. Desligado: cores do seu terminal. A fonte é sempre a do terminal (sem Roboto nem ícones lá).", "On: colors of the theme chosen above. Off: your terminal's colors. The font is always the terminal's (no Roboto or icons there)."));
                    tui_preview(ui, self.ui.tui_theme.then_some(self.ap.roles.as_ref()).flatten(), &self.ap.look.tui.border, l);
                    note(ui, l.t("Borda e largura da sidebar da TUI: [tui] no theme.toml", "TUI border and sidebar width: [tui] in theme.toml"));
                });
                Self::card(ui, l.t("Perfil pela janela", "Profile by window"), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (v, n) in [(ProfileBy::Focus, l.t("Janela em foco", "Focused window")), (ProfileBy::Cursor, l.t("Janela sob o cursor", "Window under cursor"))] {
                            let r = match &m3 { Some(r) => m3::chip(ui, r, self.cfg.profile_by == v, n), None => ui.selectable_label(self.cfg.profile_by == v, n) };
                            if r.clicked() { self.cfg.profile_by = v; }
                        }
                    });
                    note(ui, l.t("Sob o cursor: Hyprland e X11 (X11 sem teste); KDE/GNOME/sway caem no foco. O daemon lê isso ao iniciar: salve/Aplique e reinicie o serviço para valer.", "Under cursor: Hyprland and X11 (X11 untested); KDE/GNOME/sway fall back to focus. The daemon reads this at start: save/Apply and restart the service."));
                });
                Self::card(ui, l.t("Escala da interface", "Interface scale"), |ui| {
                    ui.horizontal(|ui| {
                        let mut s = self.scale_buf;
                        if ui.button("−").clicked() { s = (s - 0.1).max(0.75); self.ui.scale = s; }
                        ui.spacing_mut().slider_width = 240.0;
                        let r = ui.add(egui::Slider::new(&mut s, 0.75..=2.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)));
                        // aplica ao soltar: mudar o zoom com o slider preso faria o slider fugir do mouse
                        if r.drag_stopped() || (r.changed() && !r.dragged()) { self.ui.scale = s; }
                        if ui.button("+").clicked() { s = (s + 0.1).min(2.0); self.ui.scale = s; }
                        if ui.button(l.t("Padrão", "Reset")).clicked() { s = 1.0; self.ui.scale = s; }
                        self.scale_buf = s;
                    });
                    note(ui, l.t("Aumenta ou diminui o app inteiro, texto e botões juntos.", "Makes the whole app bigger or smaller, text and buttons together."));
                });
                Self::card(ui, l.t("Teclas simuladas", "Simulated keys"), |ui| {
                    let mut block = !self.cfg.pass_original;
                    switch_row(ui, &m3, acc, &mut block, l.t("Bloquear o botão original (Block original mouse input)", "Block original mouse input"));
                    self.cfg.pass_original = !block;
                    note(ui, l.t("Ligado (padrão do XMBC): Left mapeado para C dispara só o C. Desligado: dispara o Left e o C, em todos os mapeamentos. Vale depois de Aplicar. Cada mapeamento também tem a sua caixa.", "On (XMBC default): Left mapped to C fires only C. Off: fires Left and C, for every mapping. Takes effect after Apply. Each mapping also has its own box."));
                });
                Self::card(ui, "Scroll Lock", |ui| {
                    for (m, pt, en) in [(ScrollLock::All, "Pausar o ExoInput (padrão do XMBC)", "Pause ExoInput (XMBC default)"), (ScrollLock::Disabled, "Só os botões desativados voltam a funcionar", "Only disabled buttons come back"), (ScrollLock::Off, "Nada", "Nothing")] {
                        ui.radio_value(&mut self.cfg.scroll_lock, m, l.t(pt, en));
                    }
                    note(ui, l.t("A tecla Scroll Lock liga e desliga. Vale depois de Aplicar. Ao ligar, o daemon solta o que estiver preso (botão, tecla segurada).", "The Scroll Lock key toggles it. Takes effect after Apply. When it turns on, the daemon releases anything held (button, held key)."));
                });
                Self::card(ui, l.t("Arquivo de customização", "Customization file"), |ui| {
                    let path = look::path().map_or("~/.config/exoinput/theme.toml".into(), |p| p.display().to_string());
                    ui.label(egui::RichText::new(&path).monospace());
                    note(ui, l.t("Fonte, tamanho, cores, largura da sidebar, cantos e transparência. Recarrega sozinho ao salvar.", "Font, size, colors, sidebar width, corners and transparency. Reloads by itself when saved."));
                    if ui.button(l.t("Abrir theme.toml", "Open theme.toml")).clicked() {
                        let r = open_look_file();
                        self.say(r.map(|_| l.t("aberto no seu editor", "opened in your editor")).map_err(|e| e));
                    }
                    if !self.msg.is_empty() { ui.colored_label(if self.err { ui.visuals().error_fg_color } else { ui.visuals().text_color() }, &self.msg); }
                });
            });
        });
        if self.ui != before { self.save_ui(); }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let l = self.ui.lang;
        let up = self.live.connected();
        let (hi, m3, sw_col) = (self.accent(), self.m3(), self.on_color());
        let dim = ui.visuals().widgets.noninteractive.fg_stroke.color.gamma_multiply(0.65);
        ui.add_space(4.0);
        ui.heading(l.t("Perfis", "Profiles"));
        ui.add_space(4.0);
        let rows: Vec<(String, String, bool)> = std::iter::once(&self.cfg.default).chain(&self.cfg.profiles).enumerate()
            .map(|(i, p)| (p.name.clone(), edit::matcher_summary(&p.matcher, i == 0, l), p.disabled)).collect();
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - if m3.is_some() { 110.0 } else { 70.0 }).show(ui, |ui| {
            for (i, (name, sub, off)) in rows.iter().enumerate() {
                // linha inteira clicável, com o selecionado em destaque tonal (M3 = secondary-container; os outros = cinza do tema)
                let sel_fill = match &m3 { Some(r) => c32(r.secondary_container),
                    None if self.ui.theme == ThemeKind::Gtk && self.ui.gtk_source == GtkSource::Adwaita => match &self.ap.roles {
                        Some(r) => c32(exoinput_core::system::mix(exoinput_core::system::mix(r.surface, r.on_surface, 0.06), r.on_surface, 0.08)),
                        None => ui.visuals().selection.bg_fill,
                    },
                    None => ui.visuals().widgets.hovered.weak_bg_fill };
                let fill = if self.sel == i { sel_fill } else { Color32::TRANSPARENT };
                let mut sw = false;
                let row = egui::Frame::new().fill(fill).corner_radius(10).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if i == 0 { ui.add_space(if m3.is_some() { 40.0 } else { ui.spacing().icon_width }); } // alinha com as caixas dos outros
                        else {
                            let mut on = !*off;
                            let tip = l.t("Ligar/desligar este perfil", "Turn this profile on/off");
                            sw = match &m3 { Some(r) => m3::switch(ui, r, &mut on, true), None => toggle(ui, &mut on, sw_col) }.on_hover_text(tip).changed();
                            if sw { edit::profile_mut(&mut self.cfg, i).disabled = !on; }
                        }
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                if up && self.live_profile == *name { ui.colored_label(hi, "●").on_hover_text(l.t("perfil ativo agora", "active right now")); }
                                let t = egui::RichText::new(name); // linha de sidebar é peso normal no Adwaita
                                ui.label(if *off { t.strikethrough() } else { t });
                            });
                            ui.label(egui::RichText::new(sub).color(dim));
                        });
                    });
                });
                if row.response.contains_pointer() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    if !sw && ui.input(|i| i.pointer.primary_clicked()) { self.sel = i; }
                }
                ui.add_space(2.0);
            }
        });
        ui.separator();
        let (can_del, can_up, can_down) = (self.sel > 0, self.sel > 1, self.sel > 0 && self.sel < self.cfg.profiles.len());
        let tip = l.t("O primeiro perfil da lista que casa com a janela vence", "The first profile in the list that matches the window wins");
        // só "Adicionar" fica à vista; o resto (copiar, excluir, ordem, arquivo) mora no menu ⋮
        let (add, more) = ui.horizontal(|ui| match &m3 {
            Some(r) => (m3::fab(ui, r, m3::ic::ADD, l.t("Adicionar", "Add")).clicked(), m3::pill(ui, r, Some(m3::ic::MORE), "", false).on_hover_text(l.t("Mais ações", "More actions"))),
            None => (ui.button(l.t("Adicionar", "Add")).clicked(), ui.button("⋮").on_hover_text(l.t("Mais ações", "More actions"))),
        }).inner;
        let mut act = 0;
        egui::Popup::menu(&more).show(|ui| {
            ui.set_min_width(200.0);
            if ui.button(l.t("Copiar", "Copy")).clicked() { act = 1; }
            if ui.add_enabled(can_del, egui::Button::new(l.t("Excluir", "Delete"))).clicked() { act = 2; }
            if ui.add_enabled(can_up, egui::Button::new(l.t("Subir", "Move up"))).on_hover_text(tip).clicked() { act = 3; }
            if ui.add_enabled(can_down, egui::Button::new(l.t("Descer", "Move down"))).on_hover_text(tip).clicked() { act = 4; }
            ui.separator();
            if ui.button(l.t("Salvar perfil em arquivo…", "Save profile to file…")).clicked() { act = 5; }
            if ui.button(l.t("Carregar perfil de arquivo…", "Load profile from file…")).clicked() { act = 6; }
        });
        if add { self.sel = edit::add_profile(&mut self.cfg, l); }
        match act {
            1 => self.sel = edit::copy_profile(&mut self.cfg, self.sel),
            2 => self.sel = edit::delete_profile(&mut self.cfg, self.sel),
            3 => self.sel = edit::move_profile(&mut self.cfg, self.sel, true),
            4 => self.sel = edit::move_profile(&mut self.cfg, self.sel, false),
            5 => { let n: String = edit::profile_mut(&mut self.cfg, self.sel).name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
                   self.file = Some((true, profiles_dir().join(format!("{n}.toml")).display().to_string())); }
            6 => self.file = Some((false, profiles_dir().display().to_string() + "/")),
            _ => {}
        }
    }

    /// Janela de caminho para salvar/carregar um perfil (sem diálogo nativo: não puxa GTK/portal só para isso).
    fn file_window(&mut self, ctx: &egui::Context) {
        let Some((export, mut path)) = self.file.clone() else { return };
        let l = self.ui.lang;
        let (mut open, mut go) = (true, false);
        egui::Window::new(if export { l.t("Salvar perfil em arquivo", "Save profile to file") } else { l.t("Carregar perfil de arquivo", "Load profile from file") }).open(&mut open).show(ctx, |ui| {
            ui.label(l.t("Arquivo (.toml):", "File (.toml):"));
            ui.add(egui::TextEdit::singleline(&mut path).desired_width(440.0));
            if !export {
                let mut files: Vec<_> = std::fs::read_dir(profiles_dir()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
                files.sort();
                for f in files { if ui.button(f.file_name().unwrap().to_string_lossy()).clicked() { path = f.display().to_string(); } }
            }
            go = ui.button(l.t("OK", "OK")).clicked();
        });
        self.file = Some((export, path.clone()));
        if go {
            let p = expand_home(&path);
            let r = if export {
                edit::export_profile(&mut self.cfg, self.sel).and_then(|s| {
                    if let Some(d) = std::path::Path::new(&p).parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
                    std::fs::write(&p, s).map_err(|e| e.to_string())
                }).map(|_| l.t("perfil salvo", "profile saved").to_string())
            } else {
                std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| edit::import_profile(&mut self.cfg, &s)).map(|n| { self.sel = n; l.t("perfil carregado", "profile loaded").to_string() })
            };
            let r = r.map_err(|e| format!("{path}: {e}"));
            match &r { Ok(m) => self.say(Ok(m)), Err(e) => self.say(Err(e.clone())) }
            if r.is_ok() { open = false; }
        }
        if !open { self.file = Option::None; }
    }

    fn buttons_table(&mut self, ui: &mut egui::Ui) {
        let l = self.ui.lang;
        let (hi, now) = (self.accent(), Instant::now());
        let mut open_editor: Option<usize> = Option::None;
        egui::Grid::new("btns").striped(false).num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
            for (i, b) in BTNS.iter().enumerate() {
                let name = format!("{b:?}");
                let lvl = self.pulses.level(&name, now);
                let bg = ui.painter().add(egui::Shape::Noop); // fica atrás do texto; preenchido depois que sei o tamanho da linha
                let first = ui.label(&name);
                let cur = edit::get_mapping(&mut self.cfg, self.sel, self.layer, *b);
                let mut next = cur.clone();
                let combo = bare_combo(ui, |ui| egui::ComboBox::from_id_salt(("kind", i)).width(210.0).selected_text(edit::label(&cur, l)).show_ui(ui, |ui| {
                    for k in &self.kinds {
                        if ui.selectable_label(disc(k) == disc(&cur), edit::label(k, l)).clicked() && disc(k) != disc(&cur) { next = k.clone(); }
                    }
                }));
                // Chord/Held têm formulário grande: resumo + botão abrindo a janela (senão a linha esticaria demais na tabela)
                let modal = matches!(cur, Action::Chord(_) | Action::Held(_));
                let par = ui.horizontal(|ui| {
                    if modal {
                        ui.label(edit::describe(&cur, l));
                        if ui.small_button(l.t("Editar…", "Edit…")).clicked() { open_editor = Some(i); }
                    } else { next = params(ui, i, next.clone(), l); }
                });
                if lvl > 0.0 {
                    let row = first.rect.union(combo.response.rect).union(par.response.rect).expand2(egui::vec2(8.0, 3.0));
                    ui.painter().set(bg, egui::Shape::rect_filled(row, 6.0, hi.gamma_multiply(ROW_TINT * lvl)));
                    let bar = egui::Rect::from_min_max(row.left_top(), egui::pos2(row.left() + 4.0, row.bottom()));
                    ui.painter().rect_filled(bar, 2.0, hi.gamma_multiply(lvl));
                }
                ui.end_row();
                if next != cur { edit::set_mapping(&mut self.cfg, self.sel, self.layer, *b, next); }
            }
        });
        if open_editor.is_some() { self.editor = open_editor; }
    }
    /// Editor de Chord/Button Held numa janela à parte (o formulário não cabe na linha da tabela).
    fn editor_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.editor else { return };
        let l = self.ui.lang;
        let mut a = edit::get_mapping(&mut self.cfg, self.sel, self.layer, BTNS[i]);
        let mut open = true;
        let title = format!("{} · {:?} — {}", edit::label(&a, l), BTNS[i], edit::profile_mut(&mut self.cfg, self.sel).name);
        let mut changed = false;
        egui::Window::new(title).open(&mut open).collapsible(false).resizable(true).default_width(430.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                let na = params(ui, 1_000_000 + i, a.clone(), l);
                if na != a { a = na; changed = true; }
            });
        });
        let still = matches!(a, Action::Chord(_) | Action::Held(_));
        if changed { edit::set_mapping(&mut self.cfg, self.sel, self.layer, BTNS[i], a); }
        if !open || !still { self.editor = Option::None; }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        // janela transparente: o fundo é o painel (com alpha); sem isso o egui pintaria cinza escuro por baixo
        if self.ap.look.window.opacity < 1.0 { [0.0; 4] } else { Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32() }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        for e in self.live.poll() { match e {
            Live::Profile(n) => self.live_profile = n,
            Live::Lock(on) => self.lock_on = on,
            Live::Reload(ok) if self.applying.take().is_some() => { let l = self.ui.lang; self.say(if ok { Ok(l.t("aplicado", "applied")) } else { Err(l.t("o daemon recusou o arquivo (veja o log: journalctl --user -u exoinput); continua valendo o anterior", "the daemon rejected the file (see journalctl --user -u exoinput); the previous one stays active").into()) }); }
            e => self.pulses.apply(&e),
        } }
        if self.applying.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) { self.applying = None; let l = self.ui.lang; self.say(Err(l.t("salvo, mas o daemon não confirmou (versão antiga?)", "saved, but the daemon did not confirm (old version?)").into())); }
        if self.ap.update(&self.ui) { self.apply_look(ctx); }
        // enquanto algo brilha, ~60 quadros/s; parado, só acorda para olhar se o theme.toml mudou
        ctx.request_repaint_after(Duration::from_millis(if self.pulses.active(Instant::now()) { 16 } else { 500 }));
        if (self.ui.scale() - self.applied_scale).abs() > 1e-4 {
            let s = self.ui.scale();
            let cur = ctx.content_rect().size(); // em pontos egui (zoom antigo)
            ctx.set_zoom_factor(s);
            // a janela encolhe/cresce com o zoom: pontos nativos = pontos egui × zoom, limitado ao monitor
            let mut sz = cur * s;
            if let Some(m) = ctx.input(|i| i.viewport().monitor_size) { sz = egui::vec2(sz.x.min(m.x), sz.y.min(m.y)); }
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(sz));
            self.applied_scale = s; self.scale_buf = s;
        }
        if self.settings { self.settings_page(ui); return; }
        let l = self.ui.lang;
        let adw = self.ui.theme == ThemeKind::Gtk && self.ui.gtk_source == GtkSource::Adwaita;
        let (m3, sys) = (self.m3(), self.ui.theme.is_system() && !adw); // no Adwaita o claro/escuro é o switch do app, não o do sistema
        // headerbar do libadwaita 1.10: #ffffff no claro, #2e2e32 no escuro (o mesmo tom do sidebar), diferente do corpo da janela
        let top_frame = { let f = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(12, 10));
            match (adw, &self.ap.roles) { (true, Some(r)) => f.fill(c32(if self.ap.dark { exoinput_core::system::mix(r.surface, r.on_surface, 0.06) } else { r.surface_container })), _ => f } };
        egui::Panel::top("top").frame(top_frame).show(ui, |ui| ui.horizontal(|ui| {
            let (save_t, load_t, set_t) = (l.t("Aplicar", "Apply"), l.t("Carregar", "Load"), l.t("Configurações", "Settings"));
            let (save, load, set) = match &m3 {
                Some(r) => (m3::pill(ui, r, Some(m3::ic::CHECK), save_t, true).on_hover_text(l.t("Salva e o daemon passa a usar já", "Saves, and the daemon starts using it right away")).clicked(), m3::pill(ui, r, Some(m3::ic::LOAD), load_t, false).clicked(),
                    m3::pill(ui, r, Some(m3::ic::SETTINGS), "", false).on_hover_text(set_t).clicked()),
                None => {
                    // GTK/Adwaita: ação sugerida = botão cheio na cor de destaque; no Qt/KDE: Breeze tinge o botão "default" (medido),
                    // Fusion dá contorno de foco; Darkly e Windows 9x deixam o botão normal (medido no KCM).
                    let sb = match (&self.ap.roles, self.ui.theme, self.ap.style(), self.ui.qt_source) {
                        (Some(r), ThemeKind::Gtk, _, _) => egui::Button::new(egui::RichText::new(save_t).color(c32(r.on_primary))).fill(c32(r.primary)).stroke(egui::Stroke::NONE),
                        (Some(r), ThemeKind::Qt, exoinput_core::system::Style::Breeze, QtSource::Kde) => egui::Button::new(save_t).fill(c32(exoinput_core::system::mix(r.surface, r.primary, 0.27))),
                        (Some(r), ThemeKind::Qt, exoinput_core::system::Style::Fusion, QtSource::Kde) => egui::Button::new(save_t).stroke(egui::Stroke::new(1.0, c32(r.primary))),
                        _ => egui::Button::new(save_t),
                    };
                    (ui.add(sb).on_hover_text(l.t("Salva e o daemon passa a usar já", "Saves, and the daemon starts using it right away")).clicked(), ui.button(load_t).clicked(), ui.button("⚙").on_hover_text(set_t).clicked())
                }
            };
            if save { self.save(); } if load { self.load(); } if set { self.settings = true; }
            ui.colored_label(if self.err { ui.visuals().error_fg_color } else { ui.visuals().text_color() }, &self.msg);
            if !self.ap.warnings.is_empty() { ui.colored_label(ui.visuals().error_fg_color, "⚠").on_hover_text(self.ap.warnings.iter().map(|w| w.t(l)).collect::<Vec<_>>().join("\n")); }
            // da direita para a esquerda: idioma, claro/escuro, estado do daemon
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let lang = self.ui.lang;
                let lang_tip = l.t("Idioma", "Language");
                for (v, n) in [(Lang::En, "EN"), (Lang::Pt, "PT")] {
                    let r = match &m3 { Some(r) => m3::chip(ui, r, lang == v, n), None => ui.selectable_label(lang == v, n) };
                    if r.on_hover_text(lang_tip).clicked() { self.ui.lang = v; }
                }
                ui.add_space(8.0);
                // nos temas GTK/Qt quem manda é o sistema: o switch mostra o modo dele e fica desabilitado
                let mut dark = self.ap.dark;
                let tip = if sys { l.t("segue o tema do sistema", "follows the system theme") } else { l.t("Tema claro/escuro", "Light/dark theme") };
                ui.add_enabled_ui(!sys, |ui| match &m3 {
                    Some(r) => { m3::icon_label(ui, r, m3::ic::DARK); m3::switch(ui, r, &mut dark, false).on_hover_text(tip); m3::icon_label(ui, r, m3::ic::LIGHT); }
                    None => { ui.selectable_value(&mut dark, true, l.t("Escuro", "Dark")).on_hover_text(tip); ui.selectable_value(&mut dark, false, l.t("Claro", "Light")).on_hover_text(tip); }
                });
                if !sys && dark != self.ap.dark { self.ui.dark = dark; }
                if self.ui.lang != lang || (!sys && self.ui.dark != self.ap.dark) { self.save_ui(); }
                ui.add_space(8.0);
                let up = self.live.connected();
                let (dot, tip) = if up { (Color32::from_rgb(0x4c, 0xaf, 0x50), l.t("daemon conectado: os cliques acendem aqui", "daemon connected: clicks light up here")) }
                    else { (Color32::GRAY, l.t("daemon desligado: nada acende (systemctl --user start exoinput)", "daemon off: nothing lights up (systemctl --user start exoinput)")) };
                ui.colored_label(dot, "●").on_hover_text(tip);
                if self.lock_on && self.cfg.scroll_lock != ScrollLock::Off {
                    let s = if self.cfg.scroll_lock == ScrollLock::All { l.t("Scroll Lock: ExoInput pausado", "Scroll Lock: ExoInput paused") } else { l.t("Scroll Lock: desativados voltam", "Scroll Lock: disabled buttons back") };
                    ui.colored_label(ui.visuals().error_fg_color, s).on_hover_text(l.t("Aperte Scroll Lock de novo para voltar ao normal", "Press Scroll Lock again to go back to normal"));
                }
            });
        }));
        let side = self.ap.look.window.sidebar_width;
        // Adwaita: barra lateral num tom de gráfico (sidebar_bg_color), um pouco mais escura que a janela
        let mut side_frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::same(14));
        if self.ui.theme == ThemeKind::Gtk && self.ui.gtk_source == GtkSource::Adwaita {
            if let Some(r) = &self.ap.roles { side_frame = side_frame.fill(c32(exoinput_core::system::mix(r.surface, r.on_surface, 0.06))); }
        }
        egui::Panel::left(("profiles", side as u32)).frame(side_frame).resizable(true).default_size(side).size_range(180.0..=600.0).show(ui, |ui| self.sidebar(ui));
        let m3 = self.m3();
        // rodapé "Informações do perfil" (como no XMBC); precisa vir antes do CentralPanel
        egui::Panel::bottom("pinfo").frame(egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(20, 10))).show(ui, |ui| {
            let l = self.ui.lang;
            ui.label(egui::RichText::new(l.t("Informações do perfil", "Profile Information")).family(egui::FontFamily::Name("bold".into())));
            tabs::info(ui, edit::profile_mut(&mut self.cfg, self.sel), self.sel == 0, l);
        });
        egui::CentralPanel::default().frame(egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::symmetric(20, 14))).show(ui, |ui| {
            let l = self.ui.lang;
            if self.sel > 0 {
                ui.horizontal(|ui| {
                    ui.label(l.t("Nome", "Name"));
                    let p = edit::profile_mut(&mut self.cfg, self.sel);
                    ui.text_edit_singleline(&mut p.name);
                });
                for (f, n) in [(MatcherField::Process, l.t("Processo", "Process")), (MatcherField::Title, l.t("Título", "Title")), (MatcherField::Class, l.t("Classe", "Class"))] { self.matcher_row(ui, f, n); }
                ui.separator();
            }
            // abas: camadas 0..=4, depois Scrolling (SCROLL_TAB) e Options (OPTS_TAB)
            let titles: Vec<String> = (0..5).map(|i| edit::layer_title(edit::profile_mut(&mut self.cfg, self.sel), i, l))
                .chain([l.t("Rolagem", "Scrolling").to_string(), l.t("Opções", "Options").to_string()]).collect();
            ui.horizontal_wrapped(|ui| for (i, n) in titles.iter().enumerate() {
                let r = match &m3 { Some(r) => m3::chip(ui, r, self.layer == i, n), None => ui.selectable_label(self.layer == i, n) };
                if r.clicked() { self.layer = i; }
            });
            ui.add_space(6.0);
            match self.layer {
                SCROLL_TAB => tabs::scrolling(ui, edit::profile_mut(&mut self.cfg, self.sel), l),
                OPTS_TAB => tabs::options(ui, edit::profile_mut(&mut self.cfg, self.sel), l),
                i => {
                    let p = edit::profile_mut(&mut self.cfg, self.sel);
                    let mut name = p.layer_meta.get(i).map(|m| m.name.clone()).unwrap_or_default();
                    let mut skip = p.layer_meta.get(i).is_some_and(|m| m.skip_cycle);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(l.t("Nome da camada", "Layer name"));
                        if ui.add(egui::TextEdit::singleline(&mut name).desired_width(220.0)).changed() { edit::set_layer_meta(p, i, |m| m.name = name.clone()); }
                        if ui.checkbox(&mut skip, l.t("Pular nos comandos Próxima/Anterior", "Disable in Next/Previous layer commands")).changed() { edit::set_layer_meta(p, i, |m| m.skip_cycle = skip); }
                    });
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().show(ui, |ui| self.buttons_table(ui));
                }
            }
        });
        self.picker_window(ctx);
        self.file_window(ctx);
        self.editor_window(ctx);
    }
}

fn main() -> eframe::Result {
    exoinput_core::migrate_old_config();
    let path = std::env::args().nth(1).unwrap_or_else(|| {
        let h = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
        format!("{h}/.config/exoinput/config.toml")
    });
    // arquivo inexistente = config vazia; inválido aborta para não sobrescrevê-lo ao salvar
    let cfg = match std::fs::read_to_string(&path) {
        Ok(s) => Config::from_toml(&s).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(1) }),
        Err(_) => Config::default(),
    };
    // app_id fixo: é por ele que as regras de blur do compositor (docs/look.md) reconhecem a janela
    // transparente só se o theme.toml pedir (opacity < 1; mudar isso exige reiniciar): janela opaca é mais barata e não depende do compositor
    let transparent = look::path().map_or(false, |p| look::load_from(&p).look.window.opacity < 1.0);
    let s0 = UiConfig::load().scale(); // a janela nasce do tamanho do zoom salvo (App::new aplica o zoom)
    let vp = egui::ViewportBuilder::default().with_inner_size([1040.0 * s0, 660.0 * s0]).with_app_id("exoinput").with_transparent(transparent);
    eframe::run_native("ExoInput", eframe::NativeOptions { viewport: vp, multisampling: 4, ..Default::default() }, Box::new(|cc| Ok(Box::new(App::new(cfg, path, &cc.egui_ctx)))))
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
    fn every_tui_border_style_has_a_look() {
        assert_eq!(border_style("rounded"), (7.0, 1.0, 1));
        assert!(border_style("plain").0 == 0.0 && border_style("thick").1 > 1.0 && border_style("double").2 == 2);
        assert_eq!(border_style("qualquer coisa"), border_style("rounded")); // igual à TUI: nome desconhecido = rounded
    }

    #[test]
    fn m3_visuals() {
        for neutral in [false, true] { for dark in [true, false] {
            let r = exoinput_core::theme::roles("#6750A4", dark).unwrap();
            let v = visuals(&r, dark, 12, 1.0, neutral, false, exoinput_core::system::Style::Other, 9);
            assert_eq!(v.panel_fill, c32(r.surface));
            assert_eq!(v.window_corner_radius, egui::CornerRadius::same(12));
            let w = &v.widgets;
            // texto solto (abas, menus, checkbox) sobre a superfície e sobre a janela/popup; botões sobre o fundo tonal; selecionado sobre primary
            assert!(contrast(w.inactive.fg_stroke.color, v.panel_fill) >= 4.5, "texto/superfície dark={dark} neutral={neutral}");
            assert!(contrast(w.inactive.fg_stroke.color, v.window_fill) >= 4.5, "texto/popup dark={dark}");
            for s in [&w.inactive, &w.hovered, &w.active, &w.open] {
                assert!(contrast(s.fg_stroke.color, s.weak_bg_fill) >= 4.5, "botão dark={dark} neutral={neutral}");
            }
            assert!(contrast(v.selection.stroke.color, v.selection.bg_fill) >= 4.5, "selecionado dark={dark}");
        } }
    }

    /// A linha do botão apertado é tingida com o destaque: o texto precisa continuar legível por cima (nos dois modos e no destaque padrão).
    #[test]
    fn unchecked_checkbox_outline_is_visible() {
        for dark in [true, false] {
            let r = exoinput_core::theme::roles("#6750A4", dark).unwrap();
            let v = visuals(&r, dark, 12, 1.0, false, false, exoinput_core::system::Style::Other, 9);
            assert!(contrast(v.widgets.inactive.bg_stroke.color, v.panel_fill) >= 3.0, "dark={dark}"); // 3:1 é o mínimo do WCAG para componentes de UI
        }
    }

    #[test]
    fn pressed_row_text_stays_readable() {
        for dark in [true, false] {
            let r = exoinput_core::theme::roles("#6750A4", dark).unwrap();
            for hi in [c32(r.highlight), DEFAULT_HIGHLIGHT] {
                let row = c32(r.surface).lerp_to_gamma(hi, ROW_TINT);
                assert!(contrast(c32(r.on_surface), row) >= 4.5, "dark={dark} hi={hi:?} ratio={}", contrast(c32(r.on_surface), row));
            }
        }
        let plain = plain_visuals(true, 12, 1.0);
        assert!(contrast(plain.widgets.noninteractive.fg_stroke.color, plain.panel_fill.lerp_to_gamma(DEFAULT_HIGHLIGHT, ROW_TINT)) >= 4.5);
    }

    /// Adwaita: seleção é pílula cinza (não a cor primária chapada) e o texto continua legível; linhas/cartões mais claros que os controles.
    #[test]
    fn params_edits_chord_and_held_without_losing_fields() {
        let ctx = egui::Context::default();
        let orig_c = Action::Chord(ChordCfg { block: false, unblock_after_ms: 900, move_px: 7, ..Default::default() });
        let orig_h = Action::Held(HeldCfg { steps: vec![HeldStep { ms: 500, action: Action::Click(Button::Right) }], ..Default::default() });
        let (mut c, mut h) = (orig_c.clone(), orig_h.clone());
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            c = params(ui, 7, c.clone(), Lang::En);
            h = params(ui, 8, h.clone(), Lang::En);
        });
        out.textures_delta.clear(); // sem renderer no teste; senão o epaint reclama do delta não aplicado
        assert_eq!(c, orig_c, "chord perdeu campos ao desenhar o editor");
        assert_eq!(h, orig_h, "held perdeu campos ao desenhar o editor");
    }

    #[test]
    fn qt_application_styles_drive_widget_geometry() {
        use exoinput_core::system::Style;
        let r = exoinput_core::theme::roles("#6750A4", true).unwrap();
        let v = |st| visuals(&r, true, 12, 1.0, true, false, st, 9);
        let (d, b, f, w) = (v(Style::Darkly), v(Style::Breeze), v(Style::Fusion), v(Style::Windows));
        assert_eq!(d.widgets.inactive.corner_radius, egui::CornerRadius::same(9));
        assert_eq!(b.widgets.inactive.corner_radius, egui::CornerRadius::same(5));
        assert_eq!(f.widgets.inactive.corner_radius, egui::CornerRadius::same(3));
        assert_eq!(w.widgets.inactive.corner_radius, egui::CornerRadius::same(0));
        assert_eq!(d.widgets.inactive.bg_stroke.width, 0.0);
        assert_eq!(f.widgets.inactive.bg_stroke.width, 1.0);
        assert_eq!(w.widgets.inactive.bg_stroke.width, 1.0);
        assert_ne!(d.selection.bg_fill, c32(r.primary)); // Darkly: aba ligada é pílula cinza, não destaque
        assert_eq!(f.selection.bg_fill, c32(r.primary)); // Fusion/Windows/Breeze: seleção no destaque
        assert_ne!(d.widgets.inactive.weak_bg_fill, f.widgets.inactive.weak_bg_fill);
    }

    #[test]
    fn adwaita_selection_is_a_grey_pill() {
        for dark in [true, false] {
            let r = exoinput_core::theme::roles("#6750A4", dark).unwrap();
            let v = visuals(&r, dark, 12, 1.0, true, true, exoinput_core::system::Style::Other, 9);
            let plain = visuals(&r, dark, 12, 1.0, true, false, exoinput_core::system::Style::Other, 9);
            assert_ne!(v.selection.bg_fill, plain.selection.bg_fill, "dark={dark}");
            assert!(contrast(v.selection.stroke.color, v.selection.bg_fill) >= 4.5, "seleção ilegível dark={dark}");
            assert!(contrast(v.widgets.noninteractive.bg_stroke.color, v.panel_fill) < contrast(plain.widgets.noninteractive.bg_stroke.color, plain.panel_fill), "linhas mais claras dark={dark}");
        }
    }

    #[test]
    fn opacity_makes_panels_translucent_but_popups_opaque() {
        let r = exoinput_core::theme::roles("#6750A4", true).unwrap();
        let v = visuals(&r, true, 12, 0.6, false, false, exoinput_core::system::Style::Other, 9);
        assert!((v.panel_fill.a() as f32 - 153.0).abs() <= 1.0, "{}", v.panel_fill.a());
        assert_eq!(v.window_fill.a(), 255);                                              // menus e popups seguem opacos
        assert_eq!(plain_visuals(true, 12, 1.0).panel_fill.a(), 255);
    }

    #[test]
    fn system_font_resolves_something_or_nothing() {
        if let Some((bytes, _)) = system_font("") { assert!(bytes.len() > 1000); }      // sem fontconfig: None, e a GUI usa a fonte do egui
    }
}
