# xmbc-rs

An [X-Mouse Button Control](https://www.highrez.co.uk/downloads/XMouseButtonControl.htm) clone for Linux (X11 and Wayland): a daemon (`xmbc`), a graphical editor (`xmbc-gui`) and a terminal editor (`xmbc-tui`).

Per-application profiles, 5 layers, chording, "button held" sequences, wheel remapping, and per-profile scrolling and mouse options. Behaviour is matched against the real XMBC by black-box measurement; see `docs/xmbc-observed-behaviour.md` for what was measured and `PROGRESS.md` for what is tested.

## Install

Three ways. With all of them the daemon needs access to `/dev/input` and `/dev/uinput`: `sudo usermod -aG input $USER`, log out and in, then `systemctl --user enable --now xmbc`. The service and the udev rule are installed by the Arch package only; for the others see `packaging/`.

**1. AppImage** (any x86_64 distro with a recent glibc; libGL, Wayland and xkbcommon come from the system)
```sh
chmod +x xmbc-x86_64.AppImage
./xmbc-x86_64.AppImage              # opens the GUI
./xmbc-x86_64.AppImage tui          # opens the TUI
./xmbc-x86_64.AppImage daemon       # runs the daemon (uses ~/.config/xmbc/config.toml)
```
The AppImage installs neither the udev rule nor the service. To run the daemon as a service use the Arch package, or copy `packaging/99-xmbc-uinput.rules` and `packaging/xmbc.service`. To build your own: `sh packaging/appimage/build.sh` (output in `dist/`).

**2. Arch package** (installs GUI, TUI, daemon, icon, udev rule, service and the GNOME extension)
```sh
git clone https://github.com/skylerzzzzzzzzzzzz/xmbc-rs && cd xmbc-rs/packaging/arch
makepkg -si
```

**3. `git clone` and build** (needs Rust/cargo)
```sh
git clone https://github.com/skylerzzzzzzzzzzzz/xmbc-rs && cd xmbc-rs
cargo build --release -p xmbc-linux -p xmbc-gui -p xmbc-tui
# binaries in target/release/: xmbc-linux (daemon), xmbc-gui, xmbc-tui
./target/release/xmbc-gui                                # the GUI opens ~/.config/xmbc/config.toml
./target/release/xmbc-linux ~/.config/xmbc/config.toml   # daemon
```

## Using it

- **Config** is `~/.config/xmbc/config.toml`. Per profile: `[default.scroll]` (`invert`, `invert_h`, `lines`) and `[default.opts]` (`mouse_speed`, `ignore_v_ms`, `ignore_h_ms`, `swap_buttons`, `run_command`). The GUI edits them in the Scrolling and Options tabs. In the GUI, the `⋮` menu next to *Add* copies, deletes and reorders profiles and saves or loads a single profile as a file.
- **Look** (colors, font, window, TUI) is `~/.config/xmbc/theme.toml`, an Alacritty-style file that the app never overwrites. Settings → *Open theme.toml* creates it from a commented template and opens it. See `docs/look.md`.
  - Themes (Default, Material 3, Matugen, GTK, Qt/KDE) change **only colors and the font**. Layout (sidebar width, corner radius, opacity, TUI border) changes only in `theme.toml`.
  - The whole app uses one font size. Settings has a scale slider (75–200%).
  - The TUI is a subtheme: it takes the colors of the chosen theme and your terminal's font.
- **Per-window profile**: X11 (`xdotool`), sway, Hyprland, KDE Wayland (`kdotool`) and GNOME Wayland (extension in `gnome-extension/`).
- `profile_by = "cursor"` (top of the TOML) picks the profile from the window under the cursor, like XMBC on Windows. The default is `"focus"`. Cursor mode: Hyprland (tested) and X11 (untested); elsewhere it falls back to the focused window.
- As a systemd user service the daemon must inherit the session environment: `HYPRLAND_INSTANCE_SIGNATURE` (Hyprland), `KDE_SESSION_VERSION=6` (kdotool), `WAYLAND_DISPLAY`. If one is missing, per-window profiles fall back to Default. Import them with `systemctl --user import-environment` (or `dbus-update-activation-environment --systemd`) at session start.
- **Scroll Lock** pauses XMBC (like the real one). `scroll_lock = "all"` (default) passes everything through, `"disabled"` only re-enables buttons mapped to *Disabled*, `"off"` ignores the key. The GUI and TUI show when it is on. The daemon watches keyboards read-only for this one key (it reads no other key).
- Absolute pointers (tablets, touch screens) are ignored by the daemon; only relative mice are remapped.

## Status

`PROGRESS.md` lists what is done and tested (`[x]`), written but not tested on real hardware (`[~]`) and missing (`[ ]`). `ROADMAP.md` has what comes next.
