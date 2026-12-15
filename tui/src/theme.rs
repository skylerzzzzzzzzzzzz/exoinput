//! Tema da TUI + persistência em ~/.config/xmbc/ui.toml.
use ratatui::style::{Color, Style, Stylize};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind { Default, Material3 }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct UiConfig { pub theme: ThemeKind, pub dark: bool, pub seed: String }
impl Default for UiConfig { fn default() -> Self { Self { theme: ThemeKind::Default, dark: true, seed: "#6750A4".into() } } }

impl UiConfig {
    pub fn path() -> Option<std::path::PathBuf> {
        let h = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
        Some(std::path::Path::new(&h).join(".config/xmbc/ui.toml"))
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
    pub fn roles(&self) -> Option<Roles> { (self.theme == ThemeKind::Material3).then(|| roles(&self.seed, self.dark)).flatten() }
}

pub type Rgb = (u8, u8, u8);
/// Papéis M3 usados pela TUI.
#[derive(Debug, PartialEq)]
pub struct Roles { pub primary: Rgb, pub on_primary: Rgb, pub surface: Rgb, pub on_surface: Rgb, pub surface_container: Rgb, pub outline: Rgb, pub error: Rgb }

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
        surface_container: t(sc, 0.1, h), outline: t(ol, 0.08, h), error: t(er, 0.75, 0.0) })
}

/// Estilos prontos para a UI; sem tema = estilos do terminal.
pub struct Styles { pub base: Style, pub selected: Style, pub border: Style, pub error: Style }
pub fn styles(r: Option<&Roles>) -> Styles {
    let c = |(r, g, b)| Color::Rgb(r, g, b);
    match r {
        None => Styles { base: Style::new(), selected: Style::new().black().on_cyan(), border: Style::new(), error: Style::new().red() },
        Some(r) => Styles {
            base: Style::new().fg(c(r.on_surface)).bg(c(r.surface)),
            selected: Style::new().fg(c(r.on_primary)).bg(c(r.primary)),
            border: Style::new().fg(c(r.outline)).bg(c(r.surface_container)),
            error: Style::new().fg(c(r.error)).bg(c(r.surface)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert_eq!(roles("zzz", true), None);
    }
}
