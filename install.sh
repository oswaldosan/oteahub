#!/bin/bash
# Compila OteaHub y lo instala en ~/Applications/OteaHub.app
set -e
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/cargo" ]; then
    source "$HOME/.cargo/env"
  else
    echo "==> Rust no está instalado. Instalando rustup (perfil mínimo)..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    source "$HOME/.cargo/env"
  fi
fi

echo "==> Compilando (la primera vez tarda unos minutos)..."
cargo build --release

APP="$HOME/Applications/OteaHub.app"
echo "==> Creando $APP"
mkdir -p "$HOME/Applications"
./scripts/bundle.sh target/release/oteahub "$APP"

# Para que el app sepa dónde está el código fuente al actualizarse.
mkdir -p "$HOME/.oteahub"
pwd > "$HOME/.oteahub/source_dir"

# Si venías de tonycode, su app pasa a ser un puente que abre OteaHub.
if [ -d "$HOME/Applications/tonycode.app" ]; then
  ./scripts/bridge.sh "$APP" "$HOME/Applications/tonycode.app"
fi

echo "==> Listo: $APP"
if [ "$1" != "--no-open" ]; then open "$APP"; fi
