//! Plataforma-independente: perfis, camadas, ações e o motor com estado (chording, sticky, timing de teclas).
//! Backends (evdev/uinput no Linux, CGEventTap no macOS) chamam `Engine::handle` e traduzem `Out`.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub mod apps;
pub mod keyseq;
pub mod edit;
pub mod theme;
pub mod look;
pub mod live;
pub mod system;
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

/// Button Chording. Comportamento medido no XMBC 2.20.5 (docs/xmbc-observed-behaviour.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChordCfg {
    pub map: HashMap<Button, Action>,
    /// "Default (No Chord)": roda ao soltar o botão se nenhum chord foi usado. `None` = o clique original.
    pub default: Box<Action>,
    /// Com `true` o botão original é segurado até o chord se definir; com `false` o default roda ao pressionar.
    pub block: bool,
    /// Depois de N ms segurado, roda o default e o chord morre. 0 = desligado.
    pub unblock_after_ms: u32,
    /// Ao mover o mouse (deslocamento > `move_px`), roda o default e o chord morre.
    pub unblock_on_move: bool,
    /// "Mover" = deslocamento desde o aperto passar de N px em qualquer eixo (medido: limite 5 dispara em 6; 10 em 11).
    pub move_px: u32,
}
impl Default for ChordCfg {
    fn default() -> Self { Self { map: HashMap::new(), default: Box::new(Action::None), block: true, unblock_after_ms: 750, unblock_on_move: true, move_px: 5 } }
}

/// Uma ação do Button Held: depois de segurar `ms`. Em ordem crescente (o motor ordena). Passo desligado = não listar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeldStep { pub ms: u32, pub action: Action }
/// O que fazer ao mover o mouse antes da última ação começar: nada, a ação normal, ou já a última ação.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum HeldAbort { #[default] Off, Normal, Last }
/// Button Held (ações por tempo). Comportamento medido no XMBC 2.20.5 (docs/xmbc-observed-behaviour.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeldCfg {
    /// Soltou antes do 1º passo. `None` = o clique original.
    pub normal: Box<Action>,
    pub steps: Vec<HeldStep>,
    /// A última ação começa ao atingir o tempo e só termina ao soltar; com `false` termina logo depois de começar.
    pub wait_release: bool,
    pub abort: HeldAbort,
    /// Deslocamento desde o aperto que conta como "mover" (mesma regra do chord).
    pub abort_px: u32,
}
impl Default for HeldCfg {
    fn default() -> Self { Self { normal: Box::new(Action::None), steps: vec![], wait_release: true, abort: HeldAbort::Off, abort_px: 5 } }
}
/// O XMBC só considera um passo atingido ~10 ms depois do tempo configurado (medido: 500→510, 1000→1005..1010, 1500→~1510 ms).
pub const HELD_SLACK_MS: u64 = 10;
struct HeldState { cfg: HeldCfg, t0: u64, moved: (i32, i32), done: bool, running: Option<Action> }

/// Junta KeyDown+KeyUp da mesma tecla em Tap, para o backend segurar a tecla por TAP_MS.
fn merge_taps(o: Vec<Out>) -> Vec<Out> {
    let mut r: Vec<Out> = vec![];
    for x in o {
        if matches!((&x, r.last()), (Out::KeyUp(k), Some(Out::KeyDown(d))) if k == d) {
            r.pop();
            if let Out::KeyUp(k) = x { r.push(Out::Tap(k)); }
        } else { r.push(x); }
    }
    r
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Action {
    None,                       // "No Change (Don't intercept)": passa o evento original
    Inherit,                    // "Same As Default Profile"
    Disabled,
    /// `block` = "Block original mouse input" do XMBC (padrão: ligado). Desligado, o botão original passa JUNTO com as teclas (Left -> C dispara Left e C).
    Keys { keys: String, #[serde(default)] timing: KeyTiming, #[serde(default = "yes", skip_serializing_if = "is_true")] block: bool },   // ex.: "{CTRL}A" ou "ctrl+c"
    Chord(ChordCfg),            // enquanto este botão está preso, outro botão usa `map`
    Held(HeldCfg),              // "Button Held": ação diferente conforme quanto tempo o botão ficou preso
    Click(Button),              // "Left Click" etc.: ESPELHA o botão (desce ao pressionar, sobe ao soltar), como o XMBC
    DoubleClick(Button),        // dois cliques completos ao pressionar; nada ao soltar
    DoubleClickDrag(Button),    // desce, sobe, desce ao pressionar; sobe ao soltar
    StickyHold(Button),         // "Sticky Left Button [Click-Drag]": liga ao pressionar, desliga ao SOLTAR o aperto seguinte
    Scroll { dx: i32, dy: i32 },// roda e tilt; repete a cada SCROLL_REPEAT_MS enquanto preso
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
    ScrollRepeat(i32, i32),     // repete a rolagem até RepeatStop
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
    /// Perfil desligado não casa com nenhuma janela (o Default não pode ser desligado).
    #[serde(default, skip_serializing_if = "is_false")] pub disabled: bool,
    /// Nome e "pular no Próxima/Anterior" de cada camada (índice = camada-1; ausente = padrão).
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub layer_meta: Vec<LayerMeta>,
    /// Aba Scrolling do XMBC. Cada perfil tem a sua, sem herdar do Default (não medido no XMBC).
    #[serde(default, skip_serializing_if = "is_default")] pub scroll: Scroll,
    /// Aba Options do XMBC (só o que um daemon evdev consegue fazer).
    #[serde(default, skip_serializing_if = "is_default")] pub opts: Opts,
}
fn is_false(b: &bool) -> bool { !*b }
fn is_default<T: Default + PartialEq>(v: &T) -> bool { *v == T::default() }

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerMeta { pub name: String, pub skip_cycle: bool }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scroll {
    pub invert: bool,
    pub invert_h: bool,
    /// Linhas por giro da roda; 3 = o do sistema (1:1). Só vale para a roda que passa sem mapeamento.
    pub lines: u32,
}
impl Default for Scroll { fn default() -> Self { Self { invert: false, invert_h: false, lines: 3 } } }
impl Scroll {
    /// Valor de roda a emitir para um evento que passa sem mapeamento: inverte e escala. `acc` guarda o resto em terços
    /// (3 -> 1 linha dá 1/3 por giro; inteiro para o resto ser exato), e vale para eventos de giro inteiro e hi-res.
    pub fn pass(&self, horizontal: bool, v: i32, acc: &mut i32) -> i32 {
        let sign = if if horizontal { self.invert_h } else { self.invert } { -1 } else { 1 };
        let x = v * sign * self.lines.clamp(1, 100) as i32 + *acc;
        *acc = x % 3;
        x / 3
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    /// 1..=20, 10 = velocidade do sistema (multiplica o movimento; linear, não a curva do Windows).
    #[serde(skip_serializing_if = "Option::is_none")] pub mouse_speed: Option<u8>,
    /// Ignora a roda mapeada que repetir antes de N ms (vertical / horizontal).
    #[serde(skip_serializing_if = "Option::is_none")] pub ignore_v_ms: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub ignore_h_ms: Option<u32>,
    /// Troca esquerdo e direito enquanto o perfil estiver ativo.
    pub swap_buttons: bool,
    /// Comando (`sh -c`) rodado quando o perfil passa a valer.
    #[serde(skip_serializing_if = "Option::is_none")] pub run_command: Option<String>,
    /// Debounce: ignora um botão físico apertado de novo em menos de N ms desde o último aperto aceito (e o soltar desse aperto ignorado).
    #[serde(skip_serializing_if = "Option::is_none")] pub debounce_ms: Option<u32>,
}
impl Opts {
    /// Curva do Windows (SPI_SETMOUSESPEED 1..20, sem "aprimorar precisão"), medida em exp_curve.py: o XMBC só liga esse valor.
    /// 1=1/32, 2=1/16, 3=1/8, 4..10=(v-2)/8 (10 = 1,0), depois +0,25 por passo (20 = 3,5).
    pub fn speed_factor(&self) -> f32 {
        match self.mouse_speed.map_or(10, |v| v.clamp(1, 20)) {
            1 => 1.0 / 32.0, 2 => 1.0 / 16.0, 3 => 0.125,
            v @ 4..=10 => (v - 2) as f32 / 8.0,
            v => 1.0 + (v - 10) as f32 * 0.25,
        }
    }
    pub fn ignore_ms(&self, horizontal: bool) -> Option<u32> { if horizontal { self.ignore_h_ms } else { self.ignore_v_ms } }
}

/// Que janela escolhe o perfil. O XMBC original usa a janela sob o cursor; foco é o padrão aqui porque
/// nem todo compositor Wayland diz qual janela está sob o cursor (hoje: X11 e Hyprland; os outros caem em foco).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileBy { #[default] Focus, Cursor }

/// Renomeado de xmbc: se só existe a pasta antiga (`~/.config/xmbc`), ela vira `~/.config/exoinput` (config, tema e ui.toml vão juntos).
/// Chamada no começo do daemon, da GUI e da TUI. Se as duas existem, não mexe em nada.
pub fn migrate_old_config() {
    let Some(h) = std::env::var_os("HOME") else { return };
    let (old, new) = (std::path::Path::new(&h).join(".config/xmbc"), std::path::Path::new(&h).join(".config/exoinput"));
    if old.is_dir() && !new.exists() && std::fs::rename(&old, &new).is_ok() { eprintln!("config movida: {} -> {}", old.display(), new.display()); }
}

fn yes() -> bool { true }
fn is_true(b: &bool) -> bool { *b }

/// Scroll Lock ligado: `All` = o XMBC não mexe em nada (padrão do XMBC); `Disabled` = só os botões "Disabled" voltam a funcionar; `Off` = a tecla não faz nada.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScrollLock { #[default] All, Disabled, Off }
impl ScrollLock { fn is_default(&self) -> bool { *self == Self::All } }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    pub default: Profile,
    #[serde(default)] pub profiles: Vec<Profile>,
    #[serde(default)] pub profile_by: ProfileBy,
    #[serde(default, skip_serializing_if = "ScrollLock::is_default")] pub scroll_lock: ScrollLock,
    /// Interruptor geral de "Block original mouse input": ligado = NENHUM mapeamento de teclas bloqueia o botão original (vale por cima da caixa de cada um).
    /// Invertido de propósito: `Config::default()` (false) continua bloqueando, como o XMBC.
    #[serde(default, skip_serializing_if = "is_false")] pub pass_original: bool,
}

impl Config {
    pub fn from_toml(s: &str) -> Result<Self, toml::de::Error> { toml::from_str(s) }
    /// Primeiro perfil que casa; senão o default.
    pub fn profile_for(&self, w: &WindowInfo) -> &Profile {
        self.profiles.iter().find(|p| !p.disabled && p.matcher.matches(w)).unwrap_or(&self.default)
    }
}

struct ChordState { b: Button, cfg: ChordCfg, t0: u64, moved: (i32, i32), used: bool, fired: bool }

pub struct Engine {
    pub cfg: Config,
    pub layer: u8,
    pub window: WindowInfo,
    /// Scroll Lock ligado (o daemon avisa; o efeito depende de `cfg.scroll_lock`)
    pub locked: bool,
    latched: HashMap<Button, Action>, // ação escolhida no aperto; o soltar usa a mesma
    sticky: HashSet<Button>,          // botões com toggle ligado (StickyHold/StickyRepeat/Slow sticky...)
    slow: Option<f32>,
    cycle: f32,
    cycle_i: usize,
    chord: Option<ChordState>,
    held: HashMap<Button, HeldState>,
    now: u64,                         // ms, atualizado por `tick`
    repeat_owner: Option<Button>,     // dono do slot de repeat (Keys Repeat / Scroll / StickyRepeat)
    last_down: HashMap<Button, u64>,  // último aperto aceito (para debounce)
    debounced: HashSet<Button>,       // apertos ignorados pelo debounce; o soltar deles também é engolido
}

impl Engine {
    pub fn new(cfg: Config) -> Self {
        Self { cfg, layer: 1, window: WindowInfo::default(), locked: false, latched: HashMap::new(), sticky: HashSet::new(), slow: None, cycle: 1.0, cycle_i: 0, chord: None, held: HashMap::new(), now: 0, repeat_owner: None, last_down: HashMap::new(), debounced: HashSet::new() }
    }
    pub fn set_window(&mut self, w: WindowInfo) {
        let n = self.cfg.profile_for(&w).layers.len().clamp(1, 5) as u8;
        self.window = w;
        self.layer = self.layer.min(n); // perfil novo pode ter menos camadas que a camada atual (se não, os mapeamentos somem)
    }
    pub fn set_config(&mut self, cfg: Config) { self.cfg = cfg; let n = self.layer_count(); self.layer = self.layer.min(n); }
    /// Nome do perfil que vale agora (para a UI mostrar).
    pub fn profile_name(&self) -> &str { &self.cfg.profile_for(&self.window).name }
    /// O que o botão faria agora (com `Inherit` resolvido); só para exibir.
    pub fn action_for(&self, b: Button) -> Action { self.lookup(b) }
    /// Fator a aplicar no movimento do cursor.
    pub fn speed(&self) -> f32 { self.slow.unwrap_or(self.cycle) * self.profile().opts.speed_factor() }

    /// Perfil que vale agora (para o daemon ler scroll/opções).
    pub fn profile(&self) -> &Profile { self.cfg.profile_for(&self.window) }

    /// Relógio em ms. O backend chama a cada ~20 ms e antes de cada botão; dispara chord "soltar após N ms" e a última ação do Held.
    pub fn tick(&mut self, now: u64) -> Vec<Out> {
        self.now = now;
        let mut o = match &self.chord {
            Some(c) if c.cfg.block && !c.fired && !c.used && c.cfg.unblock_after_ms > 0 && now.saturating_sub(c.t0) >= c.cfg.unblock_after_ms as u64 => self.fire_chord_default(),
            _ => vec![],
        };
        let due: Vec<Button> = self.held.iter().filter(|(_, h)| !h.done && h.cfg.steps.last().is_some_and(|s| now.saturating_sub(h.t0) >= s.ms as u64 + HELD_SLACK_MS)).map(|(b, _)| *b).collect();
        for b in due {
            let h = self.held.get_mut(&b).unwrap();
            h.done = true;
            let (a, wait) = (h.cfg.steps.last().unwrap().action.clone(), h.cfg.wait_release);
            if wait { h.running = Some(a.clone()); o.extend(self.start(&a, b)); } else { o.extend(self.tap(&a, b)); }
        }
        o
    }
    /// Movimento do mouse em contagens (dx,dy). O XMBC compara o deslocamento desde o aperto (não o caminho) com o limite, eixo a eixo.
    /// shortcut: conto as contagens brutas do dispositivo; o XMBC usa pixels do cursor (com aceleração). Igual com aceleração desligada.
    pub fn moved(&mut self, dx: i32, dy: i32) -> Vec<Out> {
        let far = |m: &mut (i32, i32), px: u32| { m.0 += dx; m.1 += dy; m.0.unsigned_abs() > px || m.1.unsigned_abs() > px };
        let mut o = vec![];
        if let Some(c) = &mut self.chord {
            if c.cfg.block && !c.fired && !c.used && c.cfg.unblock_on_move && far(&mut c.moved, c.cfg.move_px) { o = self.fire_chord_default(); }
        }
        let bs: Vec<Button> = self.held.iter().filter(|(_, h)| !h.done && h.cfg.abort != HeldAbort::Off).map(|(b, _)| *b).collect();
        for b in bs {
            let h = self.held.get_mut(&b).unwrap();
            if !far(&mut h.moved, h.cfg.abort_px) { continue; }
            h.done = true;
            let a = match (h.cfg.abort, h.cfg.steps.last()) { (HeldAbort::Last, Some(s)) => s.action.clone(), _ => (*h.cfg.normal).clone() };
            h.running = Some(a.clone());
            o.extend(self.start(&a, b));
        }
        o
    }
    /// Começa a ação; `None` = o próprio botão desce.
    fn start(&mut self, a: &Action, b: Button) -> Vec<Out> { if *a == Action::None { vec![Out::Btn(b, true)] } else { self.press(a, b) } }
    fn stop(&mut self, a: &Action, b: Button) -> Vec<Out> { if *a == Action::None { vec![Out::Btn(b, false)] } else { self.release(a, b) } }
    fn tap(&mut self, a: &Action, b: Button) -> Vec<Out> { let mut o = self.start(a, b); o.extend(self.stop(a, b)); merge_taps(o) }
    fn end_held(&mut self, b: Button, h: HeldState) -> Vec<Out> {
        if let Some(a) = &h.running { return self.stop(a, b); }
        if h.done { return vec![]; } // a última ação já rodou inteira
        let el = self.now.saturating_sub(h.t0);
        let a = h.cfg.steps.iter().rev().find(|s| s.ms as u64 + HELD_SLACK_MS <= el).map(|s| s.action.clone()).unwrap_or_else(|| (*h.cfg.normal).clone());
        self.tap(&a, b)
    }
    /// Roda o default do chord agora (pressionar) e marca como disparado; o soltar do botão libera.
    fn fire_chord_default(&mut self) -> Vec<Out> {
        let Some(c) = &mut self.chord else { return vec![] };
        c.fired = true;
        let (b, d) = (c.b, (*c.cfg.default).clone());
        if d == Action::None { vec![Out::Btn(b, true)] } else { self.press(&d, b) }
    }
    fn end_chord(&mut self) -> Vec<Out> {
        let Some(c) = self.chord.take() else { return vec![] };
        let d = *c.cfg.default;
        match (c.fired, c.used, d == Action::None) {
            (true, _, true) => vec![Out::Btn(c.b, false)],
            (true, _, false) => self.release(&d, c.b),
            (false, true, _) => vec![],
            (false, false, true) => vec![Out::Btn(c.b, true), Out::Btn(c.b, false)], // "sem mudança": o clique original, agora completo
            (false, false, false) => { let mut o = self.press(&d, c.b); o.extend(self.release(&d, c.b)); o }
        }
    }

    /// O XMBC está pausado pelo Scroll Lock: o daemon repassa tudo sem mexer.
    pub fn bypass(&self) -> bool { self.locked && self.cfg.scroll_lock == ScrollLock::All }

    /// Liga/desliga o Scroll Lock. Ao mudar, solta tudo que estava preso (botão segurado, tecla During, sticky, repeat, chord): senão fica preso para sempre.
    pub fn set_lock(&mut self, on: bool) -> Vec<Out> {
        if self.locked == on { return vec![]; }
        self.locked = on;
        self.debounced.clear();
        if self.cfg.scroll_lock == ScrollLock::Off { return vec![]; }
        self.repeat_owner = Option::None; // o RepeatStop já vai no fim; soltar o repetidor depois não manda outro
        let mut o = vec![];
        let held: Vec<Button> = self.latched.keys().copied().collect();
        for b in held { o.extend(self.release_locked(b)); }
        let st: Vec<Button> = self.sticky.drain().collect();
        for b in st { let a = self.lookup(b); o.extend(self.release(&a, b)); } // sticky vazio => "acabou de desligar": solta a tecla/botão
        self.slow = Option::None;
        o.push(Out::RepeatStop);
        o
    }

    /// Solta o que estava preso ao ligar o Scroll Lock sem disparar o "soltar" do Held/Chord (senão viraria um clique normal).
    fn release_locked(&mut self, b: Button) -> Vec<Out> {
        if let Some(h) = self.held.remove(&b) {
            self.latched.remove(&b);
            return match h.running { Some(a) => self.stop(&a, b), None => vec![] };
        }
        if self.chord.as_ref().is_some_and(|c| c.b == b) {
            let c = self.chord.take().unwrap();
            self.latched.remove(&b);
            let d = *c.cfg.default;
            return match (c.fired, d == Action::None) {
                (true, true) => vec![Out::Btn(c.b, false)],
                (true, false) => self.release(&d, c.b),
                _ => vec![],
            };
        }
        match self.latched.remove(&b) { Some(a) => self.release(&a, b), None => vec![] }
    }

    fn lookup(&self, b: Button) -> Action {
        let at = |p: &Profile| p.layers.get(self.layer as usize - 1).and_then(|l| l.get(&b)).cloned();
        let a = match at(self.cfg.profile_for(&self.window)) {
            Some(Action::Inherit) => at(&self.cfg.default).filter(|a| *a != Action::Inherit).unwrap_or(Action::None),
            Some(a) => a,
            None => Action::None,
        };
        // Scroll Lock no modo "só os desativados": o botão desativado volta a funcionar
        if a == Action::Disabled && self.locked && self.cfg.scroll_lock == ScrollLock::Disabled { Action::None } else { a }
    }

    /// Próxima/anterior camada pulando as marcadas com `skip_cycle`; se todas estiverem marcadas, não sai do lugar.
    fn step_layer(&self, fwd: bool) -> u8 {
        let (n, p) = (self.layer_count(), self.profile());
        let mut l = self.layer;
        for _ in 0..n {
            l = if fwd { l % n + 1 } else if l <= 1 { n } else { l - 1 };
            if !p.layer_meta.get(l as usize - 1).is_some_and(|m| m.skip_cycle) { return l; }
        }
        self.layer
    }

    fn layer_count(&self) -> u8 { self.cfg.profile_for(&self.window).layers.len().clamp(1, 5) as u8 }

    /// Evento de botão (roda: chame down=true e depois down=false).
    pub fn handle(&mut self, b: Button, down: bool) -> Vec<Out> {
        if !down {
            if self.debounced.remove(&b) { return vec![]; } // o aperto foi descartado pelo debounce: o soltar também some
            if let Some(h) = self.held.remove(&b) { self.latched.remove(&b); return self.end_held(b, h); }
            if self.chord.as_ref().is_some_and(|c| c.b == b) { self.latched.remove(&b); return self.end_chord(); }
            return match self.latched.remove(&b) { Some(a) => self.release(&a, b), None => vec![Out::Pass] };
        }
        // down repetido sem soltar (bounce): o botão já está preso (latched/held/chord); ignorar
        if self.latched.contains_key(&b) || self.debounced.contains(&b) { return vec![]; }
        // debounce (só botões físicos; roda não): aperto do mesmo botão em menos de debounce_ms do último aceito é ignorado junto com o soltar
        if matches!(b, Button::Left | Button::Right | Button::Middle | Button::X1 | Button::X2) {
            if let Some(ms) = self.profile().opts.debounce_ms.filter(|m| *m > 0) {
                if let Some(&prev) = self.last_down.get(&b) {
                    if self.now.saturating_sub(prev) < ms as u64 { self.debounced.insert(b); return vec![]; }
                }
            }
            self.last_down.insert(b, self.now);
        }
        // outro botão apertado com um repeat ativo: para o repeat antes de processar o botão (#816/#822)
        let stop = if let Some(o) = self.repeat_owner.filter(|o| *o != b) {
            self.repeat_owner = Option::None;
            self.sticky.remove(&o); // Sticky Repeat cancelado por outro botão solta o toggle (o próximo aperto liga de novo)
            vec![Out::RepeatStop]
        } else { vec![] };
        let outs = self.handle_down(b);
        if stop.is_empty() { outs } else { stop.into_iter().chain(outs).collect() }
    }

    fn handle_down(&mut self, b: Button) -> Vec<Out> {
        // outro botão enquanto um chord está aberto: usa o mapa do chord (some se o default já disparou por tempo/movimento)
        if let Some(c) = &mut self.chord {
            if c.b != b && (!c.cfg.block || !c.fired) {
                let a = c.cfg.map.get(&b).cloned().unwrap_or(Action::None);
                c.used |= a != Action::None;
                let outs = self.press(&a, b);
                self.latched.insert(b, a);
                return outs;
            }
        }
        let a = self.lookup(b);
        if let Action::Held(cfg) = &a {
            let mut cfg = cfg.clone();
            cfg.steps.sort_by_key(|s| s.ms);
            self.held.insert(b, HeldState { cfg, t0: self.now, moved: (0, 0), done: false, running: None });
            self.latched.insert(b, a);
            return vec![];
        }
        if let Action::Chord(cfg) = &a {
            let block = cfg.block;
            self.chord = Some(ChordState { b, cfg: cfg.clone(), t0: self.now, moved: (0, 0), used: false, fired: false });
            self.latched.insert(b, a);
            return if block { vec![] } else { self.fire_chord_default() };
        }
        let outs = self.press(&a, b);
        self.latched.insert(b, a);
        outs
    }

    fn toggle(&mut self, b: Button) -> bool { !self.sticky.remove(&b) && self.sticky.insert(b) }

    fn press(&mut self, a: &Action, b: Button) -> Vec<Out> {
        use Action::*;
        match a {
            None => vec![Out::Pass],
            Inherit | Disabled | Chord(_) | Held(_) => vec![],
            Click(t) => vec![Out::Btn(*t, true)],
            DoubleClick(t) => vec![Out::Btn(*t, true), Out::Btn(*t, false), Out::Btn(*t, true), Out::Btn(*t, false)],
            DoubleClickDrag(t) => vec![Out::Btn(*t, true), Out::Btn(*t, false), Out::Btn(*t, true)],
            StickyHold(t) => if self.toggle(b) { vec![Out::Btn(*t, true)] } else { vec![] }, // desliga ao SOLTAR (medido no XMBC)
            // shortcut: usa o mesmo slot de repeat das teclas; soltar um botão com Scroll para qualquer repeat. Tilt repete? não medido.
            Scroll { dx, dy } => { self.repeat_owner = Some(b); vec![Out::Scroll(*dx, *dy), Out::ScrollRepeat(*dx, *dy)] },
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
            Layer(n) => { if (1..=self.layer_count()).contains(n) { self.layer = *n; } vec![] }
            NextLayer => { self.layer = self.step_layer(true); vec![] }
            PrevLayer => { self.layer = self.step_layer(false); vec![] }
            Keys { keys, timing, block } => {
                let k = keys.clone();
                let mut o = match timing {
                    KeyTiming::Pressed | KeyTiming::PressedThread | KeyTiming::Both => vec![Out::Tap(k)],
                    KeyTiming::Released | KeyTiming::ReleasedThread => vec![],
                    KeyTiming::During => vec![Out::KeyDown(k)],
                    KeyTiming::Repeat => { self.repeat_owner = Some(b); vec![Out::RepeatStart(k)] }
                    KeyTiming::StickyRepeat => if self.toggle(b) { self.repeat_owner = Some(b); vec![Out::RepeatStart(k)] } else if self.repeat_owner == Some(b) { self.repeat_owner = Option::None; vec![Out::RepeatStop] } else { vec![] },
                    KeyTiming::StickyHold => if self.toggle(b) { vec![Out::KeyDown(k)] } else { vec![] }, // desliga ao SOLTAR (medido no XMBC)
                };
                if !*block || self.cfg.pass_original { o.insert(0, Out::Pass); } // o botão original chega primeiro; as teclas saem em seguida (o XMBC as manda numa thread à parte)
                o
            }
        }
    }

    fn release(&mut self, a: &Action, b: Button) -> Vec<Out> {
        use Action::*;
        match a {
            None => vec![Out::Pass],
            Click(t) | DoubleClickDrag(t) => vec![Out::Btn(*t, false)],
            StickyHold(t) if !self.sticky.contains(&b) => vec![Out::Btn(*t, false)], // acabou de desligar
            Scroll { .. } => if self.repeat_owner == Some(b) { self.repeat_owner = Option::None; vec![Out::RepeatStop] } else { vec![] },
            Slow { sticky: false, .. } => { self.slow = Option::None; vec![] }
            Keys { keys, timing, block } => {
                let mut o = match timing {
                    KeyTiming::Released | KeyTiming::ReleasedThread | KeyTiming::Both => vec![Out::Tap(keys.clone())],
                    KeyTiming::During => vec![Out::KeyUp(keys.clone())],
                    KeyTiming::Repeat => if self.repeat_owner == Some(b) { self.repeat_owner = Option::None; vec![Out::RepeatStop] } else { vec![] },
                    KeyTiming::StickyHold if !self.sticky.contains(&b) => vec![Out::KeyUp(keys.clone())], // acabou de desligar
                    _ => vec![],
                };
                if !*block || self.cfg.pass_original { o.insert(0, Out::Pass); }
                o
            }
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

    #[test]
    fn scroll_pass_inverts_scales_and_keeps_an_exact_remainder() {
        let mut a = 0;
        let s = Scroll::default();
        assert_eq!((s.pass(false, 1, &mut a), s.pass(false, -2, &mut a)), (1, -2)); // padrão = não mexe
        let s = Scroll { invert: true, lines: 1, ..Default::default() };           // 1 linha = 1/3 do normal, invertido
        let sum: i32 = (0..12).map(|_| s.pass(false, 1, &mut a)).sum();
        assert_eq!((sum, a), (-4, 0));                                              // 12 giros = 4 linhas, sem perder resto
        assert_eq!(Scroll { lines: 6, ..Default::default() }.pass(false, 1, &mut 0), 2);
        let h = Scroll { invert_h: true, ..Default::default() };
        assert_eq!((h.pass(true, 1, &mut 0), h.pass(false, 1, &mut 0)), (-1, 1));   // horizontal e vertical são independentes
        assert_eq!(Scroll { lines: 0, ..Default::default() }.pass(false, 3, &mut 0), 1); // 0 linhas vira 1 (nunca "morre" a roda)
    }

    #[test]
    fn scroll_and_opts_stay_out_of_the_toml_until_used() {
        let mut c = Config::default();
        let t = toml::to_string(&c).unwrap();
        assert!(!t.contains("scroll") && !t.contains("opts") && !t.contains("layer_meta"), "{t}");
        c.default.scroll.invert = true;
        c.default.opts = Opts { mouse_speed: Some(5), ignore_v_ms: Some(200), swap_buttons: true, run_command: Some("notify-send oi".into()), ..Default::default() };
        c.default.layer_meta = vec![LayerMeta { name: "jogo".into(), skip_cycle: true }];
        let back = Config::from_toml(&toml::to_string(&c).unwrap()).unwrap();
        assert_eq!((back.default.scroll.clone(), back.default.opts.clone(), back.default.layer_meta.clone()), (c.default.scroll.clone(), c.default.opts.clone(), c.default.layer_meta.clone()));
        // config antiga (sem as chaves novas) carrega com os padrões, e uma chave parcial não zera as linhas
        let old = Config::from_toml("[default]\nname = \"d\"\n[default.scroll]\ninvert = true\n").unwrap();
        assert_eq!((old.default.scroll.lines, old.default.opts.clone()), (3, Opts::default()));
    }

    #[test]
    fn mouse_speed_option_scales_the_cursor() {
        let mut c = Config::default();
        c.default.opts.mouse_speed = Some(5);
        let mut e = Engine::new(c);
        assert_eq!(e.speed(), 0.375);                                               // medido no Windows: 5 -> 0,375
        e.cfg.default.opts.mouse_speed = Some(40);                                  // fora da faixa: trava em 20 (3,5x)
        assert_eq!(e.speed(), 3.5);
        assert_eq!(Opts::default().speed_factor(), 1.0);
        // a tabela inteira, igual a curve_out.txt (andou/enviado com 200 px)
        let m = [0.03125, 0.0625, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 2.75, 3.0, 3.25, 3.5];
        for (i, f) in m.iter().enumerate() { assert_eq!(Opts { mouse_speed: Some(i as u8 + 1), ..Default::default() }.speed_factor(), *f, "velocidade {}", i + 1); }
    }

    #[test]
    fn next_prev_layer_skip_marked_layers() {
        let mut c = Config::default();
        c.default.layers = vec![Default::default(); 4];
        for l in [0, 2, 3] { c.default.layers[l].insert(X1, Action::NextLayer); }
        c.default.layers[2].insert(X2, Action::PrevLayer);
        c.default.layer_meta = vec![LayerMeta::default(), LayerMeta { skip_cycle: true, ..Default::default() }];
        let mut e = Engine::new(c);
        press_release(&mut e, X1); assert_eq!(e.layer, 3);                           // 1 -> (2 pulada) -> 3
        press_release(&mut e, X2); assert_eq!(e.layer, 1);                           // 3 -> (2 pulada) -> 1
        e.layer = 4; press_release(&mut e, X1); assert_eq!(e.layer, 1);              // volta ao início
        e.cfg.default.layer_meta = (0..4).map(|_| LayerMeta { skip_cycle: true, ..Default::default() }).collect();
        e.layer = 1; press_release(&mut e, X1); assert_eq!(e.layer, 1);              // todas puladas: fica onde está
    }
    fn keys(k: &str, t: KeyTiming) -> Action { Action::Keys { keys: k.into(), timing: t, block: true } }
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
        assert_eq!(e.handle(X2, true), vec![Out::Btn(Middle, true)]);
        assert_eq!(e.handle(X2, false), vec![Out::Btn(Middle, false)]);
        assert_eq!(press_release(&mut e, Middle).0, vec![]);
        assert_eq!(e.layer, 2);
        assert_eq!(e.handle(X1, true), vec![Out::Btn(Right, true)]);
        assert_eq!(e.handle(X1, false), vec![Out::Btn(Right, false)]);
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
        assert_eq!(e.handle(X1, true), vec![]);                           // 2º aperto: ainda segurada
        assert_eq!(e.handle(X1, false), vec![Out::Btn(Left, false)]);     // desliga ao soltar
        let mut e = one(keys("a", KeyTiming::StickyRepeat));
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStart("a".into())]); e.handle(X1, false);
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStop]);
    }

    #[test]
    fn hold_and_chord() {
        let mut e = one(Action::Click(Left));        // espelha o botão: arrastar funciona
        assert_eq!(press_release(&mut e, X1), (vec![Out::Btn(Left, true)], vec![Out::Btn(Left, false)]));
        let mut e = one(Action::Chord(chord(|_| {})));
        assert_eq!(e.handle(X1, true), vec![]);
        assert_eq!(e.handle(Left, true), vec![Out::Btn(Right, true)]);
        assert_eq!(e.handle(Left, false), vec![Out::Btn(Right, false)]);
        assert_eq!(e.handle(Right, true), vec![Out::Pass]); // sem entrada no chord
        e.handle(Right, false);
        assert_eq!(e.handle(X1, false), vec![]);            // chord usado: soltar não roda o default
        assert_eq!(e.handle(Left, true), vec![Out::Pass]);  // chord acabou
    }

    /// Chord com X1 como botão, Left -> clique direito, default = tecla b (Pressed). `f` ajusta as opções.
    fn chord(f: impl FnOnce(&mut ChordCfg)) -> ChordCfg {
        let mut c = ChordCfg { map: HashMap::from([(Left, Action::Click(Right))]), default: Box::new(keys("b", KeyTiming::Pressed)), ..Default::default() };
        f(&mut c); c
    }
    fn tap_b() -> Vec<Out> { vec![Out::Tap("b".into())] }

    #[test]
    fn chord_default_fires_on_release_and_never_with_chord() {
        let mut e = one(Action::Chord(chord(|_| {})));
        assert_eq!(e.handle(X1, true), vec![]);                  // original segurado
        assert_eq!(e.handle(X1, false), tap_b());                // sozinho: default ao soltar
        e.handle(X1, true); e.handle(Left, true); e.handle(Left, false);
        assert_eq!(e.handle(X1, false), vec![]);                 // usou o chord: nada ao soltar
    }

    #[test]
    fn chord_unblock_after_delay_kills_chord() {
        let mut e = one(Action::Chord(chord(|_| {})));
        e.tick(1000); e.handle(X1, true);
        assert_eq!(e.tick(1749), vec![]);
        assert_eq!(e.tick(1750), tap_b());                       // 750 ms: default dispara
        assert_eq!(e.tick(2400), vec![]);                        // só uma vez
        assert_eq!(e.handle(Left, true), vec![Out::Pass]);       // chord morreu: botão age normal
        e.handle(Left, false);
        assert_eq!(e.handle(X1, false), vec![]);                 // soltar não repete o default
    }

    #[test]
    fn chord_unblock_on_move() {
        let mut e = one(Action::Chord(chord(|_| {})));
        e.handle(X1, true);
        assert_eq!(e.moved(5, 0), vec![]);                       // 5 px: ainda não (medido: dispara em 6)
        assert_eq!(e.moved(1, 0), tap_b());
        assert_eq!(e.handle(Left, true), vec![Out::Pass]);
    }

    #[test]
    fn move_is_displacement_per_axis_not_path() {                // medido no XMBC (exp_move2.py)
        let mut e = one(Action::Chord(chord(|_| {})));
        e.handle(X1, true);
        for _ in 0..20 { assert_eq!(e.moved(3, 0), vec![]); assert_eq!(e.moved(-3, 0), vec![]); }   // vai-e-volta: caminho enorme, deslocamento 0
        assert_eq!(e.moved(5, 5), vec![]);                       // diagonal (5,5): eixos não se somam
        assert_eq!(e.moved(0, 1), tap_b());                      // y chegou a 6
        let mut e = one(Action::Chord(chord(|c| c.move_px = 10)));
        e.handle(X1, true);
        assert_eq!(e.moved(-10, 0), vec![]);
        assert_eq!(e.moved(-1, 0), tap_b());                     // negativo também; limite configurável
    }

    #[test]
    fn chord_without_block_fires_default_on_press_and_chord_stays() {
        let mut e = one(Action::Chord(chord(|c| c.block = false)));
        assert_eq!(e.handle(X1, true), tap_b());
        assert_eq!(e.moved(50, 0), vec![]);                         // mover não mata o chord neste modo
        assert_eq!(e.tick(5000), vec![]);
        assert_eq!(e.handle(Left, true), vec![Out::Btn(Right, true)]);
        assert_eq!(e.handle(Left, false), vec![Out::Btn(Right, false)]);
        assert_eq!(e.handle(X1, false), vec![]);
    }

    #[test]
    fn chord_options_off_wait_for_release() {
        let mut e = one(Action::Chord(chord(|c| { c.unblock_after_ms = 0; c.unblock_on_move = false; })));
        e.handle(X1, true);
        assert_eq!(e.tick(60_000), vec![]);
        assert_eq!(e.moved(500, 0), vec![]);
        assert_eq!(e.handle(X1, false), tap_b());                // default só ao soltar, mesmo depois de muito tempo
    }

    #[test]
    fn chord_default_none_replays_the_original_click() {
        let mut e = one(Action::Chord(ChordCfg::default()));
        assert_eq!(e.handle(X1, true), vec![]);
        assert_eq!(e.handle(X1, false), vec![Out::Btn(X1, true), Out::Btn(X1, false)]);
    }

    #[test]
    fn chord_toml() {
        let c = Config::from_toml("[default]\nname=\"D\"\n[[default.layers]]\nX1 = { Chord = { block = false, default = { Keys = { keys = \"b\" } } } }\n").unwrap();
        let Action::Chord(c) = &c.default.layers[0][&X1] else { panic!() };
        assert!(!c.block && c.unblock_after_ms == 750 && c.unblock_on_move);   // o que não foi escrito usa o padrão
    }

    /// Held: normal=n, 500=a, 1000=b, 1500=c (During, como na medição). `f` ajusta as opções.
    fn held(f: impl FnOnce(&mut HeldCfg)) -> Action {
        let k = |s: &str| keys(s, KeyTiming::During);
        let mut c = HeldCfg { normal: Box::new(k("n")), steps: vec![HeldStep { ms: 500, action: k("a") }, HeldStep { ms: 1000, action: k("b") }, HeldStep { ms: 1500, action: k("c") }], ..Default::default() };
        f(&mut c); Action::Held(c)
    }
    fn tap(k: &str) -> Vec<Out> { vec![Out::Tap(k.into())] }
    /// Segura X1 por `ms` e devolve o que saiu ao soltar (depois de tudo que o `tick` já disparou).
    fn held_for(e: &mut Engine, ms: u64) -> (Vec<Out>, Vec<Out>) {
        e.tick(0); e.handle(X1, true);
        let during = e.tick(ms);
        e.tick(ms); (during, e.handle(X1, false))
    }

    #[test]
    fn held_picks_action_by_time_and_runs_it_on_release_as_tap() {
        for (ms, k) in [(100, "n"), (300, "n"), (700, "a"), (1200, "b")] {
            let mut e = one(held(|_| {}));
            assert_eq!(held_for(&mut e, ms), (vec![], tap(k)), "{ms} ms");
        }
    }

    #[test]
    fn held_step_is_reached_10ms_late() {
        for (ms, k) in [(509, "n"), (510, "a"), (1009, "a"), (1010, "b")] {
            let mut e = one(held(|_| {}));
            assert_eq!(held_for(&mut e, ms), (vec![], tap(k)), "{ms} ms");
        }
    }

    #[test]
    fn held_last_action_starts_at_its_time_and_ends_on_release() {
        let mut e = one(held(|_| {}));
        e.tick(0); e.handle(X1, true);
        assert_eq!(e.tick(1509), vec![]);
        assert_eq!(e.tick(1510), vec![Out::KeyDown("c".into())]);
        assert_eq!(e.tick(1700), vec![]);                       // só uma vez
        assert_eq!(e.handle(X1, false), vec![Out::KeyUp("c".into())]);
    }

    #[test]
    fn held_without_wait_release_ends_right_after_starting() {
        let mut e = one(held(|c| c.wait_release = false));
        assert_eq!(held_for(&mut e, 1800), (tap("c"), vec![]));
    }

    #[test]
    fn held_abort_on_move() {
        for (abort, k) in [(HeldAbort::Normal, "n"), (HeldAbort::Last, "c")] {
            let mut e = one(held(|c| c.abort = abort));
            e.tick(0); e.handle(X1, true); e.tick(200);
            assert_eq!(e.moved(5, 0), vec![], "até 5 px não aborta");
            assert_eq!(e.moved(1, 0), vec![Out::KeyDown(k.into())]);
            assert_eq!(e.tick(2000), vec![], "a última ação não roda depois do abort");
            assert_eq!(e.handle(X1, false), vec![Out::KeyUp(k.into())]);
        }
        let mut e = one(held(|c| c.abort = HeldAbort::Normal));      // mover depois da última começar não muda nada
        e.tick(0); e.handle(X1, true); e.tick(1510);
        assert_eq!(e.moved(50, 0), vec![]);
        assert_eq!(e.handle(X1, false), vec![Out::KeyUp("c".into())]);
        let mut e = one(held(|_| {}));                                // abort desligado: mover não faz nada
        e.tick(0); e.handle(X1, true);
        assert_eq!(e.moved(50, 0), vec![]);
    }

    #[test]
    fn held_skips_unlisted_steps_and_none_normal_replays_click() {
        let mut e = one(held(|c| { c.steps.remove(1); }));           // 500 e 1500; sem 1000
        assert_eq!(held_for(&mut e, 1200), (vec![], tap("a")));
        let mut e = one(Action::Held(HeldCfg::default()));
        assert_eq!(held_for(&mut e, 50), (vec![], vec![Out::Btn(X1, true), Out::Btn(X1, false)]));
    }

    #[test]
    fn disabled_profile_is_skipped_and_stays_off_the_toml_when_enabled() {
        let mut c = Config::from_toml(CFG).unwrap();
        assert_eq!(c.profile_for(&w("firefox")).name, "Firefox");
        c.profiles[0].disabled = true;
        assert_eq!(c.profile_for(&w("firefox")).name, "Default");
        assert!(toml::to_string(&c).unwrap().contains("disabled = true"));
        c.profiles[0].disabled = false;
        assert!(!toml::to_string(&c).unwrap().contains("disabled"));
        let mut e = Engine::new(c);
        e.set_window(w("firefox"));
        assert_eq!((e.profile_name(), e.action_for(X2)), ("Firefox", Action::Click(Middle))); // X2 = Inherit -> Default
    }

    #[test]
    fn mouse_actions_match_xmbc() {                              // medido: exp_held_actions.py / exp_actions2.py
        let mut e = one(Action::DoubleClick(Left));
        assert_eq!(press_release(&mut e, X1), (vec![Out::Btn(Left, true), Out::Btn(Left, false), Out::Btn(Left, true), Out::Btn(Left, false)], vec![]));
        let mut e = one(Action::DoubleClickDrag(Left));
        assert_eq!(press_release(&mut e, X1), (vec![Out::Btn(Left, true), Out::Btn(Left, false), Out::Btn(Left, true)], vec![Out::Btn(Left, false)]));
        let mut e = one(Action::Scroll { dx: 0, dy: 1 });
        assert_eq!(press_release(&mut e, X1), (vec![Out::Scroll(0, 1), Out::ScrollRepeat(0, 1)], vec![Out::RepeatStop]));
    }

    #[test]
    fn held_with_mouse_actions() {
        // clique como ÚLTIMA ação: desce ao atingir o tempo, sobe ao soltar; como tap (entre passos): desce e sobe ao soltar
        let c = |a: Action| Action::Held(HeldCfg { steps: vec![HeldStep { ms: 500, action: a.clone() }, HeldStep { ms: 1500, action: a }], ..Default::default() });
        let mut e = one(c(Action::Click(Left)));
        e.tick(0); e.handle(X1, true);
        assert_eq!(e.tick(1510), vec![Out::Btn(Left, true)]);
        assert_eq!(e.handle(X1, false), vec![Out::Btn(Left, false)]);
        let mut e = one(c(Action::Click(Left)));
        assert_eq!(held_for(&mut e, 700), (vec![], vec![Out::Btn(Left, true), Out::Btn(Left, false)]));
        // duplo clique como última: 4 eventos ao atingir o tempo; nada ao soltar
        let mut e = one(c(Action::DoubleClick(Left)));
        e.tick(0); e.handle(X1, true);
        assert_eq!(e.tick(1510).len(), 4);
        assert_eq!(e.handle(X1, false), vec![]);
        // sticky dentro do held: liga ao atingir o tempo e FICA ligado depois de soltar; o aperto seguinte desliga ao soltar
        let mut e = one(c(Action::StickyHold(Left)));
        e.tick(0); e.handle(X1, true);
        assert_eq!(e.tick(1510), vec![Out::Btn(Left, true)]);
        assert_eq!(e.handle(X1, false), vec![]);
        e.tick(5000); e.handle(X1, true);
        assert_eq!(e.tick(6510), vec![]);
        assert_eq!(e.handle(X1, false), vec![Out::Btn(Left, false)]);
        // tap de sticky: liga ao soltar; o seguinte desliga
        let mut e = one(c(Action::StickyHold(Left)));
        assert_eq!(held_for(&mut e, 700), (vec![], vec![Out::Btn(Left, true)]));
        assert_eq!(held_for(&mut e, 700), (vec![], vec![Out::Btn(Left, false)]));
    }

    #[test]
    fn held_toml() {
        let c = Config::from_toml("[default]\nname=\"D\"\n[[default.layers]]\nX1 = { Held = { abort = \"Last\", normal = { Keys = { keys = \"n\" } }, steps = [{ ms = 500, action = { Keys = { keys = \"a\" } } }] } }\n").unwrap();
        let Action::Held(h) = &c.default.layers[0][&X1] else { panic!() };
        assert!(h.wait_release && h.abort == HeldAbort::Last && h.steps.len() == 1);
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

    #[test]
    fn scroll_lock_modes() {
        let cfg = |m: &str| Config::from_toml(&format!("{m}[default]\nname = \"D\"\n[[default.layers]]\nX1 = {{ Keys = {{ keys = \"c\", timing = \"During\" }} }}\nX2 = \"Disabled\"\nLeft = {{ Click = \"Right\" }}\n")).unwrap();
        assert_eq!(cfg("").scroll_lock, ScrollLock::All);                                     // padrão do XMBC: bypass ALL
        assert!(!toml::to_string(&cfg("")).unwrap().contains("scroll_lock"));                // padrão não vai para o arquivo
        assert!(toml::to_string(&cfg("scroll_lock = \"off\"\n")).unwrap().contains("scroll_lock = \"off\""));
        assert!(Config::from_toml("scroll_lock = \"x\"\n[default]\nname = \"D\"").is_err());
        // All: pausado; a tecla During que estava segurada é solta, e o botão de volta passa limpo
        let mut e = Engine::new(cfg(""));
        assert!(!e.bypass());
        assert_eq!(e.handle(Button::X1, true), vec![Out::KeyDown("c".into())]);
        let o = e.set_lock(true);
        assert!(e.bypass() && o.contains(&Out::KeyUp("c".into())) && o.contains(&Out::RepeatStop), "{o:?}");
        assert_eq!(e.set_lock(true), vec![]);                                                 // sem mudança, nada
        assert_eq!(e.handle(Button::X1, false), vec![Out::Pass]);                             // o soltar passa (o aperto foi repassado pelo daemon)
        e.set_lock(false);
        assert!(!e.bypass());
        // Disabled: só o botão desativado volta; o resto segue mapeado
        let mut e = Engine::new(cfg("scroll_lock = \"disabled\"\n"));
        assert_eq!(e.handle(Button::X2, true), vec![]);                                       // desativado
        e.handle(Button::X2, false);
        e.set_lock(true);
        assert!(!e.bypass());
        assert_eq!(e.handle(Button::X2, true), vec![Out::Pass]);                              // voltou a funcionar
        e.handle(Button::X2, false);
        assert_eq!(e.handle(Button::Left, true), vec![Out::Btn(Button::Right, true)]);        // mapeado continua mapeado
        // Off: a tecla não faz nada
        let mut e = Engine::new(cfg("scroll_lock = \"off\"\n"));
        e.set_lock(true);
        assert!(!e.bypass());
        assert_eq!(e.handle(Button::X2, true), vec![]);
    }

    #[test]
    fn scroll_lock_releases_sticky_hold_and_slow() {
        let mut e = Engine::new(Config::from_toml("[default]\nname = \"D\"\n[[default.layers]]\nX1 = { Keys = { keys = \"a\", timing = \"StickyHold\" } }\nX2 = { Slow = { factor = 0.5, sticky = true } }\n").unwrap());
        e.handle(Button::X1, true); e.handle(Button::X1, false);                              // liga o sticky: tecla fica descida
        e.handle(Button::X2, true); e.handle(Button::X2, false);
        assert_eq!(e.speed(), 0.5);
        let o = e.set_lock(true);
        assert!(o.contains(&Out::KeyUp("a".into())), "{o:?}");                                // tecla não fica presa
        assert_eq!(e.speed(), 1.0);
    }

    #[test]
    fn switching_to_a_profile_with_fewer_layers_clamps_the_layer() {
        let mut c = Config::default();
        c.default.layers = vec![HashMap::from([(X1, Action::NextLayer)]), HashMap::from([(X2, Action::Click(Button::Right))])];
        let mut prof = Profile::default();
        prof.name = "F".into(); prof.matcher.process = Some("firefox".into());
        prof.layers = vec![HashMap::from([(X1, Action::Click(Button::Middle))])];
        c.profiles = vec![prof];
        let mut e = Engine::new(c);
        press_release(&mut e, X1); assert_eq!(e.layer, 2);
        e.set_window(w("firefox"));
        assert_eq!(e.layer, 1);                                                       // perfil novo tem 1 camada só
        assert_eq!(e.handle(X1, true), vec![Out::Btn(Button::Middle, true)]);
        e.handle(X1, false);
        e.cfg.default.layers.truncate(1); e.layer = 2; e.set_window(w("elsewhere"));
        assert_eq!(e.layer, 1);
    }

    #[test]
    fn scroll_lock_releases_held_and_chord_without_firing_them() {
        let mut e = Engine::new(Config::from_toml("[default]\nname = \"D\"\n[[default.layers]]\nLeft = { Held = { normal = { Click = \"Right\" }, steps = [{ ms = 400, action = { Keys = { keys = \"x\" } } }] } }\nX1 = { Chord = { block = true, map = { X2 = \"Disabled\" }, default = { Click = \"Middle\" } } }\n").unwrap());
        assert_eq!(e.handle(Button::Left, true), vec![]);                             // held esperando o tempo
        assert_eq!(e.handle(Button::X1, true), vec![]);                               // chord aberto e bloqueado
        let o: Vec<Out> = e.set_lock(true).into_iter().filter(|x| *x != Out::RepeatStop).collect();
        assert!(o.is_empty(), "nao pode virar clique: {o:?}");
        assert!(e.held.is_empty() && e.chord.is_none() && e.latched.is_empty());
    }

    #[test]
    fn other_button_stops_repeat_and_old_release_does_not_stop_the_new_repeat() {
        let mut e = eng("[default]\nname = \"D\"\n[[default.layers]]\nX1 = { Keys = { keys = \"a\", timing = \"Repeat\" } }\nX2 = { Keys = { keys = \"b\", timing = \"Repeat\" } }\nLeft = { Click = \"Middle\" }\n");
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStart("a".into())]);              // X1 repete "a"
        // outro botão apertado: para o repeat antes de processar o botão
        assert_eq!(e.handle(Left, true), vec![Out::RepeatStop, Out::Btn(Middle, true)]);
        e.handle(Left, false);
        assert_eq!(e.handle(X1, false), vec![]);                                         // soltar o X1 cancelado não manda outro Stop
        assert_eq!(e.handle(X2, true), vec![Out::RepeatStart("b".into())]);             // X2 repete "b"
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStop, Out::RepeatStart("a".into())]); // X1 de novo para o "b" e começa o "a"
        assert_eq!(e.handle(X2, false), vec![]);                                         // soltar o X2 (antigo dono) não para o "a"
        assert_eq!(e.handle(X1, false), vec![Out::RepeatStop]);
        // X2 também cancela o repeat do X1 (e soltar o X1 não para o novo)
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStart("a".into())]);
        assert_eq!(e.handle(X2, true), vec![Out::RepeatStop, Out::RepeatStart("b".into())]);
        assert_eq!(e.handle(X1, false), vec![]);
        assert_eq!(e.handle(X2, false), vec![Out::RepeatStop]);
        // Scroll repeat também para com outro botão, e soltar o antigo não para o novo
        let mut e = eng("[default]\nname = \"D\"\n[[default.layers]]\nX2 = { Scroll = { dx = 0, dy = 1 } }\nLeft = { Click = \"Middle\" }\n");
        assert_eq!(e.handle(X2, true), vec![Out::Scroll(0, 1), Out::ScrollRepeat(0, 1)]);
        assert_eq!(e.handle(Left, true), vec![Out::RepeatStop, Out::Btn(Middle, true)]);
        e.handle(Left, false);
        assert_eq!(e.handle(X2, false), vec![]);
    }

    #[test]
    fn sticky_repeat_still_toggles_off_and_cancels_on_other_button() {
        let mut e = one(keys("a", KeyTiming::StickyRepeat));
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStart("a".into())]); e.handle(X1, false);
        assert_eq!(e.handle(Left, true), vec![Out::RepeatStop, Out::Pass]); // outro botão para o repeat
        e.handle(Left, false);
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStart("a".into())]); e.handle(X1, false); // liga de novo
        assert_eq!(e.handle(X1, true), vec![Out::RepeatStop]); e.handle(X1, false);             // 2º aperto desliga
    }

    #[test]
    fn debounce_ignores_bouncy_clicks_only_for_physical_buttons() {
        let cfg = |d: &str| format!("[default]\nname = \"D\"\n[default.opts]\ndebounce_ms = {d}\n[[default.layers]]\nLeft = {{ Click = \"Right\" }}\nX1 = {{ Keys = {{ keys = \"c\", timing = \"Pressed\" }} }}\nX2 = {{ Scroll = {{ dx = 0, dy = 1 }} }}\n");
        // sem debounce: dois cliques rápidos passam
        let mut e = eng(&cfg("0"));
        assert_eq!(e.handle(Left, true), vec![Out::Btn(Right, true)]); e.handle(Left, false);
        assert_eq!(e.handle(Left, true), vec![Out::Btn(Right, true)]); e.handle(Left, false);
        // com 80 ms: o 2º clique dentro de 80 ms some (aperto e soltar); depois de 80 ms vale
        let mut e = eng(&cfg("80"));
        e.tick(1000); assert_eq!(e.handle(Left, true), vec![Out::Btn(Right, true)]); e.handle(Left, false);
        e.tick(1020); assert_eq!(e.handle(Left, true), vec![]); assert_eq!(e.handle(Left, false), vec![]);
        e.tick(1100); assert_eq!(e.handle(Left, true), vec![Out::Btn(Right, true)]); e.handle(Left, false);
        // down repetido sem soltar (bounce no meio do aperto) não duplica a ação nem atrapalha o soltar
        e.tick(2000); assert_eq!(e.handle(Left, true), vec![Out::Btn(Right, true)]);
        assert_eq!(e.handle(Left, true), vec![]);
        assert_eq!(e.handle(Left, false), vec![Out::Btn(Right, false)]);
        // roda não é debounced
        e.tick(2100); assert!(e.handle(X2, true).contains(&Out::Scroll(0, 1))); e.handle(X2, false);
        e.tick(2200); assert!(e.handle(X2, true).contains(&Out::Scroll(0, 1))); e.handle(X2, false); // > 80 ms: aceito (X1/X2 são botões físicos)
        // outro botão físico é independente
        e.tick(2210); assert_eq!(e.handle(X1, true), vec![Out::Tap("c".into())]); assert_eq!(e.handle(X1, false), vec![]);
        // X1 e X2 também são debounced (aceitos: X2 em 2200, X1 em 2210)
        e.tick(2215); assert_eq!(e.handle(X2, true), vec![]); assert_eq!(e.handle(X2, false), vec![]);
        e.tick(2220); assert_eq!(e.handle(X1, true), vec![]); assert_eq!(e.handle(X1, false), vec![]);
        e.tick(2300); assert_eq!(e.handle(X1, true), vec![Out::Tap("c".into())]);
    }

    #[test]
    fn keys_can_let_the_original_button_through() {
        let cfg = |extra: &str| Config::from_toml(&format!("[default]\nname = \"D\"\n[[default.layers]]\nLeft = {{ Keys = {{ keys = \"c\", timing = \"During\"{extra} }} }}\n")).unwrap();
        // padrão = bloqueia (como "Block original mouse input" ligado): só a tecla, e o arquivo nem guarda o campo
        let mut e = Engine::new(cfg(""));
        assert_eq!(e.handle(Button::Left, true), vec![Out::KeyDown("c".into())]);
        assert_eq!(e.handle(Button::Left, false), vec![Out::KeyUp("c".into())]);
        assert!(!toml::to_string(&cfg("")).unwrap().contains("block"));
        // block = false: o Left passa e a tecla sai junto, no aperto e no soltar
        let mut e = Engine::new(cfg(", block = false"));
        assert_eq!(e.handle(Button::Left, true), vec![Out::Pass, Out::KeyDown("c".into())]);
        assert_eq!(e.handle(Button::Left, false), vec![Out::Pass, Out::KeyUp("c".into())]);
        assert!(toml::to_string(&cfg(", block = false")).unwrap().contains("block = false"));
        // interruptor geral (Configurações): vale mesmo com a caixa do mapeamento ligada; desligado, volta ao que cada mapeamento diz
        let mut c = cfg("");
        assert!(!c.pass_original && !toml::to_string(&c).unwrap().contains("pass_original"));
        c.pass_original = true;
        assert!(toml::to_string(&c).unwrap().contains("pass_original = true"));
        let mut e = Engine::new(c);
        assert_eq!(e.handle(Button::Left, true), vec![Out::Pass, Out::KeyDown("c".into())]);
        e.handle(Button::Left, false);
        e.cfg.pass_original = false;
        assert_eq!(e.handle(Button::Left, true), vec![Out::KeyDown("c".into())]);
    }
}
