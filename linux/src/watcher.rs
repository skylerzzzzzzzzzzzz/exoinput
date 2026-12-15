//! Janela em foco por shell-out. shortcut: spawn a cada poll (~150ms), trocar por x11rb/IPC persistente se pesar.
//! X11: xdotool. Wayland: sway, Hyprland e KDE (kdotool). GNOME/Wayland não expõe API -> None (cai no perfil Default).
use std::process::Command;
use xmbc_core::WindowInfo;

fn out(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
fn comm(pid: &str) -> String { std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default().trim().into() }

pub fn focused() -> Option<WindowInfo> {
    let has = |k: &str| std::env::var_os(k).is_some();
    if has("SWAYSOCK") {
        let t: serde_json::Value = serde_json::from_str(&out("swaymsg", &["-t", "get_tree"])?).ok()?;
        return find_sway(&t);
    }
    if has("HYPRLAND_INSTANCE_SIGNATURE") {
        let v: serde_json::Value = serde_json::from_str(&out("hyprctl", &["activewindow", "-j"])?).ok()?;
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        return Some(WindowInfo { process: comm(&v["pid"].to_string()), title: s("title"), class: s("class") });
    }
    if std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE")) && has("WAYLAND_DISPLAY") {
        let id = out("kdotool", &["getactivewindow"])?;
        return Some(WindowInfo {
            process: comm(&out("kdotool", &["getwindowpid", &id])?),
            title: out("kdotool", &["getwindowname", &id])?,
            class: out("kdotool", &["getwindowclassname", &id])?,
        });
    }
    if std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("GNOME")) && has("WAYLAND_DISPLAY") {
        // escrito pela extensão em gnome-extension/; None (-> Default) se não instalada ou sem janela em foco
        let f = format!("{}/xmbc-focus.json", std::env::var("XDG_RUNTIME_DIR").ok()?);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()?;
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        return Some(WindowInfo { process: comm(&v["pid"].to_string()), title: s("title"), class: s("class") });
    }
    let id = out("xdotool", &["getactivewindow"])?;
    Some(WindowInfo {
        process: comm(&out("xdotool", &["getwindowpid", &id])?),
        title: out("xdotool", &["getwindowname", &id]).unwrap_or_default(),
        class: out("xdotool", &["getwindowclassname", &id]).unwrap_or_default(),
    })
}

fn find_sway(n: &serde_json::Value) -> Option<WindowInfo> {
    if n["focused"] == true && n["pid"].is_number() {
        let class = n["app_id"].as_str().or(n["window_properties"]["class"].as_str()).unwrap_or("");
        return Some(WindowInfo { process: comm(&n["pid"].to_string()), title: n["name"].as_str().unwrap_or("").into(), class: class.into() });
    }
    ["nodes", "floating_nodes"].iter().filter_map(|k| n[k].as_array()).flatten().find_map(find_sway)
}
