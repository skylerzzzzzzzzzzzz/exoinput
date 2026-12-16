//! Lógica pura de edição de config (sem UI): reutilizada pela TUI e por uma futura GUI.
use crate::theme::Lang;
use crate::*;
use std::collections::HashMap;
use Button::*;

pub const BTNS: [Button; 9] = [Left, Right, Middle, X1, X2, WheelUp, WheelDown, WheelLeft, WheelRight];
pub const MEDIA: [MediaKey; 6] = [MediaKey::VolUp, MediaKey::VolDown, MediaKey::Mute, MediaKey::PlayPause, MediaKey::Next, MediaKey::Prev];
pub const WINOPS: [WindowOp; 4] = [WindowOp::Minimize, WindowOp::Maximize, WindowOp::Close, WindowOp::AlwaysOnTop];
pub const TIMINGS: [KeyTiming; 9] = [KeyTiming::Pressed, KeyTiming::Released, KeyTiming::During, KeyTiming::PressedThread, KeyTiming::ReleasedThread,
    KeyTiming::Repeat, KeyTiming::StickyRepeat, KeyTiming::StickyHold, KeyTiming::Both];
const FACTORS: [f32; 4] = [0.5, 0.25, 0.1, 0.75];
const CYCLES: [&[f32]; 3] = [&[1.0, 0.5, 0.25], &[1.0, 0.5], &[1.0, 0.25, 0.1]];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MatcherField { Process, Title, Class }

pub fn next<T: PartialEq + Copy>(l: &[T], c: T) -> T { l[(l.iter().position(|x| *x == c).unwrap_or(0) + 1) % l.len()] }

/// Próximo tipo de Action, com valores padrão (volta a None no fim).
pub fn next_kind(a: &Action) -> Action {
    use Action::*;
    match a {
        None => Inherit, Inherit => Disabled, Disabled => Click(Left), Click(_) => DoubleClick(Left), DoubleClick(_) => DoubleClickDrag(Left),
        DoubleClickDrag(_) => StickyHold(Left), StickyHold(_) => Keys { keys: String::new(), timing: KeyTiming::default(), block: true },
        // shortcut: Chord criado vazio, sub-mapa só editável no TOML
        Keys { .. } => Chord(ChordCfg::default()), Chord(_) => Held(HeldCfg::default()), Held(_) => Scroll { dx: 0, dy: -1 },
        // shortcut: Scroll fixo em dy=-1, ajustar dx/dy direto no TOML
        Scroll { .. } => Slow { factor: FACTORS[0], sticky: false }, Slow { .. } => CycleSpeed(CYCLES[0].to_vec()),
        CycleSpeed(_) => Media(MEDIA[0]), Media(_) => Window(WINOPS[0]), Window(_) => Layer(1),
        Layer(_) => NextLayer, NextLayer => PrevLayer, PrevLayer => Run(String::new()), Run(_) => None,
    }
}

/// Troca o parâmetro da variante (botão/timing/fator/mídia/janela/camada).
pub fn next_param(a: &Action) -> Action {
    use Action::*;
    match a {
        Click(b) => Click(next(&BTNS, *b)), DoubleClick(b) => DoubleClick(next(&BTNS, *b)),
        DoubleClickDrag(b) => DoubleClickDrag(next(&BTNS, *b)), StickyHold(b) => StickyHold(next(&BTNS, *b)),
        Keys { keys, timing, block } => Keys { keys: keys.clone(), timing: next(&TIMINGS, *timing), block: *block },
        Slow { factor, sticky } => Slow { factor: next(&FACTORS, *factor), sticky: *sticky },
        CycleSpeed(v) => CycleSpeed(CYCLES[(CYCLES.iter().position(|c| *c == &v[..]).unwrap_or(CYCLES.len() - 1) + 1) % CYCLES.len()].to_vec()),
        Media(m) => Media(next(&MEDIA, *m)), Window(w) => Window(next(&WINOPS, *w)),
        Layer(n) => Layer(n % 5 + 1), o => o.clone(),
    }
}

/// Nome da ação no idioma da interface (mesmos nomes do XMBC em inglês).
pub fn label(a: &Action, l: Lang) -> &'static str {
    use Action::*;
    let (pt, en) = match a {
        None => ("Sem mudança", "No Change"), Inherit => ("Igual ao perfil Default", "Same As Default Profile"), Disabled => ("Desativar", "Disable"),
        Keys { .. } => ("Teclas simuladas", "Simulated Keys"), Chord(_) => ("Combinação de botões (Chording)", "Button Chording"),
        Held(_) => ("Botão segurado (por tempo)", "Button Held"), Click(_) => ("Clique", "Click"), DoubleClick(_) => ("Clique duplo", "Double Click"),
        DoubleClickDrag(_) => ("Clique duplo e arrastar", "Double Click Drag"), StickyHold(_) => ("Botão preso (arrastar)", "Sticky Button (click-drag)"),
        Scroll { .. } => ("Roda / Tilt", "Wheel / Tilt"), Slow { .. } => ("Reduzir velocidade", "Slow Down"), CycleSpeed(_) => ("Alternar velocidade", "Cycle Speed"),
        Media(_) => ("Mídia", "Media"), Window(_) => ("Operação de janela", "Window Operation"), Layer(_) => ("Ir para a camada", "Go To Layer"),
        NextLayer => ("Próxima camada", "Next Layer"), PrevLayer => ("Camada anterior", "Previous Layer"), Run(_) => ("Executar", "Run"),
    };
    l.t(pt, en)
}

/// Texto curto para listas: nome + parâmetros (Chord/Held só contam as entradas, sem despejar a estrutura).
pub fn describe(a: &Action, l: Lang) -> String {
    let name = label(a, l);
    match a {
        Action::Keys { keys, timing, block } => format!("{name} \"{keys}\" [{timing:?}]{}", if *block { "" } else { l.t(" + botão original", " + original button") }),
        Action::Run(c) => format!("{name} \"{c}\""),
        Action::Chord(c) => format!("{name} ({} {})", c.map.len(), l.t("entradas", "entries")),
        Action::Held(h) => format!("{name} ({} {})", h.steps.len(), l.t("passos", "steps")),
        o => { let d = format!("{o:?}"); d.find(['(', ' ']).map_or(name.to_string(), |i| format!("{name} {}", d[i..].trim())) }
    }
}

/// sel 0 = default, i = profiles[i-1]. Garante 5 camadas.
pub fn profile_mut(cfg: &mut Config, sel: usize) -> &mut Profile {
    let p = if sel == 0 { &mut cfg.default } else { &mut cfg.profiles[sel - 1] };
    if p.layers.len() < 5 { p.layers.resize_with(5, HashMap::new); }
    p
}

pub fn get_mapping(cfg: &mut Config, sel: usize, layer: usize, b: Button) -> Action {
    profile_mut(cfg, sel).layers[layer].get(&b).cloned().unwrap_or(Action::None)
}

/// None remove o mapeamento (volta a passar o evento original).
pub fn set_mapping(cfg: &mut Config, sel: usize, layer: usize, b: Button, a: Action) {
    let m = &mut profile_mut(cfg, sel).layers[layer];
    if a == Action::None { m.remove(&b); } else { m.insert(b, a); }
}

/// Retorna o índice (sel) do perfil novo.
pub fn add_profile(cfg: &mut Config, l: Lang) -> usize {
    cfg.profiles.push(Profile { name: l.t("novo", "new").into(), ..Default::default() });
    cfg.profiles.len()
}

/// Resumo curto do que o perfil casa, para a sidebar (`firefox`, `class: Steam`, ou "todos os apps").
pub fn matcher_summary(m: &Matcher, is_default: bool, l: Lang) -> String {
    let parts: Vec<String> = [(&m.process, ""), (&m.class, "class: "), (&m.title, "title: ")].iter()
        .filter_map(|(v, k)| v.as_ref().filter(|s| !s.is_empty()).map(|s| format!("{k}{s}"))).collect();
    match (parts.is_empty(), is_default) {
        (false, _) => parts.join(" · "),
        (true, true) => l.t("todos os apps", "all apps").into(),
        (true, false) => l.t("sem filtro", "no filter").into(),
    }
}

/// Edita o nome/"pular no Próxima/Anterior" de uma camada e apaga entradas padrão do fim (o TOML não enche de lixo).
pub fn set_layer_meta(p: &mut Profile, layer: usize, f: impl FnOnce(&mut LayerMeta)) {
    if p.layer_meta.len() <= layer { p.layer_meta.resize(layer + 1, LayerMeta::default()); }
    f(&mut p.layer_meta[layer]);
    while p.layer_meta.last().is_some_and(|m| *m == LayerMeta::default()) { p.layer_meta.pop(); }
}

/// Nome mostrado na aba da camada: o dado pelo usuário ou "Camada N".
pub fn layer_title(p: &Profile, layer: usize, l: Lang) -> String {
    match p.layer_meta.get(layer).map(|m| m.name.trim()).filter(|n| !n.is_empty()) {
        Some(n) => n.into(),
        None => format!("{} {}", l.t("Camada", "Layer"), layer + 1),
    }
}

/// Um perfil como TOML, para "Exportar/Salvar perfil".
pub fn export_profile(cfg: &mut Config, sel: usize) -> Result<String, String> {
    toml::to_string_pretty(profile_mut(cfg, sel)).map_err(|e| e.to_string())
}

/// Lê um perfil exportado e o acrescenta à lista (ligado, com nome se faltar). Retorna o novo `sel`.
pub fn import_profile(cfg: &mut Config, s: &str) -> Result<usize, String> {
    let mut p: Profile = toml::from_str(s).map_err(|e| e.to_string())?;
    p.disabled = false;
    if p.name.trim().is_empty() { p.name = "importado".into(); }
    cfg.profiles.push(p);
    Ok(cfg.profiles.len())
}

/// Duplica o perfil (o default também: vira um perfil novo sem matcher). Retorna o sel da cópia.
pub fn copy_profile(cfg: &mut Config, sel: usize) -> usize {
    let mut p = profile_mut(cfg, sel).clone();
    p.name = format!("{} 2", p.name);
    if sel == 0 { p.disabled = false; }
    cfg.profiles.push(p);
    cfg.profiles.len()
}

/// Sobe/desce na lista (o 1º perfil que casa vence, então a ordem importa). Retorna o novo sel.
pub fn move_profile(cfg: &mut Config, sel: usize, up: bool) -> usize {
    if sel == 0 { return 0; }
    let to = if up { sel - 1 } else { sel + 1 };
    if to == 0 || to > cfg.profiles.len() { return sel; }
    cfg.profiles.swap(sel - 1, to - 1);
    to
}

/// Retorna o novo sel; o default (0) não é removível.
pub fn delete_profile(cfg: &mut Config, sel: usize) -> usize {
    if sel == 0 { return 0; }
    cfg.profiles.remove(sel - 1);
    sel - 1
}

/// Texto vazio limpa o campo.
pub fn set_matcher(p: &mut Profile, f: MatcherField, s: String) {
    let o = if s.is_empty() { None } else { Some(s) };
    match f { MatcherField::Process => p.matcher.process = o, MatcherField::Title => p.matcher.title = o, MatcherField::Class => p.matcher.class = o }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layer_meta_edit_trim_and_titles() {
        let mut p = Profile::default();
        set_layer_meta(&mut p, 2, |m| m.name = "jogo".into());
        assert_eq!((p.layer_meta.len(), layer_title(&p, 2, Lang::Pt), layer_title(&p, 0, Lang::Pt), layer_title(&p, 4, Lang::En)), (3, "jogo".into(), "Camada 1".into(), "Layer 5".into()));
        set_layer_meta(&mut p, 2, |m| m.name.clear());
        assert!(p.layer_meta.is_empty());                                          // voltou ao padrão: some do TOML
        set_layer_meta(&mut p, 1, |m| m.skip_cycle = true);
        assert_eq!(layer_title(&p, 1, Lang::Pt), "Camada 2");                       // pular não muda o título
    }

    #[test]
    fn export_import_roundtrip_keeps_everything() {
        let mut c = Config::default();
        let s = add_profile(&mut c, Lang::En);
        c.profiles[s - 1].name = "Jogo".into();
        c.profiles[s - 1].matcher.process = Some("steam".into());
        c.profiles[s - 1].scroll.invert = true;
        c.profiles[s - 1].opts.run_command = Some("echo oi".into());
        set_mapping(&mut c, s, 0, Button::X1, Action::Keys { keys: "ctrl+c".into(), timing: KeyTiming::Pressed, block: true });
        set_mapping(&mut c, s, 1, Button::Left, Action::Click(Button::Right));
        let text = export_profile(&mut c, s).unwrap();
        let mut d = Config::default();
        let n = import_profile(&mut d, &text).unwrap();
        assert_eq!((n, d.profiles[0].name.as_str(), d.profiles[0].matcher.process.as_deref(), d.profiles[0].scroll.invert), (1, "Jogo", Some("steam"), true));
        assert_eq!(d.profiles[0].opts.run_command.as_deref(), Some("echo oi"));
        assert_eq!((get_mapping(&mut d, 1, 0, Button::X1), get_mapping(&mut d, 1, 1, Button::Left)), (Action::Keys { keys: "ctrl+c".into(), timing: KeyTiming::Pressed, block: true }, Action::Click(Button::Right)));
        assert!(import_profile(&mut d, "isso nao é toml [[").is_err() && d.profiles.len() == 1); // lixo não entra
        assert_eq!(import_profile(&mut d, "name = \"\"").unwrap(), 2);               // nome vazio ganha um nome
        assert_eq!(d.profiles[1].name, "importado");
    }

    #[test]
    fn matcher_summary_text() {
        let m = |p: Option<&str>, c: Option<&str>| Matcher { process: p.map(Into::into), class: c.map(Into::into), title: None };
        assert_eq!(matcher_summary(&m(Some("firefox"), None), false, Lang::En), "firefox");
        assert_eq!(matcher_summary(&m(Some("steam"), Some("Steam")), false, Lang::En), "steam · class: Steam");
        assert_eq!(matcher_summary(&m(None, None), true, Lang::Pt), "todos os apps");
        assert_eq!(matcher_summary(&m(Some(""), None), false, Lang::En), "no filter");
    }

    #[test]
    fn copy_and_move_profiles() {
        let mut c = Config::default();
        for n in ["a", "b", "c"] { let s = add_profile(&mut c, Lang::En); c.profiles[s - 1].name = n.into(); }
        let names = |c: &Config| c.profiles.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(",");
        assert_eq!(move_profile(&mut c, 3, true), 2); assert_eq!(names(&c), "a,c,b");
        assert_eq!(move_profile(&mut c, 1, true), 1);          // já é o primeiro
        assert_eq!(move_profile(&mut c, 3, false), 3);         // já é o último
        assert_eq!(move_profile(&mut c, 0, false), 0);         // o default não anda
        let s = copy_profile(&mut c, 2); assert_eq!((s, c.profiles[s - 1].name.as_str()), (4, "c 2"));
        let s = copy_profile(&mut c, 0); assert_eq!((s, c.profiles[s - 1].name.as_str()), (5, "novo 2".replace("novo", &c.default.name).as_str()));
    }

    #[test]
    fn every_action_has_distinct_names_in_both_languages() {
        let (mut a, mut pt, mut en) = (Action::None, vec![], vec![]);
        loop { pt.push(label(&a, Lang::Pt)); en.push(label(&a, Lang::En)); a = next_kind(&a); if a == Action::None { break; } }
        for l in [&pt, &en] { assert!(l.iter().all(|s| !s.is_empty())); assert_eq!(l.iter().collect::<std::collections::HashSet<_>>().len(), l.len()); }
        assert_ne!(pt, en);
    }

    #[test]
    fn kinds_cycle_and_slow() {
        let (mut a, mut n) = (Action::None, 0);
        loop { a = next_kind(&a); n += 1; if a == Action::None { break; } assert!(n < 30); }
        assert_eq!(n, 19); // (Hold saiu, DoubleClickDrag entrou) // todas as variantes, de volta a None
        assert_eq!(next_param(&Action::Slow { factor: 0.5, sticky: true }), Action::Slow { factor: 0.25, sticky: true });
    }

    #[test]
    fn profiles_and_mappings() {
        let mut c = Config::default();
        set_mapping(&mut c, 0, 0, X1, Action::Disabled);
        assert_eq!(get_mapping(&mut c, 0, 0, X1), Action::Disabled);
        set_mapping(&mut c, 0, 0, X1, Action::None);
        assert!(c.default.layers[0].is_empty());
        let s = add_profile(&mut c, Lang::En);
        assert_eq!(s, 1);
        set_matcher(profile_mut(&mut c, s), MatcherField::Process, "firefox".into());
        assert_eq!(c.profiles[0].matcher.process.as_deref(), Some("firefox"));
        set_matcher(profile_mut(&mut c, s), MatcherField::Process, String::new());
        assert!(c.profiles[0].matcher.process.is_none());
        assert_eq!(delete_profile(&mut c, s), 0);
        assert_eq!(delete_profile(&mut c, 0), 0);
        assert!(c.profiles.is_empty());
        assert_eq!(describe(&Action::Run("ls".into()), Lang::En), "Run \"ls\"");
        assert_eq!(describe(&Action::Run("ls".into()), Lang::Pt), "Executar \"ls\"");
        assert_eq!(describe(&Action::Held(HeldCfg::default()), Lang::En), "Button Held (0 steps)"); // não despeja o Debug da estrutura
        assert_eq!(describe(&Action::Click(Button::Left), Lang::Pt), "Clique (Left)");
        assert_eq!(describe(&Action::Disabled, Lang::Pt), "Desativar");
    }

    #[test]
    fn new_profile_is_named_in_the_ui_language() {
        let mut c = Config::default();
        let s = add_profile(&mut c, Lang::En); assert_eq!(c.profiles[s - 1].name, "new");
        let s = add_profile(&mut c, Lang::Pt); assert_eq!(c.profiles[s - 1].name, "novo");
    }
}
