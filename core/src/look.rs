//! `theme.toml` no estilo do Alacritty: cores, fonte, janela e TUI. Escrito à mão; o app nunca o sobrescreve
//! (o que o app grava, como claro/escuro e idioma, fica no `ui.toml`).
//! - `import = ["outro.toml"]` junta arquivos (o que importa vence), até 5 níveis; import que não existe é ignorado (mas vigiado).
//! - Recarrega sozinho quando qualquer arquivo muda. Chave desconhecida ou cor inválida vira aviso, não quebra a UI.
//! - Cores do wallpaper: `ThemeKind::Matugen` roda o `matugen` (em segundo plano) e usa o resultado como base dos papéis M3.
use crate::system::{self, Sys};
use crate::theme::{parse_hex, roles, GtkSource, Lang, Msg, QtSource, Rgb, Roles, ThemeKind, UiConfig};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

/// `[colors]`: papéis M3 (`primary`, `surface`, `highlight`...). `[colors.dark]` e `[colors.light]` valem só naquele modo.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ColorsCfg {
    pub dark: HashMap<String, String>,
    pub light: HashMap<String, String>,
    #[serde(flatten)]
    pub any: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct MatugenCfg {
    /// Caminho da imagem, ou "auto" (GNOME, swww e KDE são detectados).
    pub wallpaper: String,
    pub scheme: String,
    pub prefer: String,
    pub contrast: f32,
}
impl Default for MatugenCfg {
    fn default() -> Self { Self { wallpaper: "auto".into(), scheme: "scheme-tonal-spot".into(), prefer: "saturation".into(), contrast: 0.0 } }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct FontCfg {
    /// Nome fontconfig ("Inter", "JetBrains Mono"); vazio = a sans-serif do sistema.
    pub family: String,
    pub size: f32,
}
impl Default for FontCfg { fn default() -> Self { Self { family: String::new(), size: 15.0 } } }

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct WindowCfg {
    /// 1.0 = opaca. Menos que 1 deixa a janela transparente (o blur é feito pelo compositor; ver docs/look.md).
    pub opacity: f32,
    pub sidebar_width: f32,
    pub radius: u8,
}
impl Default for WindowCfg { fn default() -> Self { Self { opacity: 1.0, sidebar_width: 260.0, radius: 12 } } }

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct TuiCfg {
    pub sidebar_width: u16,
    /// plain | rounded | double | thick
    pub border: String,
}
impl Default for TuiCfg { fn default() -> Self { Self { sidebar_width: 28, border: "rounded".into() } } }

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Look { pub colors: ColorsCfg, pub matugen: MatugenCfg, pub font: FontCfg, pub window: WindowCfg, pub tui: TuiCfg }

impl Look {
    fn clamped(mut self) -> Self {
        self.window.opacity = self.window.opacity.clamp(0.2, 1.0);
        self.window.sidebar_width = self.window.sidebar_width.clamp(180.0, 600.0);
        self.font.size = self.font.size.clamp(11.0, 32.0);
        self.tui.sidebar_width = self.tui.sidebar_width.clamp(16, 60);
        self
    }
}

/// Arquivo criado pelo botão "abrir arquivo de customização". Linhas `#:` são exemplos prontos (tire o `#:`); `# ` é texto.
pub const TEMPLATE: &str = include_str!("theme.template.toml");

pub fn dir() -> Option<PathBuf> {
    let h = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(Path::new(&h).join(".config/exoinput"))
}
pub fn path() -> Option<PathBuf> { dir().map(|d| d.join("theme.toml")) }

fn expand(s: &str, base: &Path) -> PathBuf {
    if let (Some(r), Some(h)) = (s.strip_prefix("~/"), std::env::var_os("HOME")) { return Path::new(&h).join(r); }
    let p = Path::new(s);
    if p.is_absolute() { p.into() } else { base.join(p) }
}

fn merge(a: &mut toml::Table, b: toml::Table) {
    for (k, v) in b {
        match (a.get_mut(&k), v) {
            (Some(toml::Value::Table(x)), toml::Value::Table(y)) => merge(x, y),
            (_, v) => { a.insert(k, v); }
        }
    }
}

fn read_merged(path: &Path, depth: u8, files: &mut Vec<PathBuf>) -> Result<toml::Table, Msg> {
    if depth > 5 { return Err(Msg::new("import em cadeia demais (ciclo?)", "import chain too deep (cycle?)")); }
    files.push(path.into());
    if !path.exists() { return Ok(toml::Table::new()); }
    let text = std::fs::read_to_string(path).map_err(|e| Msg::raw(format!("{}: {e}", path.display())))?;
    let mut t: toml::Table = text.parse().map_err(|e| Msg::raw(format!("{}: {e}", path.display())))?;
    let mut out = toml::Table::new();
    if let Some(imp) = t.remove("import") {
        let bad = || Msg::new(format!("{}: `import` deve ser uma lista de caminhos", path.display()), format!("{}: `import` must be a list of paths", path.display()));
        for i in imp.as_array().ok_or_else(bad)? {
            let s = i.as_str().ok_or_else(bad)?;
            merge(&mut out, read_merged(&expand(s, path.parent().unwrap_or(Path::new("."))), depth + 1, files)?);
        }
    }
    merge(&mut out, t);
    Ok(out)
}

pub fn stamp(files: &[PathBuf]) -> Vec<Option<SystemTime>> { files.iter().map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok()).collect() }

pub struct Loaded { pub look: Look, pub files: Vec<PathBuf>, pub stamp: Vec<Option<SystemTime>>, pub err: Option<Msg> }

/// Erro de leitura/validação: `look` volta ao padrão e `err` diz o motivo (quem chama decide se mantém o anterior).
pub fn load_from(main: &Path) -> Loaded {
    let mut files = vec![];
    let r = read_merged(main, 0, &mut files).and_then(|t| toml::Value::Table(t).try_into::<Look>().map_err(|e| Msg::raw(format!("{}: {e}", main.display()))));
    let stamp = stamp(&files);
    match r {
        Ok(l) => Loaded { look: l.clamped(), files, stamp, err: None },
        Err(e) => Loaded { look: Look::default(), files, stamp, err: Some(e) },
    }
}

/// Paleta do matugen: cada papel nos dois modos (uma chamada serve ao switch claro/escuro).
#[derive(Debug, Clone, PartialEq)]
pub struct Palette { dark: HashMap<String, Rgb>, light: HashMap<String, Rgb> }
impl Palette {
    /// Formato do `matugen ... --json hex` (4.x): `colors.<papel>.{dark,light}.color`.
    pub fn from_json(s: &str) -> Result<Self, Msg> {
        let v: serde_json::Value = serde_json::from_str(s).map_err(|e| Msg::new(format!("JSON do matugen inválido: {e}"), format!("invalid matugen JSON: {e}")))?;
        let colors = v["colors"].as_object().ok_or_else(|| Msg::new("JSON do matugen sem `colors`", "matugen JSON without `colors`"))?;
        let (mut dark, mut light) = (HashMap::new(), HashMap::new());
        for (name, m) in colors {
            for (mode, out) in [("dark", &mut dark), ("light", &mut light)] {
                if let Some(c) = m[mode]["color"].as_str().and_then(parse_hex) { out.insert(name.clone(), c); }
            }
        }
        Ok(Self { dark, light })
    }
    pub fn roles(&self, dark: bool) -> Option<Roles> {
        let m = if dark { &self.dark } else { &self.light };
        let g = |k: &str| m.get(k).copied();
        let (primary, surface, on_surface, surface_container, outline, on_surface_variant) =
            (g("primary")?, g("surface")?, g("on_surface")?, g("surface_container")?, g("outline")?, g("on_surface_variant")?);
        Some(Roles { primary, on_primary: g("on_primary")?, surface, on_surface, surface_container, outline, error: g("error")?,
            on_surface_variant, highlight: g("tertiary")?,
            // matugen novo já exporta estes; sem eles, deriva do que existe
            primary_container: g("primary_container").unwrap_or_else(|| system::mix(primary, surface, 0.75)),
            on_primary_container: g("on_primary_container").unwrap_or(on_surface),
            secondary_container: g("secondary_container").unwrap_or_else(|| system::mix(surface_container, primary, 0.14)),
            on_secondary_container: g("on_secondary_container").unwrap_or(on_surface),
            outline_variant: g("outline_variant").unwrap_or_else(|| system::mix(outline, surface, 0.5)) })
    }
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'%' {
            if let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(v); i += 3; continue; }
        }
        o.push(b[i]); i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}
fn uri_path(s: &str) -> Option<PathBuf> {
    let s = s.trim().trim_matches(|c| c == '\'' || c == '"');
    let p = s.strip_prefix("file://").unwrap_or(s);
    p.starts_with('/').then(|| PathBuf::from(pct_decode(p)))
}
/// `gsettings get org.gnome.desktop.background picture-uri` -> `'file:///home/x/a.png'`
pub fn parse_gsettings(s: &str) -> Option<PathBuf> { uri_path(s) }
/// `swww query` -> `: eDP-1: 1920x1080, scale: 1, currently displaying: image: /home/x/a.png`
pub fn parse_swww(s: &str) -> Option<PathBuf> { s.lines().find_map(|l| l.split("image: ").nth(1)).and_then(uri_path) }
/// `~/.config/plasma-org.kde.plasma.desktop-appletsrc` -> linha `Image=file:///home/x/a.png`
pub fn parse_plasma(s: &str) -> Option<PathBuf> { s.lines().find_map(|l| l.trim().strip_prefix("Image=")).and_then(uri_path) }
/// Look-and-feel padrão do Plasma (`contents/defaults`): `[Wallpaper] Image=Next` (nome de um pacote em /usr/share/wallpapers) ou um caminho.
pub fn lol_image(s: &str) -> Option<String> { system::ini(s).get("Wallpaper")?.get("Image").cloned() }

/// Wallpaper do Plasma: o `Image=` do appletsrc; sem ele, o nome do look-and-feel atual resolvido em /usr/share/wallpapers (maior resolução).
fn plasma_wallpaper() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let applets = std::fs::read_to_string(home.join(".config/plasma-org.kde.plasma.desktop-appletsrc")).ok()?;
    if let Some(p) = parse_plasma(&applets).filter(|p| p.exists()) { return Some(p); }
    // Plasma não grava LookAndFeelPackage quando o usuário nunca trocou o look-and-feel: o padrão é o Breeze
    let lol = system::ini(&std::fs::read_to_string(home.join(".config/kdeglobals")).ok()?).get("KDE").and_then(|k| k.get("LookAndFeelPackage")).cloned()
        .unwrap_or_else(|| "org.kde.breeze.desktop".into());
    let img = lol_image(&std::fs::read_to_string(format!("/usr/share/plasma/look-and-feel/{lol}/contents/defaults")).ok()?)?;
    if img.starts_with('/') { return Some(PathBuf::from(img)); }
    let mut files: Vec<PathBuf> = std::fs::read_dir(format!("/usr/share/wallpapers/{img}/contents/images")).ok()?.flatten().map(|e| e.path())
        .filter(|p| matches!(p.extension().and_then(|s| s.to_str()), Some("png" | "jpg" | "jpeg"))).collect();
    files.sort();
    let res = |p: &PathBuf| p.file_stem().and_then(|s| s.to_str()).and_then(|n| n.split_once('x')).and_then(|(w, h)| Some(w.parse::<u32>().ok()? * h.parse::<u32>().ok()?));
    files.into_iter().max_by_key(|p| res(p).unwrap_or(0))
}

fn sh(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Wallpaper atual. shortcut: só GNOME, swww e KDE; Hyprland com hyprpaper/outros precisam de `[matugen] wallpaper`.
pub fn wallpaper() -> Option<PathBuf> {
    let desk = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_uppercase();
    let order: [&str; 3] = if desk.contains("KDE") { ["kde", "swww", "gnome"] } else if desk.contains("GNOME") { ["gnome", "swww", "kde"] } else { ["swww", "kde", "gnome"] };
    order.iter().find_map(|k| match *k {
        "gnome" => ["picture-uri-dark", "picture-uri"].iter().find_map(|key| sh("gsettings", &["get", "org.gnome.desktop.background", key]).and_then(|s| parse_gsettings(&s))),
        "swww" => sh("swww", &["query"]).and_then(|s| parse_swww(&s)),
        _ => plasma_wallpaper(),
    }.filter(|p| p.exists()))
}

fn source_of(c: &MatugenCfg) -> Option<PathBuf> { if c.wallpaper == "auto" { wallpaper() } else { Some(expand(&c.wallpaper, Path::new("."))) } }
fn src_stamp(p: &Path) -> Option<SystemTime> { std::fs::metadata(p).and_then(|m| m.modified()).ok() }

/// Roda `matugen image` (pode levar um segundo: chame fora da thread da UI).
pub fn run_matugen(c: &MatugenCfg) -> Result<(Palette, PathBuf), Msg> {
    let img = source_of(c).ok_or_else(|| Msg::new("não achei o wallpaper (GNOME, swww e KDE são detectados); defina [matugen] wallpaper no theme.toml", "no wallpaper found (GNOME, swww and KDE are detected); set [matugen] wallpaper in theme.toml"))?;
    let o = Command::new("matugen").arg("image").arg(&img)
        .args(["--json", "hex", "--dry-run", "-q", "--prefer", &c.prefer, "-t", &c.scheme, "--contrast", &c.contrast.to_string()]).output()
        .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { Msg::new("matugen não está instalado (no Arch: pacman -S matugen)", "matugen is not installed (on Arch: pacman -S matugen)") } else { Msg::raw(e.to_string()) })?;
    if !o.status.success() {
        let why = String::from_utf8_lossy(&o.stderr).lines().map(str::trim).filter(|l| !l.is_empty()).take(3).collect::<Vec<_>>().join(" ");
        return Err(Msg::new(format!("matugen falhou: {why}"), format!("matugen failed: {why}")));
    }
    Ok((Palette::from_json(&String::from_utf8_lossy(&o.stdout))?, img))
}

type Job = Receiver<Result<(Palette, PathBuf), Msg>>;

/// Estado visual compartilhado por GUI e TUI: `theme.toml` (recarrega sozinho) + papéis de cor resolvidos.
pub struct Appearance {
    pub look: Look,
    pub roles: Option<Roles>,
    /// Claro/escuro em vigor: o do switch, ou o do sistema nos temas GTK/Qt.
    pub dark: bool,
    pub warnings: Vec<Msg>,
    sys: Option<Sys>,
    sys_err: Option<Msg>,
    sys_job: Option<Receiver<Result<Sys, Msg>>>,
    sys_at: Instant,
    sys_src: Option<(GtkSource, QtSource, Option<bool>)>,
    kind: ThemeKind,
    main: Option<PathBuf>,
    files: Vec<PathBuf>,
    stamp: Vec<Option<SystemTime>>,
    look_err: Option<Msg>,
    palette: Option<Palette>,
    src: Option<(PathBuf, Option<SystemTime>)>,
    matugen_err: Option<Msg>,
    job: Option<Job>,
    last_check: Instant,
    key: Option<(ThemeKind, bool, String)>,
    first: bool,
}

impl Appearance {
    pub fn new() -> Self { Self::with_path(path()) }
    pub fn with_path(main: Option<PathBuf>) -> Self {
        Self { look: Look::default(), roles: None, dark: true, warnings: vec![], sys: None, sys_err: None, sys_job: None, sys_at: Instant::now(), sys_src: None, kind: ThemeKind::Default, main, files: vec![], stamp: vec![], look_err: None, palette: None, src: None,
            matugen_err: None, job: None, last_check: Instant::now(), key: None, first: true }
    }

    /// Fonte em vigor (família, px): a do `theme.toml` se ela definir família; nos temas GTK/Qt, a do sistema.
    pub fn font(&self) -> (String, f32) {
        match (&self.sys, self.kind.is_system(), self.look.font.family.is_empty()) {
            (Some(Sys { font: Some(f), .. }), true, true) => f.clone(),
            _ => (self.look.font.family.clone(), self.look.font.size),
        }
    }

    /// De onde vieram as cores do sistema (GTK/Qt), para as configurações.
    pub fn sys_origin(&self, l: Lang) -> Option<String> { self.sys.as_ref().map(|s| s.origin.t(l)) }

    /// Canto do tema do sistema em px (Adwaita = 6; GTK instalado = `border-radius` do button; Qt/KDE = None).
    pub fn radius(&self) -> Option<u8> { self.sys.as_ref().and_then(|s| s.radius) }

    /// Application style Qt aplicado (`kdeglobals [KDE] widgetStyle`); `Other` fora do Qt/KDE.
    pub fn style(&self) -> crate::system::Style { self.sys.as_ref().map_or(crate::system::Style::Other, |s| s.style) }

    /// Wallpaper/imagem usada pela paleta atual (para mostrar nas configurações).
    pub fn source(&self) -> Option<&Path> { self.src.as_ref().map(|s| s.0.as_path()) }

    fn spawn(&mut self) {
        let c = self.look.matugen.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || { let _ = tx.send(run_matugen(&c)); });
        self.job = Some(rx);
        self.last_check = Instant::now();
    }

    /// Chame a cada quadro/tick (é barato: só olha o mtime dos arquivos). true = algo visual mudou.
    pub fn update(&mut self, ui: &UiConfig) -> bool {
        let mut changed = std::mem::take(&mut self.first);
        if let Some(m) = self.main.clone() {
            if changed || stamp(&self.files) != self.stamp {
                let l = load_from(&m);
                self.files = l.files; self.stamp = l.stamp; self.look_err = l.err.clone();
                if l.err.is_none() || changed { // erro mantém o visual anterior, menos na 1ª leitura
                    if l.err.is_none() && l.look.matugen != self.look.matugen { self.palette = None; self.src = None; }
                    if l.err.is_none() { self.look = l.look; }
                }
                self.matugen_err = None;
                changed = true;
            }
        }
        if ui.theme == ThemeKind::Matugen && self.job.is_none() {
            let stale = self.last_check.elapsed() > Duration::from_secs(5) && self.matugen_err.is_none() && self.palette.is_some()
                && source_of(&self.look.matugen).map(|p| { let s = src_stamp(&p); (p, s) }) != self.src;
            if (self.palette.is_none() && self.matugen_err.is_none()) || stale { self.spawn(); }
        }
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(Ok((p, img))) => { self.src = Some((img.clone(), src_stamp(&img))); self.palette = Some(p); self.matugen_err = None; self.job = None; changed = true; }
                Ok(Err(e)) => { self.matugen_err = Some(e); self.job = None; changed = true; }
                Err(TryRecvError::Disconnected) => self.job = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        self.kind = ui.theme;
        if ui.theme.is_system() {
            // gsettings/arquivos fora da thread da UI; relê a cada 3 s, ou na hora se mudou o tema ou a fonte dele
            // Adwaita (só ele) segue o switch claro/escuro do app; o GTK instalado e o Qt seguem o sistema
            let adk = if ui.theme == ThemeKind::Gtk && ui.gtk_source == GtkSource::Adwaita { Some(ui.dark) } else { None };
            let src = (ui.gtk_source, ui.qt_source, adk);
            let theme_changed = self.key.as_ref().map_or(true, |k| k.0 != ui.theme);
            let src_changed = self.sys_src != Some(src);
            if self.sys_job.is_none() && (self.sys_at.elapsed() > Duration::from_secs(3) || theme_changed || src_changed) {
                let gtk = ui.theme == ThemeKind::Gtk;
                let (tx, rx) = channel();
                std::thread::spawn(move || { let _ = tx.send(if gtk { system::gtk(src.0, src.2) } else { system::qt(src.1) }); });
                self.sys_job = Some(rx); self.sys_at = Instant::now(); self.sys_src = Some(src);
                if theme_changed || src_changed { self.sys = None; self.sys_err = None; }
            }
            if let Some(rx) = &self.sys_job {
                match rx.try_recv() {
                    Ok(r) => { self.sys_job = None; let (s, e) = match r { Ok(s) => (Some(s), None), Err(e) => (None, Some(e)) }; if s != self.sys || e != self.sys_err { changed = true; } self.sys = s; self.sys_err = e; }
                    Err(TryRecvError::Disconnected) => self.sys_job = None,
                    Err(TryRecvError::Empty) => {}
                }
            }
        }
        let key = (ui.theme, ui.dark, ui.seed.clone());
        if changed || self.key.as_ref() != Some(&key) {
            self.resolve(ui);
            self.key = Some(key);
            changed = true;
        }
        changed
    }

    fn resolve(&mut self, ui: &UiConfig) {
        self.warnings.clear();
        self.warnings.extend(self.look_err.clone());
        self.dark = match (ui.theme.is_system(), &self.sys) { (true, Some(s)) => s.dark, _ => ui.dark };
        let c = &self.look.colors;
        let over = if self.dark { &c.dark } else { &c.light };
        let base = match ui.theme {
            ThemeKind::Matugen => {
                self.warnings.extend(self.matugen_err.clone());
                self.palette.as_ref().and_then(|p| p.roles(ui.dark)).or_else(|| roles(&ui.seed, ui.dark))
            }
            ThemeKind::Material3 => roles(&ui.seed, ui.dark),
            ThemeKind::Gtk | ThemeKind::Qt => {
                let tag = if ui.theme == ThemeKind::Gtk { "GTK" } else { "Qt" };
                self.warnings.extend(self.sys_err.as_ref().map(|e| Msg { pt: format!("{tag}: {}", e.pt), en: format!("{tag}: {}", e.en) }));
                self.sys.as_ref().map(|s| s.roles.clone()).or_else(|| roles(&ui.seed, ui.dark))
            }
            ThemeKind::Default if c.any.is_empty() && over.is_empty() => None,
            ThemeKind::Default => roles(&ui.seed, ui.dark),
        };
        self.roles = base.map(|mut r| {
            for (name, hex) in c.any.iter().chain(over.iter()) {
                match parse_hex(hex) {
                    None => self.warnings.push(Msg::new(format!("theme.toml: cor inválida em {name} ({hex}); use #RRGGBB"), format!("theme.toml: invalid color in {name} ({hex}); use #RRGGBB"))),
                    Some(rgb) => if !r.set(name, rgb) { self.warnings.push(Msg::new(format!("theme.toml: papel de cor desconhecido: {name}"), format!("theme.toml: unknown color role: {name}"))) },
                }
            }
            r
        });
    }
}

impl Default for Appearance { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("exoinput-look-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn write(p: &Path, s: &str) { std::fs::File::create(p).unwrap().write_all(s.as_bytes()).unwrap(); }
    // formato real do `matugen image ... --json hex` 4.2 (só os papéis que usamos)
    const JSON: &str = r##"{"colors":{
      "primary":{"dark":{"color":"#cfbdfe"},"default":{"color":"#cfbdfe"},"light":{"color":"#65558f"}},
      "on_primary":{"dark":{"color":"#361e5c"},"light":{"color":"#ffffff"}},
      "surface":{"dark":{"color":"#141218"},"light":{"color":"#fef7ff"}},
      "on_surface":{"dark":{"color":"#e6e0e9"},"light":{"color":"#1d1b20"}},
      "surface_container":{"dark":{"color":"#211f26"},"light":{"color":"#f3edf7"}},
      "outline":{"dark":{"color":"#948f99"},"light":{"color":"#7a757f"}},
      "error":{"dark":{"color":"#ffb4ab"},"light":{"color":"#ba1a1a"}},
      "on_surface_variant":{"dark":{"color":"#cac4d0"},"light":{"color":"#49454f"}},
      "tertiary":{"dark":{"color":"#efb8c8"},"light":{"color":"#7d5260"}}}}"##;

    #[test]
    fn defaults_and_clamps() {
        let l = load_from(&tmp("none").join("theme.toml"));          // arquivo ausente = padrão, sem erro
        assert!(l.err.is_none() && l.look == Look::default());
        let d = tmp("clamp"); write(&d.join("theme.toml"), "[window]\nopacity = 0.0\nsidebar_width = 9999\n[font]\nsize = 1\n[tui]\nsidebar_width = 1\n");
        let l = load_from(&d.join("theme.toml")).look;
        assert_eq!((l.window.opacity, l.window.sidebar_width, l.font.size, l.tui.sidebar_width), (0.2, 600.0, 11.0, 16));
    }

    #[test]
    fn typo_is_an_error_not_a_silent_default() {
        let d = tmp("typo"); write(&d.join("theme.toml"), "[window]\nopacty = 0.5\n");
        let l = load_from(&d.join("theme.toml"));
        assert!(l.err.unwrap().t(Lang::En).contains("opacty"));
    }

    #[test]
    fn import_merges_deeply_and_main_file_wins() {
        let d = tmp("import");
        write(&d.join("base.toml"), "[window]\nopacity = 0.5\nradius = 4\n[colors]\nprimary = \"#111111\"\n[colors.dark]\nsurface = \"#222222\"\n");
        write(&d.join("theme.toml"), "import = [\"base.toml\", \"nao-existe.toml\"]\n[window]\nopacity = 0.9\n[colors]\nhighlight = \"#ffb86c\"\n");
        let l = load_from(&d.join("theme.toml"));
        assert!(l.err.is_none(), "{:?}", l.err);
        let k = &l.look;
        assert_eq!((k.window.opacity, k.window.radius), (0.9, 4));                       // opacity do principal; radius veio do import
        assert_eq!((k.colors.any["primary"].as_str(), k.colors.any["highlight"].as_str(), k.colors.dark["surface"].as_str()), ("#111111", "#ffb86c", "#222222"));
        assert_eq!(l.files.len(), 3);                                                    // import ausente também é vigiado
        let d2 = tmp("cycle"); write(&d2.join("a.toml"), "import = [\"a.toml\"]\n");
        assert!(load_from(&d2.join("a.toml")).err.unwrap().t(Lang::Pt).contains("ciclo"));
    }

    #[test]
    fn palette_from_matugen_json_gives_both_modes() {
        let p = Palette::from_json(JSON).unwrap();
        assert_eq!(p.roles(true).unwrap().primary, (0xcf, 0xbd, 0xfe));
        assert_eq!(p.roles(false).unwrap().primary, (0x65, 0x55, 0x8f));
        assert_eq!(p.roles(true).unwrap().highlight, (0xef, 0xb8, 0xc8));                // highlight = tertiary
        assert!(Palette::from_json("{}").is_err() && Palette::from_json("nao json").is_err());
        assert!(Palette::from_json(r##"{"colors":{"primary":{"dark":{"color":"#cfbdfe"}}}}"##).unwrap().roles(true).is_none()); // faltam papéis
    }

    #[test]
    fn resolve_applies_overrides_per_mode_and_warns() {
        let d = tmp("resolve");
        write(&d.join("theme.toml"), "[colors]\nhighlight = \"#ff0000\"\nbogus = \"#00ff00\"\nprimary = \"vermelho\"\n[colors.light]\nsurface = \"#ffffff\"\n");
        let mut ap = Appearance::with_path(Some(d.join("theme.toml")));
        let mut ui = UiConfig { theme: ThemeKind::Material3, dark: true, ..UiConfig::default() };
        assert!(ap.update(&ui));
        let r = ap.roles.clone().unwrap();
        assert_eq!(r.highlight, (255, 0, 0));
        assert_ne!(r.surface, (255, 255, 255));                                          // [colors.light] não vale no escuro
        assert!(ap.warnings.iter().any(|w| w.en.contains("bogus")) && ap.warnings.iter().any(|w| w.pt.contains("vermelho")), "{:?}", ap.warnings);
        ui.dark = false;
        assert!(ap.update(&ui));
        assert_eq!(ap.roles.as_ref().unwrap().surface, (255, 255, 255));
        assert!(!ap.update(&ui));                                                        // nada mudou: não refaz
        ui.theme = ThemeKind::Default;                                                   // Default com overrides ainda aplica
        ap.update(&ui); assert_eq!(ap.roles.as_ref().unwrap().highlight, (255, 0, 0));
        let mut none = Appearance::with_path(Some(tmp("empty").join("theme.toml")));
        none.update(&ui); assert!(none.roles.is_none());                                 // Default sem overrides = sem papéis
    }

    #[test]
    fn theme_toml_reloads_and_a_broken_edit_keeps_the_old_look() {
        let d = tmp("reload"); let f = d.join("theme.toml");
        write(&f, "[window]\nsidebar_width = 300\n");
        let mut ap = Appearance::with_path(Some(f.clone()));
        let ui = UiConfig::default();
        ap.update(&ui); assert_eq!(ap.look.window.sidebar_width, 300.0);
        std::thread::sleep(Duration::from_millis(30));                                   // mtime precisa mudar
        write(&f, "[window]\nsidebar_width = 400\n");
        assert!(ap.update(&ui)); assert_eq!(ap.look.window.sidebar_width, 400.0);
        std::thread::sleep(Duration::from_millis(30));
        write(&f, "[window\nquebrado");
        ap.update(&ui);
        assert_eq!(ap.look.window.sidebar_width, 400.0);                                 // manteve
        assert!(ap.warnings.iter().any(|w| w.en.contains("theme.toml")), "{:?}", ap.warnings);
    }

    /// O template em packaging/matugen gera um arquivo que o theme.toml consegue importar, com os mesmos valores do JSON.
    #[test]
    fn matugen_template_output_is_importable() {
        if !have_matugen() { eprintln!("matugen ausente: teste pulado"); return; }
        let d = tmp("template"); let (img, out) = (d.join("w.png"), d.join("colors.toml"));
        write_png(&img);
        let tpl = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging/matugen/exoinput-colors.toml");
        write(&d.join("matugen.toml"), &format!("[config]\n[templates.exoinput]\ninput_path = '{}'\noutput_path = '{}'\n", tpl.display(), out.display()));
        let o = Command::new("matugen").args(["-c"]).arg(d.join("matugen.toml")).arg("image").arg(&img).args(["--prefer", "saturation", "-q"]).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        write(&d.join("theme.toml"), &format!("import = ['{}']\n[window]\nopacity = 0.9\n", out.display()));
        let l = load_from(&d.join("theme.toml"));
        assert!(l.err.is_none(), "{:?}", l.err);
        let (pal, _) = run_matugen(&MatugenCfg { wallpaper: img.to_string_lossy().into(), ..Default::default() }).unwrap();
        let ui = |dark| UiConfig { theme: ThemeKind::Default, dark, ..UiConfig::default() };
        let mut ap = Appearance::with_path(Some(d.join("theme.toml")));
        for dark in [true, false] {
            ap.update(&ui(dark));
            assert_eq!(ap.roles.clone().unwrap(), pal.roles(dark).unwrap(), "dark={dark}, avisos: {:?}", ap.warnings);   // o arquivo importado == a chamada direta
        }
        assert!(ap.warnings.is_empty() && ap.look.window.opacity == 0.9);
    }

    /// Tema Qt de ponta a ponta: kdeglobals falso -> Appearance -> papéis, claro/escuro do SISTEMA (ignora o switch) e fonte.
    #[test]
    fn qt_theme_follows_kdeglobals_dark_mode_and_font() {
        let d = tmp("qt");
        write(&d.join("kdeglobals"), "[General]\nfont=Noto Sans,10,-1,5,50,0,0,0,0,0\n[Colors:Window]\nBackgroundNormal=32,35,38\nForegroundNormal=252,252,252\n[Colors:Selection]\nBackgroundNormal=61,174,233\nForegroundNormal=252,252,252\n");
        std::env::set_var("XDG_CONFIG_HOME", &d);
        let mut ap = Appearance::with_path(Some(d.join("theme.toml")));
        let ui = UiConfig { theme: ThemeKind::Qt, dark: false, ..UiConfig::default() }; // o switch diz "claro", o sistema diz escuro
        for _ in 0..100 { ap.update(&ui); if ap.sys_origin(Lang::Pt).is_some() { break; } std::thread::sleep(Duration::from_millis(20)); }
        assert!(ap.sys_origin(Lang::Pt).is_some(), "{:?}", ap.warnings);
        assert_eq!((ap.roles.clone().unwrap().primary, ap.dark), ((61, 174, 233), true));
        assert_eq!(ap.font(), ("Noto Sans".into(), 13.3));
        write(&d.join("theme.toml"), "[font]\nfamily = \"Inter\"\nsize = 16\n");     // a fonte do theme.toml vence a do sistema
        std::thread::sleep(Duration::from_millis(30)); ap.update(&ui);
        assert_eq!(ap.font(), ("Inter".into(), 16.0));
        std::fs::remove_file(d.join("kdeglobals")).unwrap();                             // sem arquivo: aviso, e cai no seed (sem travar)
        let mut ap = Appearance::with_path(None);
        for _ in 0..100 { ap.update(&ui); if ap.warnings.iter().any(|w| w.en.contains("Qt")) { break; } std::thread::sleep(Duration::from_millis(20)); }
        assert!(ap.warnings.iter().any(|w| w.en.starts_with("Qt:")) && ap.roles.is_some() && !ap.dark, "{:?}", ap.warnings);
    }

    #[test]
    fn radius_comes_from_the_system_theme() {
        let mut ap = Appearance::with_path(None);
        assert_eq!(ap.radius(), None);
        let z = (0, 0, 0);
        ap.sys = Some(Sys { roles: Roles { primary: z, on_primary: z, surface: z, on_surface: z, surface_container: z, outline: z, error: z, on_surface_variant: z, highlight: z, primary_container: z, on_primary_container: z, secondary_container: z, on_secondary_container: z, outline_variant: z },
            dark: true, font: None, origin: Msg::raw("teste"), radius: Some(6), style: crate::system::Style::Other });
        assert_eq!(ap.radius(), Some(6));
    }

    #[test]
    fn plasma_look_and_feel_wallpaper_name() {
        assert_eq!(super::lol_image("[Wallpaper]
Image=Next
"), Some("Next".into()));
        assert_eq!(super::lol_image("[Other]
Image=x
"), None);
        assert_eq!(super::parse_plasma("Image=file:///home/x/a%20b.png").as_deref(), Some(Path::new("/home/x/a b.png")));
    }

    #[test]
    fn wallpaper_parsers() {
        assert_eq!(parse_gsettings("'file:///home/x/Imagens/a%20b.png'\n"), Some("/home/x/Imagens/a b.png".into()));
        assert_eq!(parse_gsettings("''\n"), None);
        assert_eq!(parse_swww(": eDP-1: 1920x1080, scale: 1, currently displaying: image: /home/x/w.jpg\n"), Some("/home/x/w.jpg".into()));
        assert_eq!(parse_swww(": eDP-1: 1920x1080, currently displaying: color: 112233\n"), None);
        assert_eq!(parse_plasma("[Containments][1]\nplugin=x\nImage=file:///usr/share/w.png\n"), Some("/usr/share/w.png".into()));
        assert_eq!(pct_decode("100%"), "100%");                                           // % solto no fim não quebra
    }

    fn have_matugen() -> bool { Command::new("matugen").arg("--version").output().is_ok() }

    /// PNG 8x8 xadrez vermelho/azul feito à mão (sem dependência de imagem).
    fn write_png(path: &Path) {
        let (w, h) = (8u32, 8u32);
        let mut raw = vec![]; for y in 0..h { raw.push(0u8); for x in 0..w { raw.extend(if (x + y) % 2 == 0 { [200u8, 30, 30] } else { [30, 60, 200] }); } }
        let crc = |d: &[u8]| { let mut c = 0xffff_ffffu32; for b in d { c ^= *b as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 }; } } !c };
        let adler = { let (mut a, mut b) = (1u32, 0u32); for x in &raw { a = (a + *x as u32) % 65521; b = (b + a) % 65521; } (b << 16) | a };
        let mut z = vec![0x78u8, 0x01, 0x01]; z.extend((raw.len() as u16).to_le_bytes()); z.extend((!(raw.len() as u16)).to_le_bytes()); z.extend(&raw); z.extend(adler.to_be_bytes());
        let chunk = |t: &[u8; 4], body: &[u8]| { let mut c = (body.len() as u32).to_be_bytes().to_vec(); let mut tb = t.to_vec(); tb.extend(body); c.extend(&tb); c.extend(crc(&tb).to_be_bytes()); c };
        let mut ihdr = w.to_be_bytes().to_vec(); ihdr.extend(h.to_be_bytes()); ihdr.extend([8, 2, 0, 0, 0]);
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec(); out.extend(chunk(b"IHDR", &ihdr)); out.extend(chunk(b"IDAT", &z)); out.extend(chunk(b"IEND", &[]));
        std::fs::write(path, out).unwrap();
    }

    /// Com o matugen de verdade (pula se não estiver instalado): imagem -> paleta -> papéis.
    #[test]
    fn real_matugen_if_installed() {
        if !have_matugen() { eprintln!("matugen ausente: teste pulado"); return; }
        let d = tmp("matugen"); let img = d.join("w.png");
        write_png(&img);
        let (p, src) = run_matugen(&MatugenCfg { wallpaper: img.to_string_lossy().into(), ..Default::default() }).unwrap();
        assert_eq!(src, img);
        let (dk, lt) = (p.roles(true).unwrap(), p.roles(false).unwrap());
        assert_ne!(dk.surface, lt.surface);                                              // os dois modos vieram da mesma chamada
        assert!(run_matugen(&MatugenCfg { wallpaper: "/nao/existe.png".into(), ..Default::default() }).is_err());
    }

    #[test]
    fn template_is_valid_empty_and_its_examples_parse() {
        let l: Look = toml::from_str(TEMPLATE).unwrap();
        assert_eq!(l, Look::default()); // tudo comentado = padrão
        let on = TEMPLATE.replace("#:", "");
        let l: Look = toml::from_str(&on).unwrap();
        assert_eq!((l.font.family.as_str(), l.window.sidebar_width, l.tui.border.as_str()), ("Inter", 280.0, "rounded"));
        assert_eq!(l.colors.any["highlight"], "#ffb86c");
    }
}
