#!/usr/bin/env bash
# Build a .deb installer and a .tar.gz. Run on Ubuntu/Debian x86_64 from the repo root:
#   bash packaging/package-linux.sh 0.1.0
set -euo pipefail
VERSION="${1:?usage: package-linux.sh <version>}"

[ -n "${SKIP_BUILD:-}" ] || cargo build --release --locked

STAGE=target/linux-package
ROOT="$STAGE/deb"
NAME="SceneSketches-v$VERSION-linux-x86_64"
rm -rf "$STAGE"
mkdir -p "$ROOT/DEBIAN" "$STAGE/$NAME" dist
chmod 755 "$ROOT" "$ROOT/DEBIAN"

install -Dm755 target/release/scene-sketches "$ROOT/usr/bin/scene-sketches"
mkdir -p "$ROOT/usr/share/applications"
cat > "$ROOT/usr/share/applications/scene-sketches.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Scene Sketches
Comment=Storyboard and animatic app
Exec=scene-sketches
Terminal=false
Categories=Graphics;
DESKTOP

cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: scene-sketches
Version: $VERSION
Architecture: amd64
Maintainer: rtravel604-art
Depends: libc6 (>= 2.39), libgcc-s1, libasound2t64 | libasound2, libx11-6, libxi6, libgl1, libwayland-client0, fonts-dejavu-core
Recommends: xdg-desktop-portal-gtk | zenity, ffmpeg
Section: graphics
Priority: optional
Description: Storyboard and animatic app
CONTROL

dpkg-deb --root-owner-group --build "$ROOT" "dist/$NAME.deb"
install -m755 target/release/scene-sketches "$STAGE/$NAME/scene-sketches"
tar -C "$STAGE" -czf "dist/$NAME.tar.gz" "$NAME"
