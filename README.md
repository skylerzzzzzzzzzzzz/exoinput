# xmbc-rs

Clone do X-Mouse Button Control para Linux (X11 e Wayland). Crates: `core` (motor), `linux` (daemon evdev/uinput), `tui` (editor de config no terminal).

## Linux

- Arch: `cd packaging/arch && makepkg -si`, depois `sudo usermod -aG input $USER`, relogar e `systemctl --user enable --now xmbc`.
- Config em `~/.config/xmbc/config.toml`.
- Perfil por janela: X11 (`xdotool`), sway, Hyprland, KDE Wayland (`kdotool`) e GNOME Wayland (extensão em `gnome-extension/`).
- Como serviço systemd de usuário, o daemon precisa herdar o ambiente da sessão: `HYPRLAND_INSTANCE_SIGNATURE` (Hyprland), `KDE_SESSION_VERSION=6` (kdotool), `WAYLAND_DISPLAY`. Se faltar, o perfil por janela cai no Default. Importe com `systemctl --user import-environment` (ou `dbus-update-activation-environment --systemd`) no início da sessão.
