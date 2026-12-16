#!/bin/sh
# Instala o ícone e o .desktop só para o seu usuário. No Wayland o app NÃO consegue definir o ícone da própria janela
# (o winit ignora): o KDE/GNOME o acham pelo .desktop com o mesmo nome do app_id ("exoinput"). Sem isto aparece o "W" genérico.
# Uso: packaging/install-desktop.sh [caminho/do/exoinput-gui]
set -e
d=$(cd "$(dirname "$0")" && pwd); data=${XDG_DATA_HOME:-$HOME/.local/share}
bin=${1:-$(command -v exoinput-gui || echo /usr/local/bin/exoinput-gui)}
install -Dm644 "$d/exoinput.svg" "$data/icons/hicolor/scalable/apps/exoinput.svg"
mkdir -p "$data/applications"
sed "s|^Exec=.*|Exec=$bin|" "$d/exoinput.desktop" > "$data/applications/exoinput.desktop"
rm -f "$data/icons/hicolor/scalable/apps/xmbc.svg" "$data/applications/xmbc.desktop"   # restos do nome antigo
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" 2>/dev/null || true
echo "ok: $data/applications/exoinput.desktop (Exec=$bin)"
