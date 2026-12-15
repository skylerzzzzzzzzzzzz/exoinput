#!/bin/sh
# Gera dist/xmbc-<arch>.AppImage. Rodar na raiz do repositório: sh packaging/appimage/build.sh
# O AppImage leva só os 3 binários; libGL/Wayland/xkbcommon vêm do sistema (como em qualquer app egui).
# Build numa distro com glibc antiga roda em mais distros; construído no Arch exige glibc recente.
set -e
ARCH="$(uname -m)"
cargo build --release -p xmbc-linux -p xmbc-gui -p xmbc-tui
A=target/appimage/AppDir
rm -rf "$A"; mkdir -p "$A/usr/bin" dist
cp target/release/xmbc-linux "$A/usr/bin/xmbc"
cp target/release/xmbc-gui target/release/xmbc-tui "$A/usr/bin/"
cp packaging/xmbc.desktop packaging/xmbc.svg packaging/appimage/AppRun "$A/"
chmod +x "$A/AppRun"
TOOL=target/appimage/appimagetool
[ -x "$TOOL" ] || { curl -sSLfo "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"; chmod +x "$TOOL"; }
ARCH="$ARCH" "$TOOL" --appimage-extract-and-run "$A" "dist/xmbc-$ARCH.AppImage"
echo "pronto: dist/xmbc-$ARCH.AppImage"
