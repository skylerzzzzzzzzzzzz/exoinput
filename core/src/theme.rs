//! Tema compartilhado (TUI/GUI) + persistência em ~/.config/exoinput/ui.toml.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind { Default, Material3, Matugen, Gtk, Qt }
impl ThemeKind {
    /// Ícones/fonte/componentes do Material 3 (a GUI só os usa nestes).
    pub fn is_m3(self) -> bool { matches!(self, Self::Material3 | Self::Matugen) }
    /// Cores, claro/escuro e fonte vêm do sistema.
    pub fn is_system(self) -> bool { matches!(self, Self::Gtk | Self::Qt) }
}

/// Tema GTK: o instalado no sistema (`gtk.css`/gsettings) ou o padrão do Adwaita (GNOME).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GtkSource { #[default] Installed, Adwaita }
impl GtkSource { pub fn is_default(&self) -> bool { *self == Self::default() } }

/// Tema Qt: o KDE aplicado (`kdeglobals`) ou a paleta personalizada do qt6ct/qt5ct.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QtSource { #[default] Kde, Installed }
impl QtSource { pub fn is_default(&self) -> bool { *self == Self::default() } }

/// Idioma da interface (GUI e TUI). Padrão: o do sistema (`LC_ALL`/`LC_MESSAGES`/`LANG` começando com "pt"), senão inglês.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang { Pt, En }
impl Lang {
    pub fn detect() -> Self {
        let v = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty())).unwrap_or_default();
        if v.to_lowercase().starts_with("pt") { Lang::Pt } else { Lang::En }
    }
    pub fn other(self) -> Self { if self == Lang::Pt { Lang::En } else { Lang::Pt } }
    /// Escolhe o texto no idioma atual: `l.t("salvar", "save")`.
    pub fn t<'a>(self, pt: &'a str, en: &'a str) -> &'a str { if self == Lang::Pt { pt } else { en } }
}

/// Texto com as duas línguas para diagnósticos do core (vira uma só na hora de mostrar).
#[derive(Clone, Debug, PartialEq)]
pub struct Msg { pub pt: String, pub en: String }
impl Msg {
    pub fn new(pt: impl Into<String>, en: impl Into<String>) -> Self { Self { pt: pt.into(), en: en.into() } }
    /// Erro técnico (caminho, mensagem do toml/matugen): igual nos dois idiomas.
    pub fn raw(s: impl Into<String>) -> Self { let s = s.into(); Self { pt: s.clone(), en: s } }
    pub fn t(&self, l: Lang) -> String { match l { Lang::Pt => self.pt.clone(), Lang::En => self.en.clone() } }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct UiConfig {
    pub theme: ThemeKind, pub dark: bool, pub seed: String, #[serde(default = "Lang::detect")] pub lang: Lang,
    /// Zoom da interface (1.0 = 100%); `scale()` limita a 0.75–2.0.
    #[serde(default = "one")] pub scale: f32,
    /// Subtema da TUI: ligado = a TUI usa as cores do tema escolhido; desligado = cores do próprio terminal.
    #[serde(default = "yes")] pub tui_theme: bool,
    /// Fonte do tema GTK (padrão: o instalado).
    #[serde(default, skip_serializing_if = "GtkSource::is_default")] pub gtk_source: GtkSource,
    /// Fonte do tema Qt (padrão: kdeglobals).
    #[serde(default, skip_serializing_if = "QtSource::is_default")] pub qt_source: QtSource,
}
fn one() -> f32 { 1.0 }
fn yes() -> bool { true }
impl Default for UiConfig { fn default() -> Self { Self { theme: ThemeKind::Default, dark: true, seed: "#6750A4".into(), lang: Lang::detect(), scale: 1.0, tui_theme: true, gtk_source: GtkSource::Installed, qt_source: QtSource::Kde } } }

impl UiConfig {
    pub fn scale(&self) -> f32 { if self.scale.is_finite() { self.scale.clamp(0.75, 2.0) } else { 1.0 } }
    pub fn path() -> Option<std::path::PathBuf> {
        let h = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
        Some(std::path::Path::new(&h).join(".config/exoinput/ui.toml"))
    }
    /// Arquivo ausente ou inválido = padrão.
    pub fn load() -> Self {
        Self::path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        let p = Self::path().ok_or("sem HOME")?;
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(p, toml::to_string_pretty(self).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }
}

pub type Rgb = (u8, u8, u8);
/// Papéis M3 usados pelas UIs.
#[derive(Debug, Clone, PartialEq)]
pub struct Roles { pub primary: Rgb, pub on_primary: Rgb, pub surface: Rgb, pub on_surface: Rgb, pub surface_container: Rgb, pub outline: Rgb, pub error: Rgb,
    /// texto secundário (rótulos, subtítulos)
    pub on_surface_variant: Rgb,
    /// cor do botão do mouse que está apertado (no matugen = `tertiary`)
    pub highlight: Rgb,
    /// M3: containers tonais (botão tonal, chip/aba selecionada, FAB) e o contorno suave
    pub primary_container: Rgb, pub on_primary_container: Rgb, pub secondary_container: Rgb, pub on_secondary_container: Rgb, pub outline_variant: Rgb }

impl Roles {
    /// Sobrescreve um papel pelo nome do `theme.toml`; false se o nome não existe.
    pub fn set(&mut self, name: &str, c: Rgb) -> bool {
        let f = match name {
            "primary" => &mut self.primary, "on_primary" => &mut self.on_primary, "surface" => &mut self.surface, "on_surface" => &mut self.on_surface,
            "surface_container" => &mut self.surface_container, "outline" => &mut self.outline, "error" => &mut self.error,
            "on_surface_variant" => &mut self.on_surface_variant, "highlight" => &mut self.highlight,
            "primary_container" => &mut self.primary_container, "on_primary_container" => &mut self.on_primary_container,
            "secondary_container" => &mut self.secondary_container, "on_secondary_container" => &mut self.on_secondary_container,
            "outline_variant" => &mut self.outline_variant, _ => return false,
        };
        *f = c; true
    }
}

pub fn parse_hex(s: &str) -> Option<Rgb> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() { return None; }
    let c = |i| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((c(0)?, c(2)?, c(4)?))
}

fn hue_sat((r, g, b): Rgb) -> (f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    if d == 0.0 { return (0.0, 0.0); }
    let h = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, d / (1.0 - (mx + mn - 1.0).abs()))
}

fn hsl(h: f32, s: f32, l: f32) -> Rgb {
    let a = s * l.min(1.0 - l);
    let f = |n: f32| { let k = (n + h / 30.0) % 12.0; ((l - a * (k - 3.0).min(9.0 - k).min(1.0).max(-1.0)) * 255.0).round() as u8 };
    (f(0.0), f(8.0), f(4.0))
}

/// APROXIMAÇÃO do Material 3: tons = luminosidade HSL com o matiz da seed, não o algoritmo HCT/CAM16 completo.
/// shortcut: cores podem diferir um pouco das do Material Theme Builder; usar crate material-colors se importar.
pub fn roles(seed: &str, dark: bool) -> Option<Roles> {
    let (h, s) = hue_sat(parse_hex(seed)?);
    let s = s.clamp(0.35, 0.9);
    let t = |tone: f32, sat: f32, hue: f32| hsl(hue, sat, tone / 100.0);
    let (p, op, sf, osf, sc, ol, er) = if dark { (80.0, 20.0, 6.0, 90.0, 12.0, 60.0, 80.0) } else { (40.0, 100.0, 98.0, 10.0, 94.0, 50.0, 40.0) };
    Some(Roles { primary: t(p, s, h), on_primary: t(op, s, h), surface: t(sf, 0.1, h), on_surface: t(osf, 0.1, h),
        surface_container: t(sc, 0.1, h), outline: t(ol, 0.08, h), error: t(er, 0.75, 0.0),
        on_surface_variant: t(if dark { 80.0 } else { 30.0 }, 0.08, h), highlight: t(if dark { 75.0 } else { 45.0 }, (s * 0.8).clamp(0.35, 0.8), (h + 60.0) % 360.0),
        // tonalidades do M3: container = tom 90 (claro) / 30 (escuro); texto do container = 10 / 90; contorno suave = 80 / 30
        primary_container: t(if dark { 30.0 } else { 90.0 }, s * 0.9, h), on_primary_container: t(if dark { 90.0 } else { 10.0 }, s, h),
        secondary_container: t(if dark { 30.0 } else { 90.0 }, (s * 0.45).clamp(0.2, 0.6), h), on_secondary_container: t(if dark { 90.0 } else { 10.0 }, (s * 0.35).clamp(0.15, 0.5), h),
        outline_variant: t(if dark { 30.0 } else { 80.0 }, 0.08, h) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lang_switch_persists_and_old_ui_toml_still_loads() {
        // ui.toml de antes do botão de idioma (sem `lang`) continua válido
        let old: UiConfig = toml::from_str("theme = \"material3\"
dark = false
seed = \"#112233\"
").unwrap();
        assert!(!old.dark && old.seed == "#112233");
        assert!(old.tui_theme && old.scale() == 1.0); // campos novos: subtema da TUI ligado e zoom 100%
        let off: UiConfig = toml::from_str(&toml::to_string_pretty(&UiConfig { tui_theme: false, scale: 9.0, ..old.clone() }).unwrap()).unwrap();
        assert!(!off.tui_theme && off.scale() == 2.0); // o desligado persiste; zoom absurdo é limitado
        let mut u = UiConfig { lang: Lang::Pt, ..old };
        u.lang = u.lang.other();
        let back: UiConfig = toml::from_str(&toml::to_string_pretty(&u).unwrap()).unwrap();
        assert_eq!(back.lang, Lang::En);
        assert_eq!((Lang::Pt.t("salvar", "save"), Lang::En.t("salvar", "save")), ("salvar", "save"));
        assert_eq!(Lang::Pt.other().other(), Lang::Pt);
    }

    #[test]
    fn gtk_and_qt_sources_default_roundtrip_and_old_toml_still_loads() {
        let d = UiConfig::default();
        assert_eq!((d.gtk_source, d.qt_source), (GtkSource::Installed, QtSource::Kde));
        assert!(GtkSource::Installed.is_default() && QtSource::Kde.is_default() && !GtkSource::Adwaita.is_default() && !QtSource::Installed.is_default());
        let s = toml::to_string_pretty(&d).unwrap();
        assert!(!s.contains("gtk_source") && !s.contains("qt_source")); // o padrão não aparece no arquivo
        let u = UiConfig { gtk_source: GtkSource::Adwaita, qt_source: QtSource::Installed, ..d };
        let back: UiConfig = toml::from_str(&toml::to_string_pretty(&u).unwrap()).unwrap();
        assert_eq!((back.gtk_source, back.qt_source), (GtkSource::Adwaita, QtSource::Installed));
        let old: UiConfig = toml::from_str("theme = \"gtk\"\ndark = true\nseed = \"#112233\"\n").unwrap();
        assert_eq!((old.gtk_source, old.qt_source), (GtkSource::Installed, QtSource::Kde));
    }

    #[test]
    fn hex_and_roles() {
        assert_eq!(parse_hex("#FF8000"), Some((255, 128, 0)));
        assert_eq!(parse_hex("FF8000"), None);
        assert_eq!(parse_hex("#GG0000"), None);
        assert_eq!(parse_hex("#é0000"), None);
        assert_eq!(hsl(0.0, 1.0, 0.5), (255, 0, 0));
        assert_eq!(hsl(120.0, 1.0, 0.5), (0, 255, 0));
        let (d, l) = (roles("#6750A4", true).unwrap(), roles("#6750A4", false).unwrap());
        let lum = |c: Rgb| c.0 as u32 + c.1 as u32 + c.2 as u32;
        assert!(lum(d.surface) < lum(l.surface) && lum(d.primary) > lum(l.primary)); // escuro: superfície escura, primary claro
        assert!(lum(l.on_primary) > lum(l.primary)); // contraste
        assert!(lum(l.secondary_container) > lum(l.on_secondary_container) && lum(l.primary_container) > lum(d.primary_container));
        let mut rr = l.clone();
        assert!(rr.set("secondary_container", (1, 2, 3)) && rr.secondary_container == (1, 2, 3) && rr.set("outline_variant", (4, 5, 6)) && !rr.set("nao", (0, 0, 0)));
        assert_eq!(roles("zzz", true), None);
    }
}
