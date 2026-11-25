#!/usr/bin/env bash
# Startet Maritim unter Linux (baut vorher neu, falls Code geaendert wurde).
set -e
cd "$(dirname "$0")"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
exec cargo run "$@"
