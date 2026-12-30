#!/bin/bash
# Arma OteaHub.app a partir de un binario. Uso: scripts/bundle.sh <binario> <destino.app>
set -e
cd "$(dirname "$0")/.."
BIN="$1"
APP="$2"
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/oteahub"

cp assets/oteahub.icns "$APP/Contents/Resources/oteahub.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>OteaHub</string>
  <key>CFBundleDisplayName</key><string>OteaHub</string>
  <key>CFBundleIdentifier</key><string>com.otea.oteahub</string>
  <key>CFBundleExecutable</key><string>oteahub</string>
  <key>CFBundleIconFile</key><string>oteahub</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>OTEA HUB usa el micrófono para que Claude Code transcriba lo que dictas (/voice).</string>
</dict>
</plist>
PLIST
