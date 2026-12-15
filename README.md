# xmbc-rs

Clone do X-Mouse Button Control para Linux (X11 e Wayland): daemon (`xmbc`), editor gráfico (`xmbc-gui`) e editor no terminal (`xmbc-tui`). Crates: `core` (motor), `linux` (daemon evdev/uinput), `gui` (egui), `tui` (ratatui).

## Instalar

Três jeitos. Em todos, o daemon precisa de acesso ao `/dev/input` e `/dev/uinput`: `sudo usermod -aG input $USER`, relogar, e depois `systemctl --user enable --now xmbc` (precisa do serviço e da regra udev, que só o pacote Arch instala; nos outros veja `packaging/`).

**1. AppImage** (qualquer distro x86_64 com glibc recente; libGL, Wayland e xkbcommon vêm do sistema)
```sh
chmod +x xmbc-x86_64.AppImage
./xmbc-x86_64.AppImage              # abre a GUI
./xmbc-x86_64.AppImage tui          # abre a TUI
./xmbc-x86_64.AppImage daemon       # roda o daemon (usa ~/.config/xmbc/config.toml)
```
O AppImage não instala a regra udev nem o serviço; para o daemon como serviço use o pacote Arch ou copie `packaging/99-xmbc-uinput.rules` e `packaging/xmbc.service`. Para gerar o seu: `sh packaging/appimage/build.sh` (saída em `dist/`).

**2. Pacote Arch** (instala GUI, TUI, daemon, ícone, regra udev, serviço e a extensão do GNOME)
```sh
git clone https://github.com/skylerzzzzzzzzzzzz/xmbc-rs && cd xmbc-rs/packaging/arch
makepkg -si
```

**3. `git clone` e compilar** (precisa de Rust/cargo)
```sh
git clone https://github.com/skylerzzzzzzzzzzzz/xmbc-rs && cd xmbc-rs
cargo build --release -p xmbc-linux -p xmbc-gui -p xmbc-tui
# binários em target/release/: xmbc-linux (daemon), xmbc-gui, xmbc-tui
./target/release/xmbc-gui                                # a GUI abre ~/.config/xmbc/config.toml
./target/release/xmbc-linux ~/.config/xmbc/config.toml   # daemon
```

## Linux

- Config em `~/.config/xmbc/config.toml`. Por perfil: `[default.scroll]` (`invert`, `invert_h`, `lines`) e `[default.opts]` (`mouse_speed`, `ignore_v_ms`, `ignore_h_ms`, `swap_buttons`, `run_command`); a GUI edita nas abas Rolagem e Opções. Visual (cores, fonte, janela, TUI): `~/.config/xmbc/theme.toml`, veja `docs/look.md`.
- Perfil por janela: X11 (`xdotool`), sway, Hyprland, KDE Wayland (`kdotool`) e GNOME Wayland (extensão em `gnome-extension/`).
- `profile_by = "cursor"` (no topo do TOML) escolhe o perfil pela janela sob o cursor, como o XMBC do Windows; o padrão é `"focus"`. Cursor: Hyprland (testado) e X11 (não testado); nos outros usa a janela em foco.
- Como serviço systemd de usuário, o daemon precisa herdar o ambiente da sessão: `HYPRLAND_INSTANCE_SIGNATURE` (Hyprland), `KDE_SESSION_VERSION=6` (kdotool), `WAYLAND_DISPLAY`. Se faltar, o perfil por janela cai no Default. Importe com `systemctl --user import-environment` (ou `dbus-update-activation-environment --systemd`) no início da sessão.
