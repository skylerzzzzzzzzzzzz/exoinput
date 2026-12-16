//! Temas "do sistema": lê as cores (e a fonte) do GTK ou do Qt/KDE e devolve papéis M3 para a GUI e a TUI.
//! - GTK: `gsettings` (esquema claro/escuro, fonte, cor de destaque) + `@define-color` de gtk.css; o que faltar vem do padrão do Adwaita.
//! - Qt: `~/.config/kdeglobals` (KDE) ou a paleta do qt6ct/qt5ct, conforme a escolha em `ui.toml`.
//! shortcut: `@define-color` só aceita #hex, rgb()/rgba() e @referência (nada de shade()/mix()); estender se algum tema popular precisar.
use crate::theme::{parse_hex, GtkSource, Msg, QtSource, Rgb, Roles};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Application style Qt aplicado no KDE (`kdeglobals` `[KDE] widgetStyle`). A GUI usa isso pra geometria/bordas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Style { #[default] Other, Darkly, Breeze, Fusion, Windows }
impl Style {
    pub fn from_key(s: &str) -> Self {
        let s = s.trim().to_ascii_lowercase();
        if s.starts_with("darkly") || s.starts_with("lightly") { Self::Darkly }
        else if s.starts_with("breeze") { Self::Breeze }
        else if s.starts_with("fusion") { Self::Fusion }
        else if s.contains("windows") || s.contains("win9") { Self::Windows }
        else { Self::Other }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sys {
    pub roles: Roles,
    /// O sistema manda: o switch claro/escuro do app não vale nestes temas.
    pub dark: bool,
    /// (família, tamanho em px)
    pub font: Option<(String, f32)>,
    /// De onde veio (para mostrar nas configurações).
    pub origin: Msg,
    /// Canto do tema do sistema em px (None = o tema não declara).
    pub radius: Option<u8>,
    /// Application style Qt (só faz sentido com `qt_source = kde`; senão Other).
    pub style: Style,
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}
fn lum((r, g, b): Rgb) -> f32 {
    let f = |x: u8| { let x = x as f32 / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
    0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
}
fn hx(s: &str) -> Rgb { parse_hex(s).expect("constante") }

/// pt -> px a 96 dpi (o egui conta em px lógicos).
fn px(pt: f32) -> f32 { (pt * 4.0 / 3.0 * 10.0).round() / 10.0 }

// ---------- GTK ----------

/// Cores de um valor CSS: `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(r,g,b)`, `rgba(r,g,b,a)` ou `@nome`.
fn css_color(v: &str, defs: &HashMap<String, String>, depth: u8) -> Option<Rgb> {
    let v = v.trim();
    if let Some(n) = v.strip_prefix('@') { return if depth < 8 { css_color(defs.get(n.trim())?, defs, depth + 1) } else { None }; }
    if let Some(h) = v.strip_prefix('#') {
        return match h.len() {
            3 => { let c = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).ok().map(|x| x * 17); Some((c(0)?, c(1)?, c(2)?)) }
            6 | 8 if h.is_ascii() => parse_hex(&format!("#{}", &h[..6])),
            _ => None,
        };
    }
    let inner = v.strip_prefix("rgba(").or_else(|| v.strip_prefix("rgb("))?.strip_suffix(')')?;
    let n: Vec<f32> = inner.split(',').take(3).map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    (n.len() == 3).then(|| (n[0].clamp(0.0, 255.0) as u8, n[1].clamp(0.0, 255.0) as u8, n[2].clamp(0.0, 255.0) as u8))
}

/// Junta os `@define-color nome valor;` do texto em `defs` (o último vence).
pub fn parse_define_colors(css: &str, defs: &mut HashMap<String, String>) {
    for stmt in css.split(';') {
        if let Some(rest) = stmt.trim().strip_prefix("@define-color") {
            if let Some((n, v)) = rest.trim().split_once(char::is_whitespace) { defs.insert(n.trim().into(), v.trim().into()); }
        }
    }
}

/// Primeiro nome da lista que resolve para uma cor (nomes do libadwaita primeiro, depois os do GTK 3).
fn pick(defs: &HashMap<String, String>, names: &[&str]) -> Option<Rgb> { names.iter().find_map(|n| css_color(&format!("@{n}"), defs, 0)) }

/// Padrão do libadwaita 1.10 (css extraído de /usr/lib/libadwaita-1.so): window_bg, fg RGB(0 0 6/80%), view/card, borders RGB(0 0 6/15%).
fn adwaita(dark: bool) -> [(&'static str, Rgb); 8] {
    if dark { [("surface", hx("#222226")), ("on_surface", hx("#ffffff")), ("card", hx("#343437")), ("primary", hx("#3584e4")), ("on_primary", hx("#ffffff")), ("error", hx("#ff7b63")), ("highlight", hx("#f8e45c")), ("borders", hx("#434347"))] }
    else { [("surface", hx("#fafafb")), ("on_surface", hx("#323237")), ("card", hx("#ffffff")), ("primary", hx("#3584e4")), ("on_primary", hx("#ffffff")), ("error", hx("#c01c28")), ("highlight", hx("#cd9309")), ("borders", hx("#e0e0e4"))] }
}

pub fn gnome_accent(name: &str) -> Option<Rgb> {
    Some(hx(match name { "blue" => "#3584e4", "teal" => "#2190a4", "green" => "#3a944a", "yellow" => "#c88800", "orange" => "#ed5b00", "red" => "#e62d42", "pink" => "#d56199", "purple" => "#9141ac", "slate" => "#6f8396", _ => return None }))
}

/// `dark`: o que o sistema declarou (None = decidir pela cor de fundo do tema); `accent`: cor de destaque do GNOME 47+.
pub fn gtk_roles(defs: &HashMap<String, String>, dark: Option<bool>, accent: Option<Rgb>) -> (Roles, bool) {
    let surface = pick(defs, &["window_bg_color", "theme_bg_color", "bg_color"]);
    let dark = dark.or(surface.map(|s| lum(s) < 0.18)).unwrap_or(false);
    let d = adwaita(dark);
    let g = |k: &str| d.iter().find(|x| x.0 == k).unwrap().1;
    let surface = surface.unwrap_or(g("surface"));
    let on_surface = pick(defs, &["window_fg_color", "theme_fg_color", "fg_color"]).unwrap_or(g("on_surface"));
    let primary = pick(defs, &["accent_bg_color", "theme_selected_bg_color", "selected_bg_color"]).or(accent).unwrap_or(g("primary"));
    let outline = pick(defs, &["borders"]).unwrap_or(g("borders"));
    (Roles {
        primary, surface, on_surface,
        on_primary: pick(defs, &["accent_fg_color", "theme_selected_fg_color", "selected_fg_color"]).unwrap_or(g("on_primary")),
        surface_container: pick(defs, &["card_bg_color", "headerbar_bg_color", "theme_base_color", "base_color"]).unwrap_or(g("card")),
        outline,
        error: pick(defs, &["error_color", "destructive_bg_color"]).unwrap_or(g("error")),
        on_surface_variant: mix(on_surface, surface, 0.3),
        highlight: pick(defs, &["warning_color"]).unwrap_or(g("highlight")),
        // M3 os componentes só com estes temas; ainda assim papéis coerentes (containers derivados do destaque/superfície)
        primary_container: mix(primary, surface, 0.75), on_primary_container: on_surface,
        secondary_container: mix(primary, surface, 0.86), on_secondary_container: on_surface, outline_variant: mix(outline, surface, 0.5),
    }, dark)
}

/// "Cantarell 11", "Noto Sans Bold 10" -> ("Cantarell", 14.7). O último número é o tamanho em pt; estilos no fim são ignorados.
pub fn parse_gtk_font(s: &str) -> Option<(String, f32)> {
    let s = s.trim().trim_matches('\'');
    let (name, size) = s.rsplit_once(' ')?;
    let size: f32 = size.parse().ok()?;
    let name = name.trim_end_matches(|c: char| c == ' ').trim();
    let name = ["Bold", "Italic", "Medium", "Light", "Regular", "Semi-Bold"].iter().fold(name, |n, w| n.strip_suffix(&format!(" {w}")).unwrap_or(n));
    (!name.is_empty() && size > 0.0).then(|| (name.into(), px(size)))
}

fn gsettings(key: &str) -> Option<String> {
    let o = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", key]).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_string())
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
}

/// settings.ini do GTK (`[Settings] chave=valor`), para quem não tem gsettings.
fn gtk_ini(dir: &Path, key: &str) -> Option<String> {
    ["gtk-4.0", "gtk-3.0"].iter().find_map(|v| ini(&std::fs::read_to_string(dir.join(v).join("settings.ini")).ok()?).get("Settings")?.get(key).cloned())
}

/// Esquema claro/escuro que o sistema declarou (None = decidir pela cor de fundo do tema).
fn gtk_dark(cfg: &Path, theme: &str) -> Option<bool> {
    // 'default' é "claro" no GNOME; só prefer-dark/prefer-light são decisão do usuário
    match gsettings("color-scheme").as_deref() {
        Some("prefer-dark") => Some(true), Some("prefer-light") => Some(false),
        _ => gtk_ini(cfg, "gtk-application-prefer-dark-theme").map(|v| v == "1" || v == "true").or_else(|| theme.to_lowercase().ends_with("-dark").then_some(true)),
    }
}

/// Padrão do libadwaita como tema: paleta (esquema/destaque do sistema), fonte e raio do GNOME.
fn adwaita_sys(dark: Option<bool>, accent: Option<Rgb>) -> Sys {
    let (roles, dark) = gtk_roles(&HashMap::new(), dark, accent);
    Sys { roles, dark, font: Some(("Adwaita Sans".into(), px(11.0))), origin: Msg::raw("Adwaita (GNOME)"), radius: Some(9), style: Style::Other }
}

/// `border-radius: Npx` de uma regra cujo seletor começa com `button` (`button`, `button:hover`...); a última regra do texto vence.
/// shortcut: só valor literal em px e regras planas; comentários e chaves aninhadas podem confundir, trocar por parser CSS se algum tema real precisar.
pub fn parse_gtk_radius(css: &str) -> Option<u8> {
    let mut out = None;
    for seg in css.split('}') {
        let (head, body) = match seg.rsplit_once('{') { Some(x) => x, None => continue };
        let head = head.rsplit(';').next().unwrap_or("").trim();
        let is_button = head.strip_prefix("button").map_or(false, |t| !t.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        if !is_button { continue; }
        let n = body.split("border-radius").skip(1).next().and_then(|r| r.trim_start().strip_prefix(':')).and_then(|v| v.trim_start().split(|c: char| c == ';' || c.is_whitespace()).next()).and_then(|v| v.strip_suffix("px")).and_then(|n| n.parse::<u8>().ok());
        if let Some(n) = n { out = Some(n); }
    }
    out
}

/// `Adwaita`: paleta/fonte do libadwaita (sem ler tema instalado), com o claro/escuro que vier no `dark` (None = gsettings); `Installed`: lê o GTK instalado (o claro/escuro é o do sistema).
pub fn gtk(source: GtkSource, dark: Option<bool>) -> Result<Sys, Msg> {
    let cfg = config_dir().ok_or(Msg::new("sem HOME", "no HOME"))?;
    let accent = gsettings("accent-color").and_then(|n| gnome_accent(&n));
    if source == GtkSource::Adwaita { return Ok(adwaita_sys(dark.or_else(|| gtk_dark(&cfg, "")), accent)); }
    let theme = gsettings("gtk-theme").or_else(|| gtk_ini(&cfg, "gtk-theme-name")).unwrap_or_default();
    let dark = gtk_dark(&cfg, &theme);
    let mut defs = HashMap::new();
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut files: Vec<PathBuf> = vec![];
    if !theme.is_empty() { for root in [home.join(".themes"), home.join(".local/share/themes"), "/usr/share/themes".into()] { for v in ["gtk-3.0", "gtk-4.0"] { files.push(root.join(&theme).join(v).join("gtk.css")); } } }
    for v in ["gtk-3.0", "gtk-4.0"] { files.push(cfg.join(v).join("gtk.css")); } // o do usuário vence o do tema
    let (mut used, mut radius) = (vec![], None);
    for f in &files { if let Ok(s) = std::fs::read_to_string(f) { parse_define_colors(&s, &mut defs); radius = parse_gtk_radius(&s).or(radius); used.push(f.display().to_string()); } }
    let (roles, dark) = gtk_roles(&defs, dark, accent);
    let font = gsettings("font-name").or_else(|| gtk_ini(&cfg, "gtk-font-name")).and_then(|f| parse_gtk_font(&f));
    let gname = if theme.is_empty() { "Adwaita".to_string() } else { theme.clone() };
    let origin = if used.is_empty() { Msg::new(format!("GTK {gname} (padrão do libadwaita)"), format!("GTK {gname} (libadwaita defaults)")) } else { Msg::raw(format!("GTK {gname} ({})", used.join(", "))) };
    Ok(Sys { roles, dark, font, origin, radius, style: Style::Other })
}

// ---------- Qt ----------

/// INI mínimo: `[Seção]` e `chave=valor` (sem escapes, que o kdeglobals não usa nas chaves que lemos).
pub fn ini(s: &str) -> HashMap<String, HashMap<String, String>> {
    let (mut out, mut cur) = (HashMap::<String, HashMap<String, String>>::new(), String::new());
    for l in s.lines().map(str::trim) {
        if let Some(n) = l.strip_prefix('[').and_then(|x| x.strip_suffix(']')) { cur = n.into(); }
        else if let Some((k, v)) = l.split_once('=') { out.entry(cur.clone()).or_default().insert(k.trim().into(), v.trim().into()); }
    }
    out
}

fn kde_rgb(v: &str) -> Option<Rgb> {
    let n: Vec<u8> = v.split(',').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    (n.len() >= 3).then(|| (n[0], n[1], n[2]))
}

/// "Noto Sans,10,-1,5,50,0,0,0,0,0" -> ("Noto Sans", 13.3)
pub fn parse_qt_font(s: &str) -> Option<(String, f32)> {
    let mut p = s.trim().trim_matches('"').split(',');
    let (n, sz) = (p.next()?.trim(), p.next()?.trim().parse::<f32>().ok()?);
    (!n.is_empty() && sz > 0.0).then(|| (n.into(), px(sz)))
}

pub fn qt_from_kde(k: &HashMap<String, HashMap<String, String>>) -> Option<Sys> {
    let c = |sec: &str, key: &str| k.get(sec).and_then(|s| s.get(key)).and_then(|v| kde_rgb(v));
    let surface = c("Colors:Window", "BackgroundNormal")?;
    let on_surface = c("Colors:Window", "ForegroundNormal")?;
    let primary = c("Colors:Selection", "BackgroundNormal").or_else(|| c("Colors:Window", "DecorationFocus"))?;
    let outline = mix(on_surface, surface, 0.6);
    let roles = Roles {
        primary, surface, on_surface,
        on_primary: c("Colors:Selection", "ForegroundNormal").unwrap_or_else(|| if lum(primary) > 0.4 { (0, 0, 0) } else { (255, 255, 255) }),
        surface_container: c("Colors:View", "BackgroundNormal").unwrap_or(surface),
        outline,
        error: c("Colors:View", "ForegroundNegative").unwrap_or((218, 68, 83)),
        on_surface_variant: c("Colors:Window", "ForegroundInactive").unwrap_or_else(|| mix(on_surface, surface, 0.3)),
        highlight: c("Colors:Window", "DecorationFocus").or_else(|| c("Colors:View", "ForegroundNeutral")).unwrap_or(primary),
        primary_container: mix(primary, surface, 0.75), on_primary_container: on_surface,
        secondary_container: mix(primary, surface, 0.86), on_secondary_container: on_surface, outline_variant: mix(outline, surface, 0.5),
    };
    let font = k.get("General").and_then(|g| g.get("font")).and_then(|f| parse_qt_font(f));
    let scheme = k.get("General").and_then(|g| g.get("ColorScheme")).map_or("", |s| s.as_str());
    let style = k.get("KDE").and_then(|g| g.get("widgetStyle")).map_or(Style::Other, |s| Style::from_key(s));
    Some(Sys { dark: lum(surface) < 0.18, roles, font, origin: Msg::raw(format!("KDE {scheme}")),
        // shortcut: kdeglobals não guarda o raio do tema; None até haver fonte (kwinrc/KDecoration); Darkly pega do darklyrc em `qt`
        radius: None, style })
}

/// qt6ct/qt5ct: `custom_palette=true` + `color_scheme_path` apontando para um .conf cuja `active_colors` segue a ordem de QPalette::ColorRole.
pub fn qt_from_qtct(conf: &HashMap<String, HashMap<String, String>>, scheme: &str) -> Option<Sys> {
    let ap = conf.get("Appearance")?;
    if ap.get("custom_palette").map(|v| v.as_str()) != Some("true") { return None; }
    let cs = ini(scheme);
    let cols: Vec<Rgb> = cs.get("ColorScheme")?.get("active_colors")?.split(',').map(|c| { let h = c.trim().trim_start_matches('#'); parse_hex(&format!("#{}", &h[h.len().saturating_sub(6)..])) }).collect::<Option<_>>()?;
    // 0 WindowText, 1 Button, 9 Base, 10 Window, 12 Highlight, 13 HighlightedText, 20 PlaceholderText
    if cols.len() < 14 { return None; }
    let (surface, on_surface, primary) = (cols[10], cols[0], cols[12]);
    let outline = mix(on_surface, surface, 0.6);
    let roles = Roles { primary, surface, on_surface, on_primary: cols[13], surface_container: cols[9], outline, error: (218, 68, 83),
        on_surface_variant: cols.get(20).copied().unwrap_or_else(|| mix(on_surface, surface, 0.3)), highlight: primary,
        primary_container: mix(primary, surface, 0.75), on_primary_container: on_surface,
        secondary_container: mix(primary, surface, 0.86), on_secondary_container: on_surface, outline_variant: mix(outline, surface, 0.5) };
    let font = conf.get("Fonts").and_then(|f| f.get("general")).and_then(|f| parse_qt_font(f));
    Some(Sys { dark: lum(surface) < 0.18, roles, font, origin: Msg::raw("qt6ct/qt5ct"),
        // shortcut: qt6ct/qt5ct também não guarda raio; None
        radius: None, style: Style::Other })
}

/// Paleta Qt conforme a fonte escolhida, a partir do conteúdo já lido (`kde` = kdeglobals; `qtct` = pares conf/esquema do qt6ct/qt5ct).
fn qt_pick(source: QtSource, kde: Option<&str>, qtct: &[(String, String)]) -> Result<Sys, Msg> {
    match source {
        QtSource::Kde => qt_from_kde(&ini(kde.ok_or(Msg::new("kdeglobals não existe em ~/.config (escolha \"Usar tema Qt instalado\" ou aplique um tema KDE)", "kdeglobals not found in ~/.config (choose \"Installed Qt\" or apply a KDE theme)"))?))
            .ok_or_else(|| Msg::new("kdeglobals sem [Colors:Window]/[Colors:Selection]", "kdeglobals without [Colors:Window]/[Colors:Selection]")),
        QtSource::Installed => qtct.iter().find_map(|(c, sc)| qt_from_qtct(&ini(c), sc))
            .ok_or_else(|| Msg::new("nenhuma paleta personalizada do qt6ct/qt5ct em ~/.config (custom_palette=true)", "no custom qt6ct/qt5ct palette in ~/.config (custom_palette=true)")),
    }
}

pub fn qt(source: QtSource) -> Result<Sys, Msg> {
    let cfg = config_dir().ok_or(Msg::new("sem HOME", "no HOME"))?;
    let kde = if source == QtSource::Kde { std::fs::read_to_string(cfg.join("kdeglobals")).ok() } else { None };
    let mut qtct = vec![];
    if source == QtSource::Installed {
        for d in ["qt6ct/qt6ct.conf", "qt5ct/qt5ct.conf"] {
            if let Ok(s) = std::fs::read_to_string(cfg.join(d)) {
                let path = ini(&s).get("Appearance").and_then(|a| a.get("color_scheme_path")).cloned().unwrap_or_default();
                qtct.push((s, std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    let mut s = qt_pick(source, kde.as_deref(), &qtct)?;
    if source == QtSource::Kde && s.style == Style::Darkly {
        // raio do Darkly: darklyrc [Common] CornerRadius (padrão 9 do darkly.kcfg, 1..16)
        let r = std::fs::read_to_string(cfg.join("darklyrc")).ok().and_then(|t| { let m = ini(&t); m.get("Common")?.get("CornerRadius")?.parse::<u8>().ok() });
        s.radius = Some(r.unwrap_or(9).clamp(1, 16));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Lang;
    fn contrast(a: Rgb, b: Rgb) -> f32 { let (x, y) = (lum(a), lum(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }

    #[test]
    fn css_values_and_references() {
        let mut d = HashMap::new();
        parse_define_colors("@define-color a #112233;\n@define-color b @a;\n@define-color c rgba(255, 0, 10, 0.5);\n@define-color e #fff;\n@define-color f shade(@a, 1.2);\n@define-color loop1 @loop2; @define-color loop2 @loop1;", &mut d);
        let g = |n: &str| css_color(&format!("@{n}"), &d, 0);
        assert_eq!((g("a"), g("b"), g("c"), g("e")), (Some((0x11, 0x22, 0x33)), Some((0x11, 0x22, 0x33)), Some((255, 0, 10)), Some((255, 255, 255))));
        assert_eq!((g("f"), g("loop1"), g("nao_existe")), (None, None, None)); // sem travar nem inventar cor
        assert_eq!(css_color("#aabbccdd", &d, 0), Some((0xaa, 0xbb, 0xcc)));
    }

    #[test]
    fn gtk_defaults_follow_the_scheme_and_accent() {
        let none = HashMap::new();
        let (dk, isdark) = gtk_roles(&none, Some(true), gnome_accent("green"));
        assert!(isdark && dk.surface == (0x22, 0x22, 0x26) && dk.primary == (0x3a, 0x94, 0x4a));
        let (lt, isdark) = gtk_roles(&none, None, None);
        assert!(!isdark && lt.surface == (0xfa, 0xfa, 0xfb) && lt.primary == (0x35, 0x84, 0xe4));
        for r in [&dk, &lt] { assert!(contrast(r.on_surface, r.surface) >= 7.0 && contrast(r.on_surface_variant, r.surface) >= 3.0); }
    }

    #[test]
    fn gtk_theme_colors_win_and_decide_dark_when_the_system_is_silent() {
        let mut d = HashMap::new();
        parse_define_colors("@define-color theme_bg_color #282a36; @define-color theme_fg_color #f8f8f2; @define-color theme_selected_bg_color #bd93f9; @define-color theme_selected_fg_color #282a36; @define-color error_color #ff5555;", &mut d);
        let (r, dark) = gtk_roles(&d, None, gnome_accent("red")); // o css do tema ganha do accent do GNOME
        assert!(dark);
        assert_eq!((r.surface, r.on_surface, r.primary, r.error), ((0x28, 0x2a, 0x36), (0xf8, 0xf8, 0xf2), (0xbd, 0x93, 0xf9), (0xff, 0x55, 0x55)));
        assert!(!gtk_roles(&d, Some(false), None).1); // mas se o usuário disser "claro", vale o que ele disse
    }

    #[test]
    fn fonts() {
        assert_eq!(parse_gtk_font("'Cantarell 11'"), Some(("Cantarell".into(), 14.7)));
        assert_eq!(parse_gtk_font("Noto Sans Bold 10"), Some(("Noto Sans".into(), 13.3)));
        assert_eq!(parse_gtk_font("Cantarell"), None);
        assert_eq!(parse_qt_font("\"Noto Sans,10,-1,5,50,0,0,0,0,0\""), Some(("Noto Sans".into(), 13.3)));
        assert_eq!(parse_qt_font(",10"), None);
    }

    const KDE: &str = "[General]\nColorScheme=BreezeDark\nfont=Noto Sans,10,-1,5,50,0,0,0,0,0\n[Colors:Window]\nBackgroundNormal=32,35,38\nForegroundNormal=252,252,252\nForegroundInactive=161,169,177\nDecorationFocus=61,174,233\n[Colors:Selection]\nBackgroundNormal=61,174,233\nForegroundNormal=252,252,252\n[Colors:View]\nBackgroundNormal=27,30,32\nForegroundNegative=218,68,83\n";

    #[test]
    fn kde_breeze_dark() {
        let s = qt_from_kde(&ini(KDE)).unwrap();
        assert!(s.dark && s.origin.t(Lang::En) == "KDE BreezeDark");
        assert_eq!((s.roles.surface, s.roles.primary, s.roles.surface_container, s.roles.error, s.roles.on_surface_variant), ((32, 35, 38), (61, 174, 233), (27, 30, 32), (218, 68, 83), (161, 169, 177)));
        assert_eq!(s.font, Some(("Noto Sans".into(), 13.3)));
        assert!(qt_from_kde(&ini("[General]\nfoo=1")).is_none());
    }

    #[test]
    fn qtct_palette() {
        let conf = ini("[Appearance]\ncustom_palette=true\n[Fonts]\ngeneral=\"Inter,11,-1,5,50,0,0,0,0,0\"");
        // 21 cores; WindowText=#ffffff, Base=#1e1e2e, Window=#181825, Highlight=#89b4fa, HighlightedText=#11111b
        let mut c = vec!["#ff000000"; 21];
        for (i, v) in [(0, "#ffcdd6f4"), (9, "#ff1e1e2e"), (10, "#ff181825"), (12, "#ff89b4fa"), (13, "#ff11111b")] { c[i] = v; }
        let s = qt_from_qtct(&conf, &format!("[ColorScheme]\nactive_colors={}", c.join(", "))).unwrap();
        assert!(s.dark && s.roles.primary == (0x89, 0xb4, 0xfa) && s.roles.surface == (0x18, 0x18, 0x25) && s.font.unwrap().0 == "Inter");
        assert!(qt_from_qtct(&ini("[Appearance]\ncustom_palette=false"), "").is_none());
    }

    /// Roda de verdade nesta máquina; só confere que não quebra e que o resultado é legível.
    #[test]
    fn real_system_if_present() {
        for r in [gtk(GtkSource::Installed, None), gtk(GtkSource::Adwaita, None), qt(QtSource::Kde), qt(QtSource::Installed)].into_iter().flatten() {
            assert!(contrast(r.roles.on_surface, r.roles.surface) >= 3.0, "{}", r.origin.t(Lang::Pt));
        }
    }

    #[test]
    fn qt_widget_style_comes_from_kdeglobals() {
        let s = |w: &str| ini(&format!("[KDE]\nwidgetStyle={w}\n[Colors:Window]\nBackgroundNormal=34,34,34\nForegroundNormal=239,239,239\n[Colors:Selection]\nBackgroundNormal=27,145,213\n"));
        assert_eq!(qt_from_kde(&s("Darkly")).unwrap().style, Style::Darkly);
        assert_eq!(qt_from_kde(&s("Fusion")).unwrap().style, Style::Fusion);
        assert_eq!(qt_from_kde(&s("Windows")).unwrap().style, Style::Windows);
        assert_eq!(qt_from_kde(&s("Breeze")).unwrap().style, Style::Breeze);
        assert_eq!(qt_from_kde(&ini("[Colors:Window]\nBackgroundNormal=34,34,34\nForegroundNormal=239,239,239\n[Colors:Selection]\nBackgroundNormal=27,145,213\n")).unwrap().style, Style::Other);
        assert_eq!(Style::from_key("MS Windows 9x"), Style::Windows);
        assert_eq!(Style::from_key("lightly"), Style::Darkly);
        assert_eq!(Style::from_key("whatever"), Style::Other);
    }

    #[test]
    fn adwaita_mode_is_the_libadwaita_default() {
        let d = adwaita_sys(Some(true), None);
        assert!(d.dark && d.radius == Some(9) && d.origin.t(Lang::En) == "Adwaita (GNOME)");
        assert_eq!(d.font, Some(("Adwaita Sans".into(), 14.7)));
        assert_eq!((d.roles.surface, d.roles.surface_container, d.roles.on_surface, d.roles.primary, d.roles.error, d.roles.outline), ((0x22, 0x22, 0x26), (0x34, 0x34, 0x37), (255, 255, 255), (0x35, 0x84, 0xe4), (0xff, 0x7b, 0x63), (0x43, 0x43, 0x47)));
        let l = adwaita_sys(Some(false), None);
        assert!(!l.dark && l.roles.surface == (0xfa, 0xfa, 0xfb) && l.roles.surface_container == (255, 255, 255) && l.roles.on_surface == (0x32, 0x32, 0x37) && l.roles.outline == (0xe0, 0xe0, 0xe4));
        assert_eq!(adwaita_sys(Some(true), gnome_accent("green")).roles.primary, (0x3a, 0x94, 0x4a));
        for r in [&d, &l] { assert!(contrast(r.roles.on_surface, r.roles.surface) >= 7.0); }
    }

    #[test]
    fn gtk_button_radius_parser() {
        assert_eq!(parse_gtk_radius("@define-color a #fff;\nbutton { color: red; border-radius: 6px; }"), Some(6));
        assert_eq!(parse_gtk_radius("button:hover { border-radius: 4px }"), Some(4));
        assert_eq!(parse_gtk_radius("button { border-radius: 3px; }\nbutton { border-radius: 8px; }"), Some(8)); // a última regra vence
        assert_eq!(parse_gtk_radius(".card { border-radius: 12px; }\nbuttons { border-radius: 3px; }"), None); // não é regra de button
        assert_eq!(parse_gtk_radius("button { border-radius: 50%; }"), None);
        assert_eq!(parse_gtk_radius(""), None);
    }

    #[test]
    fn qt_source_picks_only_the_chosen_palette() {
        let mut c = vec!["#ff000000"; 21];
        for (i, v) in [(0, "#ffcdd6f4"), (9, "#ff1e1e2e"), (10, "#ff181825"), (12, "#ff89b4fa"), (13, "#ff11111b")] { c[i] = v; }
        let qtct = vec![("[Appearance]\ncustom_palette=true\n".to_string(), format!("[ColorScheme]\nactive_colors={}", c.join(", ")))];
        let k = qt_pick(QtSource::Kde, Some(KDE), &qtct).unwrap();
        assert!(k.dark && k.origin.t(Lang::En) == "KDE BreezeDark" && k.radius.is_none()); // mesmo com qt6ct presente, lê só kdeglobals
        let i = qt_pick(QtSource::Installed, Some(KDE), &qtct).unwrap();
        assert!(i.origin.t(Lang::En) == "qt6ct/qt5ct" && i.roles.primary == (0x89, 0xb4, 0xfa) && i.radius.is_none()); // e só qt6ct/qt5ct
        // cada fonte exige o próprio arquivo; não cai na outra
        assert!(qt_pick(QtSource::Kde, None, &qtct).is_err());
        assert!(qt_pick(QtSource::Installed, Some(KDE), &[]).is_err());
    }
}
