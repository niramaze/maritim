#!/usr/bin/env bash
# Startet Maritim unter Linux.
#   ./starten.sh                 schnelle Version (Release), wird bei Bedarf gebaut
#   ./starten.sh --entwickler    Entwickler-Version (schneller gebaut, etwas langsamer im Spiel)
#   MARITIM_REGION=zuerichsee ./starten.sh   in einer bestimmten Region
# Gebaut wird automatisch in der Distrobox "devbox" (tools/bauen.sh), gespielt auf dem Rechner selbst.
set -e
cd "$(dirname "$0")"
# Neue Schiffsphysik ausprobieren (sonst altes Fahrmodell)
if [ "$1" = "--physik-neu" ]; then
  shift
  export MARITIM_PHYSIK=neu
fi
if [ "$1" = "--entwickler" ]; then
  shift
  tools/bauen.sh >/dev/null || { echo "Bauen fehlgeschlagen - siehe build.log"; exit 1; }
  exec target/debug/maritim "$@"
fi
# Release neu bauen, wenn Quelltext neuer ist als das Programm
if [ ! -x target/release/maritim ] || [ -n "$(find src Cargo.toml -newer target/release/maritim -print -quit)" ]; then
  echo "Baue die schnelle Version (beim ersten Mal einige Minuten) ..."
  tools/bauen.sh --release >/dev/null || { echo "Bauen fehlgeschlagen - siehe build.log"; exit 1; }
fi
exec target/release/maritim "$@"
