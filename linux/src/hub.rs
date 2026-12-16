//! Servidor do socket de eventos ao vivo (ver `exoinput_core::live`). Falha ao abrir o socket nunca derruba o daemon.
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Mutex};
use exoinput_core::live::{sock_path, Live};

pub struct Hub { clients: Mutex<Vec<UnixStream>>, profile: Mutex<String>, lock: Mutex<bool> }

impl Hub {
    pub fn start() -> Arc<Hub> {
        let hub = Arc::new(Hub { clients: Mutex::new(vec![]), profile: Mutex::new(String::new()), lock: Mutex::new(false) });
        let path = sock_path();
        // socket de uma execução anterior (daemon morto) atrapalha o bind; um que ainda responde é outro daemon
        if path.exists() {
            if UnixStream::connect(&path).is_ok() { eprintln!("{}: já tem um daemon respondendo; eventos ao vivo desligados aqui", path.display()); return hub; }
            let _ = std::fs::remove_file(&path);
        }
        let l = match UnixListener::bind(&path) { Ok(l) => l, Err(e) => { eprintln!("{}: {e}; eventos ao vivo desligados", path.display()); return hub; } };
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)); // só o dono lê quais botões você aperta
        let h = hub.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                // não-bloqueante: um cliente travado perde a conexão em vez de atrasar o mouse
                if s.set_nonblocking(true).is_err() { continue; }
                let mut s = s;
                let p = h.profile.lock().unwrap().clone();
                if !p.is_empty() && s.write_all(Live::Profile(p).encode().as_bytes()).is_err() { continue; }
                if *h.lock.lock().unwrap() && s.write_all(Live::Lock(true).encode().as_bytes()).is_err() { continue; }
                h.clients.lock().unwrap().push(s);
            }
        });
        hub
    }

    /// Tem alguém ouvindo? (evita montar a mensagem à toa no caminho do mouse)
    pub fn active(&self) -> bool { !self.clients.lock().unwrap().is_empty() }

    pub fn send(&self, e: &Live) {
        let mut c = self.clients.lock().unwrap();
        if c.is_empty() { return; }
        let line = e.encode();
        c.retain_mut(|s| s.write_all(line.as_bytes()).is_ok());
    }

    /// Só envia (e guarda para quem conectar depois) quando o perfil muda.
    pub fn set_profile(&self, name: &str) {
        let mut p = self.profile.lock().unwrap();
        if *p != name { *p = name.into(); drop(p); self.send(&Live::Profile(name.into())); }
    }

    /// Estado do Scroll Lock: guardado para quem conectar depois e enviado a quem já está ouvindo.
    pub fn set_lock(&self, on: bool) { *self.lock.lock().unwrap() = on; self.send(&Live::Lock(on)); }
}
