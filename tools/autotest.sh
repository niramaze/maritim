#!/usr/bin/env bash
# Automatischer Gesamttest mit Bildschirmfotos (Linux-Gegenstueck zu autotest.ps1).
# Aufruf:  tools/autotest.sh            (alle Szenarien)
#          tools/autotest.sh europa     (nur ein Szenario)
# Fotos landen in fotos/<szenario>/, Ausgabe in fotos/<szenario>/log.txt und fehler.txt
NUR="${1:-}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
TARGET="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"
EXE="$TARGET/debug/maritim"
[ -x "$EXE" ] || { echo "maritim fehlt - erst bauen (cargo build)"; exit 1; }

while IFS= read -r zeile; do
  [[ "$zeile" =~ ^[[:space:]]*([a-z_]+)[[:space:]]*=[[:space:]]*(.+[^[:space:]])[[:space:]]*$ ]] || continue
  name="${BASH_REMATCH[1]}"; skript="${BASH_REMATCH[2]}"
  [ -n "$NUR" ] && [ "$name" != "$NUR" ] && continue
  dir="$ROOT/fotos/$name"; mkdir -p "$dir"
  echo "== $name =="
  MARITIM_SHOT_DIR="$dir" MARITIM_SCRIPT="$skript" MARITIM_UHRZEIT="12.5" MARITIM_DATUM="21.06." \
    timeout 180 "$EXE" >"$dir/log.txt" 2>"$dir/fehler.txt" || { rc=$?; [ $rc -eq 124 ] && echo "  haengt -> beendet"; }
  echo "  Fotos: $(ls "$dir"/*.png 2>/dev/null | wc -l)"
  grep -iE "panic|ERROR" "$dir/fehler.txt" | head -5
done < "$ROOT/tools/szenarien.txt"
