//! Material 3 na GUI: fonte Roboto, ícones Material e componentes (switch, botão pill, chip, FAB).
//! Só é usado nos temas Material 3/Matugen (`ThemeKind::is_m3`); os outros temas seguem com os widgets padrão do egui.
//! shortcut: sem sombra (elevação) nos componentes; o egui 0.38 não tem blur de sombra barato, usar tom de cor no lugar.
use eframe::egui::{self, Color32, FontFamily, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::sync::Arc;
use exoinput_core::system::mix;
use exoinput_core::theme::{Rgb, Roles};

/// Codepoints do Material Icons (conferidos contra `assets/MaterialIcons-Regular.codepoints` nos testes).
pub mod ic {
    pub const SETTINGS: char = '\u{e8b8}';
    pub const ADD: char = '\u{e145}';
    pub const LOAD: char = '\u{e2c8}';
    pub const DARK: char = '\u{e51c}';
    pub const LIGHT: char = '\u{e518}';
    pub const CHECK: char = '\u{e5ca}';
    pub const MORE: char = '\u{e5d4}';
    pub const BACK: char = '\u{e5c4}';
    #[cfg(test)]
    pub const ALL: [(&str, char); 8] = [("arrow_back", BACK), ("more_vert", MORE), ("settings", SETTINGS), ("add", ADD),
        ("folder_open", LOAD), ("dark_mode", DARK), ("light_mode", LIGHT), ("check", CHECK)];
}

pub fn icons() -> FontFamily { FontFamily::Name("icons".into()) }
pub fn medium() -> FontFamily { FontFamily::Name("medium".into()) }

/// Registra Roboto e os ícones (as famílias existem sempre; só o tema M3 as usa) e, no M3, põe a Roboto como fonte principal.
pub fn install(fd: &mut egui::FontDefinitions, roboto_first: bool) {
    for (n, b) in [("roboto", &include_bytes!("../assets/Roboto-Regular.ttf")[..]), ("roboto-medium", &include_bytes!("../assets/Roboto-Medium.ttf")[..]),
                   ("icons", &include_bytes!("../assets/MaterialIconsRound-Regular.otf")[..])] {
        fd.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(b)));
    }
    fd.families.insert(icons(), vec!["icons".into()]);
    fd.families.insert(medium(), vec!["roboto-medium".into(), "roboto".into()]);
    if roboto_first { fd.families.entry(FontFamily::Proportional).or_default().insert(0, "roboto".into()); }
}

fn c((r, g, b): Rgb) -> Color32 { Color32::from_rgb(r, g, b) }
/// Fundo "tonal" do M3 (botão tonal, chip/aba selecionada): secondary-container misturado com o texto dele (`t` = camada de estado).
pub fn tonal(r: &Roles, t: f32) -> Color32 { c(mix(r.secondary_container, r.on_secondary_container, t)) }

fn state(base: Color32, over: Color32, resp: &Response) -> Color32 {
    // camada de estado do M3: 8% ao passar o mouse, 12% apertado
    let t = if resp.is_pointer_button_down_on() { 0.12 } else if resp.hovered() { 0.08 } else { 0.0 };
    base.lerp_to_gamma(over, t)
}

/// Tamanho do texto do app (um só); os componentes usam o mesmo, em vez de um número fixo.
fn fs(ui: &Ui) -> f32 { ui.style().text_styles[&egui::TextStyle::Body].size }

fn text_w(ui: &Ui, fam: FontFamily, size: f32, s: &str, col: Color32) -> Arc<egui::Galley> { ui.painter().layout_no_wrap(s.into(), FontId::new(size, fam), col) }

fn dim(ui: &Ui, col: Color32) -> Color32 { if ui.is_enabled() { col } else { col.gamma_multiply(0.38) } }

/// Ícone solto (rótulo), na cor de texto secundário.
pub fn icon_label(ui: &mut Ui, r: &Roles, ch: char) -> Response { ui.label(egui::RichText::new(ch).family(icons()).size(20.0).color(c(r.on_surface_variant))) }

/// Switch do M3: trilho de 52x32 (ou 40x24 com `small`), bolinha que cresce quando ligado. `changed()` avisa a troca.
pub fn switch(ui: &mut Ui, r: &Roles, on: &mut bool, small: bool) -> Response {
    let size = if small { Vec2::new(40.0, 24.0) } else { Vec2::new(52.0, 32.0) };
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, ""));
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let (track_off, outline) = (c(mix(r.surface_container, r.on_surface, 0.12)), c(r.outline));
    let track = dim(ui, track_off.lerp_to_gamma(c(r.primary), t));
    let p = ui.painter();
    p.rect(rect, rect.height() / 2.0, track, Stroke::new(2.0 * (1.0 - t), dim(ui, outline)), StrokeKind::Inside);
    let h = rect.height();
    let rad = (h * 0.25 + h * 0.125 * t) + if resp.hovered() { 1.5 } else { 0.0 }; // M3: bolinha 16 -> 24 (no trilho de 32)
    let (x0, x1) = (rect.left() + h / 2.0, rect.right() - h / 2.0);
    let thumb = dim(ui, outline.lerp_to_gamma(c(r.on_primary), t));
    let (x, y) = (x0 + (x1 - x0) * t, rect.center().y);
    p.circle_filled(egui::pos2(x, y), rad, thumb);
    if t > 0.5 { p.text(egui::pos2(x, y), egui::Align2::CENTER_CENTER, ic::CHECK, FontId::new(h * 0.4, icons()), dim(ui, c(r.primary).gamma_multiply(t))); } // ✓ dentro da bolinha, como no M3
    resp
}

/// Botão pill (40 px de altura). Sem texto vira um círculo só com o ícone. `filled` = ação principal (primária); senão, tonal.
pub fn pill(ui: &mut Ui, r: &Roles, icon: Option<char>, text: &str, filled: bool) -> Response {
    let (bg, fg) = if filled { (c(r.primary), c(r.on_primary)) } else { (tonal(r, 0.0), c(r.on_secondary_container)) };
    let (bg, fg) = (dim(ui, bg), dim(ui, fg));
    let ig = icon.map(|ch| ui.painter().layout_no_wrap(ch.to_string(), FontId::new(fs(ui) + 4.0, icons()), fg));
    let tg = (!text.is_empty()).then(|| text_w(ui, medium(), fs(ui), text, fg));
    let (iw, tw) = (ig.as_ref().map_or(0.0, |g| g.size().x), tg.as_ref().map_or(0.0, |g| g.size().x));
    let w = if tg.is_none() { 40.0 } else { iw + tw + if ig.is_some() { 8.0 + 16.0 + 24.0 } else { 48.0 } };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    ui.painter().rect_filled(rect, 20.0, if ui.is_enabled() { state(bg, fg, &resp) } else { bg });
    let mut x = rect.center().x - (iw + tw + if ig.is_some() && tg.is_some() { 8.0 } else { 0.0 }) / 2.0;
    for g in [ig, tg].into_iter().flatten() {
        let wd = g.size().x;
        ui.painter().galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
        x += wd + 8.0;
    }
    resp
}

/// Chip de filtro (32 px): selecionado = fundo tonal com ✓; não selecionado = só contorno.
pub fn chip(ui: &mut Ui, r: &Roles, selected: bool, text: &str) -> Response {
    let fg = if selected { c(r.on_secondary_container) } else { c(r.on_surface) };
    let tg = text_w(ui, medium(), fs(ui), text, fg);
    let check = selected.then(|| ui.painter().layout_no_wrap(ic::CHECK.to_string(), FontId::new(fs(ui) + 4.0, icons()), fg));
    let cw = check.as_ref().map_or(0.0, |g| g.size().x + 8.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tg.size().x + cw + 24.0, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, text));
    let p = ui.painter();
    if selected { p.rect_filled(rect, 8.0, state(tonal(r, 0.0), fg, &resp)); }
    else { p.rect(rect, 8.0, state(Color32::TRANSPARENT, fg, &resp), Stroke::new(1.0, c(r.outline_variant)), StrokeKind::Inside); }
    let mut x = rect.left() + 12.0;
    if let Some(g) = check { let w = g.size().x; p.galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, fg); x += w + 8.0; }
    p.galley(egui::pos2(x, rect.center().y - tg.size().y / 2.0), tg, fg);
    resp
}

/// FAB estendido (56 px, ícone + texto), em primary-container como no M3.
pub fn fab(ui: &mut Ui, r: &Roles, icon: char, text: &str) -> Response {
    let (bg, fg) = (c(r.primary_container), c(r.on_primary_container));
    let ig = ui.painter().layout_no_wrap(icon.to_string(), FontId::new(24.0, icons()), fg);
    let tg = text_w(ui, medium(), fs(ui), text, fg);
    let w = 16.0 + ig.size().x + 12.0 + tg.size().x + 20.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w.max(80.0), 56.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    ui.painter().rect_filled(rect, 16.0, state(bg, fg, &resp));
    let ix = rect.left() + 16.0;
    ui.painter().galley(egui::pos2(ix, rect.center().y - ig.size().y / 2.0), ig.clone(), fg);
    ui.painter().galley(egui::pos2(ix + ig.size().x + 12.0, rect.center().y - tg.size().y / 2.0), tg, fg);
    let _: Rect = rect;
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lum(c: Color32) -> f32 {
        let f = |x: u8| { let x = x as f32 / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn contrast(a: Color32, b: Color32) -> f32 { let (x, y) = (lum(a), lum(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }

    /// Confere as somas de verificação das tabelas de cada fonte embutida. Uma cópia que perdeu 1 byte tinha a tabela CFF ilegível:
    /// os ícones saíam EM BRANCO (sem nem o quadradinho) e nenhum teste percebia.
    #[test]
    fn embedded_fonts_are_not_corrupted() {
        fn sum(d: &[u8]) -> u32 { d.chunks(4).fold(0u32, |a, c| { let mut b = [0u8; 4]; b[..c.len()].copy_from_slice(c); a.wrapping_add(u32::from_be_bytes(b)) }) }
        for (name, f) in [("icons", &include_bytes!("../assets/MaterialIconsRound-Regular.otf")[..]), ("roboto", &include_bytes!("../assets/Roboto-Regular.ttf")[..]), ("roboto-medium", &include_bytes!("../assets/Roboto-Medium.ttf")[..])] {
            let n = u16::from_be_bytes([f[4], f[5]]) as usize;
            assert!(n > 4 && n < 64, "{name}: tabela de diretório absurda");
            for i in 0..n {
                let e = &f[12 + 16 * i..28 + 16 * i];
                let (tag, want, off, len) = (&e[..4], u32::from_be_bytes(e[4..8].try_into().unwrap()), u32::from_be_bytes(e[8..12].try_into().unwrap()) as usize, u32::from_be_bytes(e[12..16].try_into().unwrap()) as usize);
                assert!(off + len <= f.len(), "{name}: tabela {} passa do fim do arquivo", String::from_utf8_lossy(tag));
                let mut t = f[off..off + len].to_vec();
                if tag == b"head" { t[8..12].fill(0); } // a soma da `head` é feita com o ajuste zerado
                assert_eq!(sum(&t), want, "{name}: tabela {} corrompida", String::from_utf8_lossy(tag));
            }
        }
    }

    #[test]
    fn icon_codepoints_match_the_material_table() {
        let table = include_str!("../assets/MaterialIcons-Regular.codepoints");
        for (name, ch) in ic::ALL {
            let want = table.lines().find_map(|l| l.strip_prefix(name).and_then(|r| r.strip_prefix(' '))).unwrap_or_else(|| panic!("{name} não existe na tabela"));
            assert_eq!(format!("{:x}", ch as u32), want.trim(), "{name}");
        }
    }

    #[test]
    fn fonts_register_and_roboto_goes_first_only_when_asked() {
        let (mut a, mut b) = (egui::FontDefinitions::default(), egui::FontDefinitions::default());
        install(&mut a, true); install(&mut b, false);
        assert_eq!(a.families[&FontFamily::Proportional][0], "roboto");
        assert_ne!(b.families[&FontFamily::Proportional][0], "roboto");
        assert!(a.font_data.contains_key("icons") && a.families.contains_key(&medium()) && a.families.contains_key(&icons()));
    }

    /// Texto de botão/chip tem de ser legível sobre as cores de estado (hover/pressionado) nos dois modos.
    #[test]
    fn component_text_is_readable_in_every_state() {
        for dark in [true, false] {
            let r = exoinput_core::theme::roles("#6750A4", dark).unwrap();
            let (on_sc, on_p, on_s) = (c(r.on_secondary_container), c(r.on_primary), c(r.on_surface));
            for t in [0.0, 0.08, 0.12] { // botão tonal/chip: repouso, hover, apertado
                let bg = tonal(&r, t);
                assert!(contrast(on_sc, bg) >= 4.5, "tonal {t} dark={dark}"); // `t` já é a camada de estado
            }
            assert!(contrast(on_p, c(r.primary).lerp_to_gamma(on_p, 0.12)) >= 4.5, "primary dark={dark}");
            // rótulo solto na superfície e sobre os containers (FAB/primary-container, chip/secondary-container)
            assert!(contrast(on_s, c(r.surface)) >= 4.5 && contrast(on_s, c(r.primary_container)) >= 4.5 && contrast(on_s, c(r.secondary_container)) >= 4.5, "containers dark={dark}");
        }
    }
}
