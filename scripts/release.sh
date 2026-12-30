#!/bin/bash
# Publica una versión: la anota, crea el tag y lo sube. GitHub Actions compila y publica. Uso: scripts/release.sh 0.3.0
set -e
cd "$(dirname "$0")/.."
V="${1#v}"
[[ "$V" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Uso: scripts/release.sh 0.3.0"; exit 1; }
[ "$(git rev-parse --abbrev-ref HEAD)" = "master" ] || { echo "Cambia a master primero"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Hay cambios sin guardar en git"; exit 1; }
git pull --ff-only --tags
if git rev-parse -q --verify "refs/tags/v$V" >/dev/null; then echo "v$V ya existe"; exit 1; fi

V="$V" perl -0pi -e 's/^version = "[^"]*"/version = "$ENV{V}"/m' Cargo.toml
V="$V" perl -0pi -e 's/(name = "oteahub"\nversion = ")[^"]*/$1$ENV{V}/' Cargo.lock
git diff --quiet || git commit -qam "Versión $V"
git tag -a "v$V" -m "OTEA HUB $V"
git push --atomic origin master "v$V"
echo "Listo. El release aparece en unos minutos: https://github.com/oswaldosan/oteahub/releases"
