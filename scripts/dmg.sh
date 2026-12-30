#!/bin/bash
# Arma el instalador con acceso directo a Aplicaciones. Uso: scripts/dmg.sh <OteaHub.app> <destino.dmg>
set -e
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
ditto "$1" "$TMP/OteaHub.app"
ln -s /Applications "$TMP/Applications"
for i in 1 2 3; do # hdiutil falla a veces con "Resource busy"
  hdiutil create -volname "OTEA HUB" -srcfolder "$TMP" -fs HFS+ -format UDZO -ov "$2" && exit 0
  sleep 3
done
exit 1
