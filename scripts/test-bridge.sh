#!/bin/bash
# Repite en un HOME vacío lo que hace el actualizador de tonycode y revisa que quede OteaHub con los datos.
set -e
ZIP="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
export HOME="$(mktemp -d)" OTEAHUB_NO_OPEN=1
mkdir -p "$HOME/Applications" "$HOME/.tonycode/bots/b1"
printf 'term_theme = "tonycode"\n\n[[bots]]\nid = "b1"\nname = "Lead"\naccount = "work"\nsession_id = "b1"\n' > "$HOME/.tonycode/tonycode.toml"
echo /tmp/fuente > "$HOME/.tonycode/source_dir"
ditto -x -k "$ZIP" "$HOME/x"
mv "$HOME/x/tonycode.app" "$HOME/Applications/tonycode.app"
codesign --verify --deep "$HOME/Applications/tonycode.app"

"$HOME/Applications/tonycode.app/Contents/MacOS/tonycode"
test -x "$HOME/Applications/OteaHub.app/Contents/MacOS/oteahub"
codesign --verify --deep "$HOME/Applications/OteaHub.app"
cmp "$HOME/.tonycode/tonycode.toml" "$HOME/.oteahub/oteahub.toml"
grep -q /tmp/fuente "$HOME/.oteahub/source_dir"

# Los hooks de sesiones abiertas antes del cambio llegan a la app nueva.
echo '{"hook_event_name":"Stop","last_assistant_message":"ok"}' | TONYCODE_CHAT=c1 "$HOME/Applications/tonycode.app/Contents/MacOS/tonycode" hook
grep -q '"chat":"c1"' "$HOME"/.oteahub/events/*.json
TONYCODE_BOT=b1 "$HOME/Applications/tonycode.app/Contents/MacOS/tonycode" projects
echo "OK: tonycode pasa a OteaHub"
