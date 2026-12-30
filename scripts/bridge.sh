#!/bin/bash
# Arma el tonycode.app puente, que instala y abre OteaHub.app. Uso: scripts/bridge.sh <OteaHub.app> <destino.app>
set -e
SRC="$1"
APP="$2"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$SRC/Contents/MacOS/oteahub" "$APP/Contents/MacOS/tonycode"
cp "$SRC/Contents/Resources/oteahub.icns" "$APP/Contents/Resources/tonycode.icns" 2>/dev/null || true
ditto "$SRC" "$APP/Contents/Resources/OteaHub.app"
sed -e 's/com\.otea\.oteahub/com.oswaldo.tonycode/' \
    -e 's/<string>OteaHub</<string>tonycode</' \
    -e 's/<string>oteahub</<string>tonycode</' "$SRC/Contents/Info.plist" > "$APP/Contents/Info.plist"
codesign --force --deep -s - "$APP"
