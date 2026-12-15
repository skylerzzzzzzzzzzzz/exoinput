//! Lista de apps gráficos em execução, para o seletor de janela.
use crate::WindowInfo;

/// Processos do usuário atual cujo /proc/<pid>/environ tem WAYLAND_DISPLAY= ou DISPLAY=, sem duplicar comm.
/// shortcut: `class` fica vazio (não há como obtê-la via /proc; exigiria compositor/X11), e só Linux; outros SOs retornam vazio.
#[cfg(target_os = "linux")]
pub fn running_gui_apps() -> Vec<WindowInfo> {
    use std::os::unix::fs::MetadataExt;
    let me = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(u32::MAX);
    let mut names = std::collections::BTreeSet::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let p = e.path();
        // environ de outro usuário não é legível: o filtro por uid evita ruído, erros de leitura são ignorados
        if e.file_name().to_string_lossy().parse::<u32>().is_err() || std::fs::metadata(&p).map(|m| m.uid()) .ok() != Some(me) { continue; }
        let Ok(env) = std::fs::read(p.join("environ")) else { continue };
        if env.split(|b| *b == 0).any(|v| v.starts_with(b"WAYLAND_DISPLAY=") || v.starts_with(b"DISPLAY=")) {
            if let Ok(c) = std::fs::read_to_string(p.join("comm")) { names.insert(c.trim().to_string()); }
        }
    }
    names.into_iter().map(|process| WindowInfo { process, ..Default::default() }).collect()
}

#[cfg(not(target_os = "linux"))]
pub fn running_gui_apps() -> Vec<WindowInfo> { Vec::new() }

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn no_duplicates() {
        let v = super::running_gui_apps();
        let mut n: Vec<_> = v.iter().map(|w| &w.process).collect();
        n.dedup();
        assert_eq!(n.len(), v.len());
    }
}
