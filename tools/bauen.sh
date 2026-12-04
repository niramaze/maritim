#!/usr/bin/env bash
# Baut Maritim auf dem Linux-PC (Bazzite) in der Distrobox "devbox" (dort sind die Entwickler-Pakete).
# Aufruf:  tools/bauen.sh            -> cargo build
#          tools/bauen.sh test       -> cargo test
#          tools/bauen.sh --release  -> cargo build --release
# Ausgabe zusaetzlich in build.log (Regel 16).
cd "$(dirname "$0")/.."
if [ "$1" = "test" ]; then shift; CMD="cargo test $*"; else CMD="cargo build $*"; fi
if command -v distrobox >/dev/null && [ ! -f /run/.containerenv ]; then
  distrobox enter devbox -- bash -lc "cd '$PWD' && . ~/.cargo/env 2>/dev/null; $CMD" 2>&1 | tee build.log
else
  . ~/.cargo/env 2>/dev/null; $CMD 2>&1 | tee build.log
fi
exit "${PIPESTATUS[0]}"
