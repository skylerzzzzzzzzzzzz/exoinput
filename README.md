# ExoInput

An [X-Mouse Button Control](https://www.highrez.co.uk/downloads/XMouseButtonControl.htm) alternative for Linux (X11 and Wayland): a daemon (`exoinput`), a graphical editor (`exoinput-gui`) and a terminal editor (`exoinput-tui`).

Per-application profiles, 5 layers, chording, "button held" sequences, wheel remapping, and per-profile scrolling and mouse options. Behaviour is matched against the real XMBC by black-box measurement; see `docs/xmbc-observed-behaviour.md` for what was measured and `PROGRESS.md` for what is tested.

## Install

On **Wayland the window icon comes from the `.desktop` file**, not from the program (winit 0.30 ignores it there), so without one you get the compositor's generic icon. The Arch package installs it; for a plain `cargo build` run `packaging/install-desktop.sh` (per-user, no root). The AppImage needs desktop integration (e.g. AppImageLauncher).

Three ways. With all of them the daemon needs access to `/dev/input` and `/dev/uinput`: `sudo usermod -aG input $USER`, log out and in, then `systemctl --user enable --now exoinput`. The service and the udev rule are installed by the Arch package only; for the others see `packaging/`.

**1. AppImage** (any x86_64 distro with a recent glibc; libGL, Wayland and xkbcommon come from the system): download `exoinput-x86_64.AppImage` from the [latest release](https://github.com/skylerzzzzzzzzzzzz/exoinput/releases) (`v0.2.1` is the latest).
```sh
chmod +x exoinput-x86_64.AppImage
./exoinput-x86_64.AppImage              # opens the GUI
./exoinput-x86_64.AppImage tui          # opens the TUI
./exoinput-x86_64.AppImage daemon       # runs the daemon (uses ~/.config/exoinput/config.toml)
```
The AppImage installs neither the udev rule nor the service. To run the daemon as a service use the Arch package, or copy `packaging/99-exoinput-uinput.rules` and `packaging/exoinput.service`. To build your own: `sh packaging/appimage/build.sh` (output in `dist/`).

**2. Arch package** (installs GUI, TUI, daemon, icon, udev rule, service and the GNOME extension)
```sh
git clone https://github.com/skylerzzzzzzzzzzzz/exoinput && cd exoinput/packaging/arch
makepkg -si
```
An AUR-ready `PKGBUILD` (builds from the GitHub release tarball, `.SRCINFO` included) is in `packaging/aur/`.

**3. `git clone` and build** (needs Rust/cargo)
```sh
git clone https://github.com/skylerzzzzzzzzzzzz/exoinput && cd exoinput
cargo build --release -p exoinput-linux -p exoinput-gui -p exoinput-tui
# binaries in target/release/: exoinput-linux (daemon), exoinput-gui, exoinput-tui
./target/release/exoinput-gui                                # the GUI opens ~/.config/exoinput/config.toml
./target/release/exoinput-linux ~/.config/exoinput/config.toml   # daemon
```

## Using it

- **Config** is `~/.config/exoinput/config.toml`. Per profile: `[default.scroll]` (`invert`, `invert_h`, `lines`) and `[default.opts]` (`mouse_speed`, `ignore_v_ms`, `ignore_h_ms`, `swap_buttons`, `run_command`). The GUI edits them in the Scrolling and Options tabs. In the GUI, the `⋮` menu next to *Add* copies, deletes and reorders profiles and saves or loads a single profile as a file.
- **Look** (colors, font, window, TUI) is `~/.config/exoinput/theme.toml`, an Alacritty-style file that the app never overwrites. Settings → *Open theme.toml* creates it from a commented template and opens it. See `docs/look.md`.
  - Themes (Default, Material 3, Matugen, GTK, Qt/KDE) change colors, the font and (in GTK/Qt) the corner radius. Material 3 and Matugen use the M3 components (tonal chips/buttons, switch with check, FAB, primary/secondary containers). GTK and Qt/KDE each have a two-way choice in Settings: **GTK** → `Adwaita` (stock GNOME palette and Adwaita Sans) or `GTK installed`; **Qt / KDE** → `Installed Qt` (qt6ct/qt5ct palette) or `Applied KDE` (`kdeglobals`). Typed as `gtk_source` / `qt_source` in `ui.toml`. Layout (sidebar width, opacity, TUI border) changes only in `theme.toml`.
  - The whole app uses one font size. Settings has a scale slider (75–200%); the window shrinks/grows with it, so the layout stays the same at 75% and 100%.
  - The TUI is a subtheme in the btop++ style: it takes the colors of the chosen theme and your terminal's font; box titles sit inside the border (`─┐Profiles┌`), keys and headers are highlighted.
- **Per-window profile**: X11 (`xdotool`), sway, Hyprland, KDE Wayland (`kdotool`) and GNOME Wayland (extension in `gnome-extension/`).
- `profile_by = "cursor"` (top of the TOML) picks the profile from the window under the cursor, like XMBC on Windows. The default is `"focus"`. Cursor mode: Hyprland (tested) and X11 (untested); elsewhere it falls back to the focused window.
- As a systemd user service the daemon must inherit the session environment: `HYPRLAND_INSTANCE_SIGNATURE` (Hyprland), `KDE_SESSION_VERSION=6` (kdotool), `WAYLAND_DISPLAY`. If one is missing, per-window profiles fall back to Default. Import them with `systemctl --user import-environment` (or `dbus-update-activation-environment --systemd`) at session start.
- **Scroll Lock** pauses XMBC (like the real one). `scroll_lock = "all"` (default) passes everything through, `"disabled"` only re-enables buttons mapped to *Disabled*, `"off"` ignores the key. The GUI and TUI show when it is on. The daemon watches keyboards read-only for this one key (it reads no other key).
- Touch screens and pens are ignored by the daemon. Mouse-like absolute pointers (e.g. a QEMU USB Tablet) are captured and mirrored through a virtual tablet, so they can be remapped too.

## License

Apache License 2.0 — see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE). Redistributions and derivative works must keep the copyright and NOTICE and credit the project as "based on ExoInput".

## Status

`PROGRESS.md` lists what is done and tested (`[x]`), written but not tested on real hardware (`[~]`) and missing (`[ ]`). `ROADMAP.md` has what comes next.
