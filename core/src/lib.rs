//! Plataforma-independente: perfis, camadas, ações e o motor com estado (chording, sticky, timing de teclas).
//! Backends (evdev/uinput no Linux, CGEventTap no macOS) chamam `Engine::handle` e traduzem `Out`.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub mod apps;
pub mod edit;
pub mod theme;
pub use apps::running_gui_apps;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Button { Left, Right, Middle, X1, X2, WheelUp, WheelDown, WheelLeft, WheelRight }

/// Os 9 modos do XMBC para "Simulated Keys". 4/5 (outra thread) valem como 1/2:
/// shortcut: sem macros com {DELAY} nada bloqueia, então thread separada não faz diferença; mudar se macros com delay forem suportadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum KeyTiming {
    #[default] Pressed,         // 1 ao pressionar
    Released,                   // 2 ao soltar
    During,                     // 3 desce ao pressionar, sobe ao soltar
    PressedThread,              // 4
    ReleasedThread,             // 5
    Repeat,                     // 6 repete enquanto pressionado
    StickyRepeat,               // 7 repete até apertar de novo
    StickyHold,                 // 8 segura até apertar de novo
    Both,                       // 9 ao pressionar e ao soltar
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Action {
    None,                       // "No Change (Don't intercept)": passa o evento original
    Inherit,                    // "Same As Default Profile"
    Disabled,
    Keys { keys: String, #[serde(default)] timing: KeyTiming },   // ex.: "ctrl+c"
    Chord(HashMap<Button, Action>), // enquanto este botão está preso, outro botão usa este mapa
    Hold(Button),               // "Button Held": espelha o botão (desce/sobe junto)
    Click(Button),              // clique completo (Left/Right/Middle/X1/X2)
    DoubleClick(Button),
    StickyHold(Button),         // "Sticky Left Button [Click-Drag]": 1º aperto segura, 2º solta
    Scroll { dx: i32, dy: i32 },// roda e tilt
    Slow { factor: f32, #[serde(default)] sticky: bool }, // reduz velocidade do cursor
    CycleSpeed(Vec<f32>),       // alterna entre fatores de velocidade
    Media(MediaKey),
    Window(WindowOp),
    Layer(u8),                  // 1..=5
    NextLayer,
    PrevLayer,
    Run(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum MediaKey { VolUp, VolDown, Mute, PlayPause, Next, Prev }
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum WindowOp { Minimize, Maximize, Close, AlwaysOnTop }

/// Primitivas que o backend executa.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Pass,                       // reemitir o evento original
    Btn(Button, bool),
    Tap(String), KeyDown(String), KeyUp(String),
    RepeatStart(String), RepeatStop,
    Media(MediaKey), Window(WindowOp),
    Scroll(i32, i32),
    Run(String),
}

/// Janela em foco. Linux: class=WM_CLASS/app_id; macOS: class=bundle id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowInfo { pub process: String, pub title: String, pub class: String }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Matcher {
    pub process: Option<String>,
    pub title: Option<String>, // substring, case-insensitive
    pub class: Option<String>,
}
impl Matcher {
    pub fn matches(&self, w: &WindowInfo) -> bool {
        let f = |p: &Option<String>, v: &str| p.as_ref().map_or(true, |p| v.to_lowercase().contains(&p.to_lowercase()));
        // matcher vazio nunca casa (evita capturar tudo por engano)
        (self.process.is_some() || self.title.is_some() || self.class.is_some())
            && f(&self.process, &w.process) && f(&self.title, &w.title) && f(&self.class, &w.class)
    }
}

/// layers[i] = mapa da camada i+1.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    #[serde(default)] pub matcher: Matcher,
    #[serde(default)] pub layers: Vec<HashMap<Button, Action>>,
}

/// Que janela escolhe o perfil. O XMBC original usa a janela sob o cursor; foco é o padrão aqui porque
/// nem todo compositor Wayland diz qual janela está sob o cursor (hoje: X11 e Hyprland; os outros caem em foco).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileBy { #[default] Focus, Cursor }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    pub default: Profile,
    #[serde(default)] pub profiles: Vec<Profile>,
    #[serde(default)] pub profile_by: ProfileBy,
}

impl Config {
    pub fn from_toml(s: &str) -> Result<Self, toml::de::Error> { toml::from_str(s) }
    /// Primeiro perfil que casa; senão o default.
    pub fn profile_for(&self, w: &WindowInfo) -> &Profile {
        self.profiles.iter().find(|p| p.matcher.matches(w)).unwrap_or(&self.default)
    }
}

pub struct Engine {
    pub cfg: Config,
    pub layer: u8,
    pub window: WindowInfo,
    latched: HashMap<Button, Action>, // ação escolhida no aperto; o soltar usa a mesma
    sticky: HashSet<Button>,          // botões com toggle ligado (StickyHold/StickyRepeat/Slow sticky...)
    slow: Option<f32>,
    cycle: f32,
    cycle_i: usize,
}

impl Engine {
    pub fn new(cfg: Config) -> Self {
        Self { cfg, layer: 1, window: WindowInfo::default(), latched: HashMap::new(), sticky: HashSet::new(), slow: None, cycle: 1.0, cycle_i: 0 }
    }
    pub fn set_window(&mut self, w: WindowInfo) { self.window = w; }
    /// Fator a aplicar no movimento do cursor.
    pub fn speed(&self) -> f32 { self.slow.unwrap_or(self.cycle) }

    fn lookup(&self, b: Button) -> Action {
        let at = |p: &Profile| p.layers.get(self.layer as usize - 1).and_then(|l| l.get(&b)).cloned();
        match at(self.cfg.profile_for(&self.window)) {
            Some(Action::Inherit) => at(&self.cfg.default).filter(|a| *a != Action::Inherit).unwrap_or(Action::None),
            Some(a) => a,
            None => Action::None,
        }
    }

    fn layer_count(&self) -> u8 { self.cfg.profile_for(&self.window).layers.len().clamp(1, 5) as u8 }

    /// Evento de botão (roda: chame down=true e depois down=false).
    pub fn handle(&mut self, b: Button, down: bool) -> Vec<Out> {
        if !down {
            return match self.latched.remove(&b) { Some(a) => self.release(&a, b), None => vec![Out::Pass] };
        }
        let chord = self.latched.values().find_map(|a| if let Action::Chord(m) = a { Some(m) } else { None });
        let a = match chord { Some(m) => m.get(&b).cloned().unwrap_or(Action::None), None => self.lookup(b) };
        let outs = self.press(&a, b);
        self.latched.insert(b, a);
        outs
    }

    fn toggle(&mut self, b: Button) -> bool { !self.sticky.remove(&b) && self.sticky.insert(b) }

    fn press(&mut self, a: &Action, b: Button) -> Vec<Out> {
        use Action::*;
        match a {
            None => vec![Out::Pass],
            Inherit | Disabled | Chord(_) => vec![],
            Click(t) => vec![Out::Btn(*t, true), Out::Btn(*t, false)],
            DoubleClick(t) => vec![Out::Btn(*t, true), Out::Btn(*t, false), Out::Btn(*t, true), Out::Btn(*t, false)],
            Hold(t) => vec![Out::Btn(*t, true)],
            StickyHold(t) => vec![Out::Btn(*t, self.toggle(b))],
            Scroll { dx, dy } => vec![Out::Scroll(*dx, *dy)],
            Media(m) => vec![Out::Media(*m)],
            Window(w) => vec![Out::Window(*w)],
            Run(c) => vec![Out::Run(c.clone())],
            Slow { factor, sticky } => {
                if !*sticky { self.slow = Some(*factor); } else { self.slow = if self.toggle(b) { Some(*factor) } else { Option::None }; }
                vec![]
            }
            CycleSpeed(v) => {
                if !v.is_empty() { self.cycle_i = (self.cycle_i + 1) % v.len(); self.cycle = v[self.cycle_i]; }
                vec![]
            }
            Layer(n) => { if (1..=5).contains(n) { self.layer = *n; } vec![] }
            NextLayer => { self.layer = self.layer % self.layer_count() + 1; vec![] }
            PrevLayer => { let n = self.layer_count(); self.layer = if self.layer <= 1 { n } else { self.layer - 1 }; vec![] }
            Keys { keys, timing } => {
                let k = keys.clone();
                match timing {
                    KeyTiming::Pressed | KeyTiming::PressedThread | KeyTiming::Both => vec![Out::Tap(k)],
                    KeyTiming::Released | KeyTiming::ReleasedThread => vec![],
                    KeyTiming::During => vec![Out::KeyDown(k)],
                    KeyTiming::Repeat => vec![Out::RepeatStart(k)],
                    KeyTiming::StickyRepeat => vec![if self.toggle(b) { Out::RepeatStart(k) } else { Out::RepeatStop }],
                    KeyTiming::StickyHold => if self.toggle(b) { vec![Out::KeyDown(k)] } else { vec![] }, // desliga ao SOLTAR (medido no XMBC)
                }
            }
        }
    }

    fn release(&mut self, a: &Action, b: Button) -> Vec<Out> {
        use Action::*;
        match a {
            None => vec![Out::Pass],
            Hold(t) => vec![Out::Btn(*t, false)],
            Slow { sticky: false, .. } => { self.slow = Option::None; vec![] }
            Keys { keys, timing } => match timing {
                KeyTiming::Released | KeyTiming::ReleasedThread | KeyTiming::Both => vec![Out::Tap(keys.clone())],
                KeyTiming::During => vec![Out::KeyUp(keys.clone())],
                KeyTiming::Repeat => vec![Out::RepeatStop],
                KeyTiming::StickyHold if !self.sticky.contains(&b) => vec![Out::KeyUp(keys.clone())], // acabou de desligar
                _ => vec![],
            },
            _ => vec![],
        }
    }
}

pub trait WindowWatcher { fn focused(&mut self) -> Option<WindowInfo>; }

#[cfg(test)]
mod tests {
    use super::*;
    use Button::*;
    const CFG: &str = r#"
[default]
name = "Default"
[[default.layers]]
X1 = "Disabled"
X2 = { Click = "Middle" }
[[profiles]]
name = "Firefox"
matcher = { process = "firefox" }
[[profiles.layers]]
X1 = { Keys = { keys = "alt+left" } }
X2 = "Inherit"
Middle = "NextLayer"
[[profiles.layers]]
X1 = { Click = "Right" }
Middle = "PrevLayer"
"#;
    fn w(p: &str) -> WindowInfo { WindowInfo { process: p.into(), ..Default::default() } }
    fn eng(toml: &str) -> Engine { Engine::new(Config::from_toml(toml).unwrap()) }
    fn press_release(e: &mut Engine, b: Button) -> (Vec<Out>, Vec<Out>) { (e.handle(b, true), e.handle(b, false)) }
    fn keys(k: &str, t: KeyTiming) -> Action { Action::Keys { keys: k.into(), timing: t } }
    /// Engine com um único mapeamento X1 na camada 1.
    fn one(a: Action) -> Engine {
        let mut c = Config::default();
        c.default.layers = vec![HashMap::from([(X1, a)])];
        Engine::new(c)
    }

    #[test]
    fn profiles_layers_inherit() {
        let mut e = eng(CFG);
        e.set_window(w("code"));
        assert_eq!(press_release(&mut e, X1).0, vec![]);
        e.set_window(w("Firefox"));
        assert_eq!(e.handle(X1, true), vec![Out::Tap("alt+left".into())]);
        e.handle(X1, false);
        // Inherit -> pega o mapeamento do Default
        assert_eq!(e.handle(X2, true), vec![Out::Btn(Middle, true), Out::Btn(Middle, false)]);
        e.handle(X2, false);
        assert_eq!(press_release(&mut e, Middle).0, vec![]);
        assert_eq!(e.layer, 2);
        assert_eq!(e.handle(X1, true), vec![Out::Btn(Right, true), Out::Btn(Right, false)]);
        e.handle(X1, false);
        press_release(&mut e, Middle); // PrevLayer
        assert_eq!(e.layer, 1);
        assert_eq!(press_release(&mut e, Left), (vec![Out::Pass], vec![Out::Pass]));
    }

    #[test]
    fn key_timings() {
        use KeyTiming::*;
        let t = |s: &str| Out::Tap(s.into());
        let cases = [
            (Pressed, vec![t("a")], vec![]), (Released, vec![], vec![t("a")]), (Both, vec![t("a")], vec![t("a")]),
            (During, vec![Out::KeyDown("a".into())], vec![Out::KeyUp("a".into())]),
            (Repeat, vec![Out::RepeatStart("a".into())], vec![Out::RepeatStop]),
        ];
        for (tm, down, up) in cases {
            assert_eq!(press_release(&mut one(keys("a", tm)), X1), (down, up), "{tm:?}");
        }
    }

    #[test]
    fn sticky_modes() {
        let mut e = one(keys("a", KeyTiming::StickyHold));
        assert_eq!(e.handle(X1, true), vec![Out::KeyDown("a".into())]);
        assert_eq!(e.handle(X1, false), vec![]);                          // soltar o 1º aperto não mexe
        assert_eq!(e.handle(X1, true), vec![]);                           // 2º aperto: ainda segurada
        assert_eq!(e.handle(X1, false), vec![Out::KeyUp("a".into())]);    // sobe ao soltar (comportamento medido no XMBC)
        let mut e = one(Action::StickyHold(Left)); // click-drag
        assert_eq!(e.handle(X1, true), vec![Out::Btn(Left, true)]); e.handle(X1, false);
        assert_eq!(e.handle(X1, true), vec![Out::Btn(Left, false)]);
        let mut e = one(keys("a", KeyTiming::StickyRepeat));
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStart("a".into())]); e.handle(X1, false);
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStop]);
    }

    #[test]
    fn hold_and_chord() {
        let mut e = one(Action::Hold(Left));
        assert_eq!(press_release(&mut e, X1), (vec![Out::Btn(Left, true)], vec![Out::Btn(Left, false)]));
        let chord = Action::Chord(HashMap::from([(Left, Action::Click(Right))]));
        let mut e = one(chord);
        assert_eq!(e.handle(X1, true), vec![]);
        assert_eq!(e.handle(Left, true), vec![Out::Btn(Right, true), Out::Btn(Right, false)]);
        e.handle(Left, false);
        assert_eq!(e.handle(Right, true), vec![Out::Pass]); // sem entrada no chord
        e.handle(Right, false);
        e.handle(X1, false);
        assert_eq!(e.handle(Left, true), vec![Out::Pass]); // chord acabou
    }

    #[test]
    fn speed() {
        let mut e = one(Action::Slow { factor: 0.5, sticky: false });
        assert_eq!(e.speed(), 1.0);
        e.handle(X1, true); assert_eq!(e.speed(), 0.5);
        e.handle(X1, false); assert_eq!(e.speed(), 1.0);
        let mut e = one(Action::Slow { factor: 0.25, sticky: true });
        press_release(&mut e, X1); assert_eq!(e.speed(), 0.25);
        press_release(&mut e, X1); assert_eq!(e.speed(), 1.0);
        let mut e = one(Action::CycleSpeed(vec![1.0, 0.5, 0.25]));
        press_release(&mut e, X1); assert_eq!(e.speed(), 0.5);
        press_release(&mut e, X1); press_release(&mut e, X1); assert_eq!(e.speed(), 1.0);
    }

    #[test]
    fn profile_by_parses() {
        assert_eq!(Config::from_toml("profile_by = \"cursor\"\n[default]\nname = \"D\"").unwrap().profile_by, ProfileBy::Cursor);
        assert_eq!(Config::from_toml("[default]\nname = \"D\"").unwrap().profile_by, ProfileBy::Focus); // padrão
        assert!(Config::from_toml("profile_by = \"mouse\"\n[default]\nname = \"D\"").is_err());
    }

    #[test]
    fn empty_matcher_never_matches() { assert!(!Matcher::default().matches(&w("x"))); }
}
