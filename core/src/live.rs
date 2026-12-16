//! Eventos ao vivo do daemon para as UIs (GUI/TUI): linhas de texto num socket Unix local.
//!   `B <botão> <1|0> <ação...>`  botão do mouse apertado/solto; a ação é o que ele dispara agora
//!   `P <nome do perfil>`         perfil que casa com a janela atual
//!   `S 1` | `S 0`               Scroll Lock ligado/desligado (só o estado da tecla, nunca teclas digitadas)
//!   `R ok` | `R err`             o daemon recarregou o config.toml (sem detalhe do erro: ele pode citar o texto de uma macro; vai para o log)
//! Só botões do mouse: nenhuma tecla passa por aqui. O socket é 0600 em `$XDG_RUNTIME_DIR` (ou `EXOINPUT_SOCK`).
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum Live { Btn { b: String, down: bool, action: String }, Profile(String), Reload(bool), Lock(bool) }

pub fn sock_path() -> PathBuf {
    if let Some(p) = std::env::var_os("EXOINPUT_SOCK").filter(|p| !p.is_empty()) { return p.into(); } // vazio = não definido
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("exoinput.sock")).unwrap_or_else(|| "/tmp/exoinput.sock".into())
}

impl Live {
    pub fn encode(&self) -> String {
        let clean = |s: &str| s.replace(['\n', '\r'], " ");
        match self {
            Live::Btn { b, down, action } => format!("B {b} {} {}\n", *down as u8, clean(action)),
            Live::Profile(n) => format!("P {}\n", clean(n)),
            Live::Lock(on) => format!("S {}\n", *on as u8),
            Live::Reload(ok) => format!("R {}\n", if *ok { "ok" } else { "err" }),
        }
    }
    pub fn decode(l: &str) -> Option<Live> {
        let l = l.trim_end_matches(['\n', '\r']);
        match l.split_once(' ')? {
            ("P", n) => Some(Live::Profile(n.into())),
            ("R", r) => Some(Live::Reload(r == "ok")),
            ("S", r) => Some(Live::Lock(r == "1")),
            ("B", r) => {
                let mut it = r.splitn(3, ' ');
                let (b, d) = (it.next()?, it.next()?);
                Some(Live::Btn { b: b.into(), down: match d { "1" => true, "0" => false, _ => return None }, action: it.next().unwrap_or("").into() })
            }
            _ => None,
        }
    }
}

const MIN_SHOW: Duration = Duration::from_millis(120); // toque rápido ainda precisa ser visível
const FADE: Duration = Duration::from_millis(350);

/// Brilho de cada botão: 1.0 enquanto apertado (e no mínimo MIN_SHOW), depois some em FADE.
#[derive(Default)]
pub struct Pulses { m: HashMap<String, (Instant, Option<Instant>)> }
impl Pulses {
    pub fn apply(&mut self, e: &Live) { self.apply_at(e, Instant::now()) }
    pub fn apply_at(&mut self, e: &Live, now: Instant) {
        let Live::Btn { b, down, .. } = e else { return };
        if *down { self.m.insert(b.clone(), (now, None)); }
        else if let Some((t0, up)) = self.m.get_mut(b) { *up = Some(now.max(*t0 + MIN_SHOW)); }
    }
    pub fn level(&self, b: &str, now: Instant) -> f32 {
        match self.m.get(b) {
            None => 0.0,
            Some((_, None)) => 1.0,
            Some((_, Some(up))) if now <= *up => 1.0,
            Some((_, Some(up))) => (1.0 - (now - *up).as_secs_f32() / FADE.as_secs_f32()).max(0.0),
        }
    }
    /// Ainda tem algo aceso ou apagando (a UI precisa continuar redesenhando).
    pub fn active(&self, now: Instant) -> bool { self.m.keys().any(|b| self.level(b, now) > 0.0) }
}

#[cfg(unix)]
pub use client::Client;
#[cfg(unix)]
mod client {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc};

    /// Conecta no daemon em segundo plano (tenta de novo a cada segundo); a UI só chama `poll()`.
    pub struct Client { rx: mpsc::Receiver<Live>, up: Arc<AtomicBool> }
    impl Client {
        /// `wake` é chamado a cada evento (a GUI usa para pedir novo quadro).
        pub fn start(wake: impl Fn() + Send + 'static) -> Self {
            let (tx, rx) = mpsc::channel();
            let up = Arc::new(AtomicBool::new(false));
            let u = up.clone();
            std::thread::spawn(move || loop {
                if let Ok(s) = UnixStream::connect(sock_path()) {
                    u.store(true, Ordering::Relaxed);
                    wake();
                    for line in BufReader::new(s).lines().map_while(Result::ok) {
                        if let Some(e) = Live::decode(&line) { if tx.send(e).is_err() { return; } wake(); }
                    }
                    u.store(false, Ordering::Relaxed);
                    wake();
                }
                std::thread::sleep(Duration::from_secs(1));
            });
            Self { rx, up }
        }
        pub fn poll(&self) -> Vec<Live> { self.rx.try_iter().collect() }
        pub fn connected(&self) -> bool { self.up.load(Ordering::Relaxed) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn btn(b: &str, down: bool) -> Live { Live::Btn { b: b.into(), down, action: "Click Right".into() } }

    #[test]
    fn protocol_roundtrip_and_garbage() {
        for e in [btn("Left", true), btn("WheelUp", false), Live::Profile("Meu perfil com espaços".into()),
                  Live::Btn { b: "X1".into(), down: true, action: String::new() }] {
            assert_eq!(Live::decode(&e.encode()).unwrap(), e);
        }
        assert_eq!(Live::decode(&Live::Lock(true).encode()), Some(Live::Lock(true)));
        assert_eq!(Live::decode(&Live::Lock(false).encode()), Some(Live::Lock(false)));
        assert_eq!(Live::decode(&Live::Reload(true).encode()), Some(Live::Reload(true)));
        assert_eq!(Live::decode(&Live::Reload(false).encode()), Some(Live::Reload(false)));
        assert_eq!(Live::Profile("a\nb".into()).encode(), "P a b\n");                    // quebra de linha não vaza para o protocolo
        for bad in ["", "B", "B Left", "B Left 2 x", "Z foo", "B Left x y"] { assert_eq!(Live::decode(bad), None, "{bad:?}"); }
    }

    #[test]
    fn pulse_lights_while_held_shows_fast_taps_and_fades() {
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        let mut p = Pulses::default();
        assert_eq!(p.level("Left", t), 0.0);
        p.apply_at(&btn("Left", true), ms(0));
        assert_eq!(p.level("Left", ms(5000)), 1.0);                                      // apertado: aceso o tempo todo
        p.apply_at(&btn("Left", false), ms(10));                                         // toque de 10 ms
        assert_eq!(p.level("Left", ms(100)), 1.0);                                       // ainda visível (mínimo 120 ms)
        let mid = p.level("Left", ms(120 + 175));
        assert!((mid - 0.5).abs() < 0.01, "{mid}");                                      // metade do fade
        assert_eq!(p.level("Left", ms(120 + 350)), 0.0);
        assert!(p.active(ms(200)) && !p.active(ms(1000)));
        p.apply_at(&Live::Profile("x".into()), ms(0));                                   // eventos de perfil não acendem nada
        assert_eq!(p.level("Right", ms(0)), 0.0);
    }

    #[cfg(unix)]
    #[test]
    fn client_receives_lines_and_reconnects() {
        use std::io::Write;
        use std::os::unix::net::UnixListener;
        let path = std::env::temp_dir().join(format!("exoinput-live-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        std::env::set_var("EXOINPUT_SOCK", &path);
        let srv = UnixListener::bind(&path).unwrap();
        let c = Client::start(|| {});
        let (mut s, _) = srv.accept().unwrap();
        s.write_all(Live::Profile("Firefox".into()).encode().as_bytes()).unwrap();
        s.write_all(btn("Left", true).encode().as_bytes()).unwrap();
        let mut got = vec![];
        for _ in 0..100 { got.extend(c.poll()); if got.len() >= 2 { break; } std::thread::sleep(Duration::from_millis(20)); }
        assert_eq!(got, vec![Live::Profile("Firefox".into()), btn("Left", true)]);
        assert!(c.connected());
        drop(s);                                                                         // daemon caiu
        for _ in 0..100 { if !c.connected() { break; } std::thread::sleep(Duration::from_millis(20)); }
        assert!(!c.connected());
        let (mut s2, _) = srv.accept().unwrap();                                         // voltou: o cliente reconecta sozinho
        s2.write_all(btn("X1", true).encode().as_bytes()).unwrap();
        let mut got = vec![];
        for _ in 0..100 { got.extend(c.poll()); if !got.is_empty() { break; } std::thread::sleep(Duration::from_millis(20)); }
        assert_eq!(got, vec![btn("X1", true)]);
        let _ = std::fs::remove_file(&path);
    }
}
