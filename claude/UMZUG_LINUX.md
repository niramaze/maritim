# Umzug auf den Linux-PC

## Für Nico (ca. 5 Minuten)
1. Auf dem Linux-PC im Browser **onedrive.live.com** öffnen → Ordner **Maritim** → Datei
   **maritim-umzug.zip** herunterladen.
2. Terminal öffnen und eingeben (eine Zeile nach der anderen):
   ```bash
   mkdir -p ~/Maritim && cd ~/Maritim && unzip ~/Downloads/maritim-umzug.zip
   cd ~/Maritim/maritim && bash tools/linux_einrichten.sh
   ```
   Einmal das eigene Passwort eingeben (für die Systempakete). Der erste Build dauert 15–40 Minuten –
   du musst nicht danebensitzen.
3. Claude Code installieren und im Projektordner starten:
   ```bash
   curl -fsSL https://claude.ai/install.sh | bash
   cd ~/Maritim/maritim && claude
   ```
   Anmelden, dann einfach schreiben: **„Umzug fertig, weiter“** – den Rest übernimmt Claude
   (es liest `CLAUDE.md` automatisch). Für Sprache/Handy: in Claude Code `/remote-control` einschalten.

Fehlt `unzip`: die ZIP-Datei im Dateimanager mit Rechtsklick → „Hier entpacken“ nach `~/Maritim` entpacken.
Falls Schritt 2 nicht durchläuft: einfach Schritt 3 machen und Claude die Fehlermeldung zeigen lassen.

## Für Claude (neue Sitzung auf Linux)
1. `claude/gedaechtnis/*.md` lesen und ins eigene Gedächtnis übernehmen (Deutsch, wenig Nutzerarbeit,
   durcharbeiten, FEHLER.md). Den Eintrag zu den PC-Grenzen auf den Linux-PC (32 GB) anpassen.
2. Prüfen: `git status` sauber, `git log -1` = letzter Commit vom Laptop, `assets/dop/*.png` vorhanden (33 Kacheln).
   Fehlen die Luftbilder: `python3 tools/fetch_dop.py` lädt sie neu.
3. Falls `tools/linux_einrichten.sh` nicht lief oder abbrach: Pakete/Rust nachinstallieren
   (sudo nur über Nico), dann `cargo build` und `cargo test` (4 Tests müssen grün sein).
4. `tools/autotest.sh` (13 Szenarien) laufen lassen, Fotos ansehen. Unter Linux neu möglich:
   Wayland/X11-Fensterprobleme, kein Ton (ALSA/PipeWire), anderer Grafiktreiber → Fehler in FEHLER.md.
5. Grafikkarte mit `vulkaninfo --summary` prüfen; bei eigener Grafikkarte Luftbilder mit
   `MARITIM_LUFTBILD=1024` testen und ggf. als Standard setzen.
6. Dann weiter mit PLAN_HEUTE.md „Offen“: Instrumententafel auf `top: 78 px` testen
   (src/instruments.rs), Zürichsee-Umbau nach REGIONEN.md, Plotter-Menü.
7. Die alten Python-Rohdaten (`assets/raw/`, ~390 MB) sind nicht im Paket; sie liegen noch im
   OneDrive-Ordner und werden nur gebraucht, wenn Daten neu erzeugt werden (Werkzeuge laden sie sonst neu).
