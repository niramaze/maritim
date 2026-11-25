#!/usr/bin/env bash
# Einmalige Einrichtung des Linux-PCs fuer Maritim: Systempakete, Rust, erster Build, Rechentests.
# Aufruf im Projektordner:  bash tools/linux_einrichten.sh
# Braucht einmal das sudo-Passwort (fuer die Systempakete) - das gibt Nico selbst ein.
set -e
cd "$(dirname "$0")/.."

echo "== 1/4 Systempakete =="
if command -v apt-get >/dev/null; then
  sudo apt-get update
  sudo apt-get install -y build-essential pkg-config git curl python3 \
    libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev \
    libx11-dev libxcursor-dev libxrandr-dev libxi-dev mesa-vulkan-drivers vulkan-tools
elif command -v dnf >/dev/null; then
  sudo dnf install -y gcc gcc-c++ make pkgconf-pkg-config git curl python3 \
    alsa-lib-devel systemd-devel wayland-devel libxkbcommon-devel \
    libX11-devel libXcursor-devel libXrandr-devel libXi-devel mesa-vulkan-drivers vulkan-tools
elif command -v pacman >/dev/null; then
  sudo pacman -S --needed --noconfirm base-devel pkgconf git curl python \
    alsa-lib systemd-libs wayland libxkbcommon libx11 libxcursor libxrandr libxi vulkan-icd-loader vulkan-tools
elif command -v zypper >/dev/null; then
  sudo zypper install -y gcc gcc-c++ make pkg-config git curl python3 \
    alsa-devel libudev-devel wayland-devel libxkbcommon-devel \
    libX11-devel libXcursor-devel libXrandr-devel libXi-devel vulkan-tools
else
  echo "Unbekannte Distribution - Pakete bitte von Hand (siehe UMZUG_LINUX.md)"; exit 1
fi

echo "== 2/4 Rust =="
if ! command -v cargo >/dev/null && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
. "$HOME/.cargo/env"
rustc --version

echo "== 3/4 Grafik (Vulkan) =="
vulkaninfo --summary 2>/dev/null | grep -E "deviceName|driverName" || echo "vulkaninfo zeigt nichts - Grafiktreiber pruefen"

echo "== 4/4 Erster Build + Rechentests (dauert einmalig 15-40 min) =="
chmod +x starten.sh tools/autotest.sh
cargo build 2>&1 | tail -3
cargo test 2>&1 | tail -5
echo "Fertig. Starten: ./starten.sh   Gesamttest: tools/autotest.sh"
