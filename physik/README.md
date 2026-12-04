# Maritim Physik

> **Status: Alpha-Phase** - Teil des Spiels [Maritim](https://github.com/niramze/maritim).

Schiffsphysik in Rust fuer den Simulator Maritim: Hydrostatik, Seegang, Widerstand, Wind, Stroemung, Flachwasser, Manoevrieren, Antrieb und Kollision. Keine externen Abhaengigkeiten.

Version 0.4.1 (Dezember 2026). Stand, Quellen, Schätzungen und bekannte Mängel: [PHYSIK.md](PHYSIK.md).

```bash
cargo test --release
```

Die meisten Tests und Beispiele lesen die Schiffspläne aus `../Bootsplaene/daten/` (im Spiel-Repo unter `assets/plaene/`).
Ohne diesen Ordner laufen nur die Tests ohne Pläne.
## Lizenz

Copyright (c) 2026 Nico Mazenauer ([niramze](https://github.com/niramze)).

Freigegeben unter der **PolyForm Noncommercial License 1.0.0** ([LICENSE.md](LICENSE.md)):

- Forken und verwenden ist frei erlaubt.
- Namensnennung mit Verweis auf dieses Repository ist Pflicht: https://github.com/niramze/maritim-physik
- Keine kommerzielle Nutzung.

Die Datei [NOTICE](NOTICE) muss bei jeder Weitergabe mitgegeben werden.