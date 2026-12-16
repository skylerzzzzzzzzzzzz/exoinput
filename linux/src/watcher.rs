//! Janela em foco por shell-out. shortcut: spawn a cada poll (~150ms), trocar por x11rb/IPC persistente se pesar.
//! X11: xdotool. Wayland: sway, Hyprland e KDE (kdotool). GNOME/Wayland não expõe API -> None (cai no perfil Default).
use std::process::Command;
use exoinput_core::WindowInfo;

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
        let f = format!("{}/exoinput-focus.json", std::env::var("XDG_RUNTIME_DIR").ok()?);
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

/// Janela sob o cursor (perfil `profile_by = "cursor"`). Hyprland e X11; nos outros cai na janela em foco.
/// shortcut: 3 spawns de hyprctl por poll, trocar por socket2 do Hyprland se pesar.
pub fn at_cursor() -> Option<WindowInfo> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let j = |a: &[&str]| -> Option<serde_json::Value> { serde_json::from_str(&out("hyprctl", a)?).ok() };
        let (c, clients, mons) = (j(&["cursorpos", "-j"])?, j(&["clients", "-j"])?, j(&["monitors", "-j"])?);
        return Some(pick_hypr(&clients, &mons, (c["x"].as_f64()?, c["y"].as_f64()?)).unwrap_or_default()); // cursor fora de janela: perfil Default
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        // UNTESTED: WINDOW pode ser um filho sem _NET_WM_PID; nesse caso usa o foco.
        let loc = out("xdotool", &["getmouselocation", "--shell"])?;
        let id = loc.lines().find_map(|l| l.strip_prefix("WINDOW="))?;
        if let Some(pid) = out("xdotool", &["getwindowpid", id]) {
            return Some(WindowInfo {
                process: comm(&pid),
                title: out("xdotool", &["getwindowname", id]).unwrap_or_default(),
                class: out("xdotool", &["getwindowclassname", id]).unwrap_or_default(),
            });
        }
    }
    focused()
}

/// Entre as janelas visíveis que contêm o ponto: flutuante antes de tiled, depois a usada mais recentemente.
fn pick_hypr(clients: &serde_json::Value, mons: &serde_json::Value, (x, y): (f64, f64)) -> Option<WindowInfo> {
    let active: Vec<i64> = mons.as_array()?.iter().filter_map(|m| m["activeWorkspace"]["id"].as_i64()).collect();
    let inside = |c: &&serde_json::Value| {
        let (a, s) = (&c["at"], &c["size"]);
        let (l, t) = (a[0].as_f64().unwrap_or(f64::MAX), a[1].as_f64().unwrap_or(f64::MAX));
        c["mapped"] == true && c["hidden"] == false && active.contains(&c["workspace"]["id"].as_i64().unwrap_or(-1))
            && x >= l && x < l + s[0].as_f64().unwrap_or(0.0) && y >= t && y < t + s[1].as_f64().unwrap_or(0.0)
    };
    let v = clients.as_array()?.iter().filter(inside)
        .min_by_key(|c| (c["floating"] != true, c["focusHistoryID"].as_i64().unwrap_or(i64::MAX)))?;
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Some(WindowInfo { process: comm(&v["pid"].to_string()), title: s("title"), class: s("class") })
}

fn find_sway(n: &serde_json::Value) -> Option<WindowInfo> {
    if n["focused"] == true && n["pid"].is_number() {
        let class = n["app_id"].as_str().or(n["window_properties"]["class"].as_str()).unwrap_or("");
        return Some(WindowInfo { process: comm(&n["pid"].to_string()), title: n["name"].as_str().unwrap_or("").into(), class: class.into() });
    }
    ["nodes", "floating_nodes"].iter().filter_map(|k| n[k].as_array()).flatten().find_map(find_sway)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn c(class: &str, at: [i64; 2], size: [i64; 2], ws: i64, floating: bool, hist: i64) -> serde_json::Value {
        json!({"class": class, "title": "", "pid": 0, "at": at, "size": size, "workspace": {"id": ws}, "floating": floating,
               "mapped": true, "hidden": false, "focusHistoryID": hist})
    }
    #[test]
    fn hypr_picks_window_under_point() {
        let mons = json!([{"activeWorkspace": {"id": 1}}]);
        let cl = json!([
            c("tiled-old", [0, 0], [800, 600], 1, false, 5), c("tiled-recent", [0, 0], [800, 600], 1, false, 1),
            c("floating", [100, 100], [200, 200], 1, true, 9), c("other-ws", [0, 0], [800, 600], 2, false, 0), c("far", [900, 0], [100, 100], 1, false, 0)]);
        let at = |x, y| pick_hypr(&cl, &mons, (x, y)).map(|w| w.class);
        assert_eq!(at(150.0, 150.0).as_deref(), Some("floating"));        // flutuante vence o tiled sob ele
        assert_eq!(at(10.0, 10.0).as_deref(), Some("tiled-recent"));       // empate: o mais recente; outra workspace ignorada
        assert_eq!(at(950.0, 50.0).as_deref(), Some("far"));
        assert_eq!(at(850.0, 650.0), None);                                // fora de qualquer janela
    }
}
