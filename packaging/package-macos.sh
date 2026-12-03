#!/usr/bin/env bash
# Build a universal (Apple silicon + Intel) app and DMG. Run on macOS from the repo root:
#   bash packaging/package-macos.sh 0.1.0
set -euo pipefail
VERSION="${1:?usage: package-macos.sh <version>}"
export MACOSX_DEPLOYMENT_TARGET=11.0

rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin

STAGE=target/macos-package
APP="$STAGE/Scene Sketches.app"
rm -rf "$STAGE"
mkdir -p "$APP/Contents/MacOS" dist
lipo -create -output "$APP/Contents/MacOS/scene-sketches" \
  target/aarch64-apple-darwin/release/scene-sketches \
  target/x86_64-apple-darwin/release/scene-sketches

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Scene Sketches</string>
  <key>CFBundleIdentifier</key><string>com.rtravel604.scenesketches</string>
  <key>CFBundleExecutable</key><string>scene-sketches</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
</dict></plist>
PLIST

# Ad-hoc signature: not trusted by Gatekeeper, but needed to run on Apple silicon
codesign --force --sign - "$APP"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "Scene Sketches" -srcfolder "$STAGE" -ov -format UDZO \
  "dist/SceneSketches-v$VERSION-macos-universal.dmg"
