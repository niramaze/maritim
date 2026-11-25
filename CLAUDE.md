# Maritim – Hinweise für Claude (wird automatisch gelesen)

Dieses Projekt ist am 25.11.2026 vom Windows-Schullaptop (16 GB) auf Nicos Linux-PC (32 GB) umgezogen.
Die bisherige Sitzung hat ihr Gedächtnis in `claude/gedaechtnis/` abgelegt – **zuerst lesen** und die
Einträge in dein eigenes Gedächtnis übernehmen. Danach `claude/UMZUG_LINUX.md` abarbeiten (Teil „Für Claude“).

## Wie Nico arbeiten möchte (verbindlich)
- **Antworten an Nico immer auf Deutsch** (auch Zusammenfassungen). Code-Kommentare und Doku ebenfalls Deutsch.
- **Nico so wenig Arbeit wie möglich machen.** Reihenfolge selbst entscheiden, nicht „was zuerst?“ fragen.
  „Geht nicht gibt's nicht“ – einen Weg finden. Nur echte Entscheidungen von Nico erfragen.
- **Durcharbeiten:** nach jeder Aufgabe selbst die nächste nehmen (IDEEN.md ist komplett freigegeben,
  PLAN_HEUTE.md „Offen“). Vorher kurz planen inkl. möglicher Fehler.
- **Fehlerprotokoll `FEHLER.md`:** jeden Fehler mit Ursache, Lösung und Regel eintragen; vor riskanten
  Schritten die Regeln lesen. Derselbe Fehler darf nie zweimal aus demselben Grund passieren.
- **Nicht festbeißen:** nach 2–3 ernsthaften Versuchen als „offen“ notieren und weitergehen.
- Nichts als fertig melden ohne Test: `cargo test` und `tools/autotest.sh` mit Bildschirmfotos ansehen.
- Nach jedem Abschnitt Git-Commit. Nie zwei Builds gleichzeitig.
- Nichts aus dem Steam-Vorbildspiel übernehmen (nur das Genre). Datenlizenzen im README nennen.

## Projekt
Eigener realistischer Schiffssimulator in Rust + Bevy 0.16 mit echten offenen Daten (OSM/OpenSeaMap,
EMODnet, Copernicus, DOP20 SH, swisstopo). Gebiet: Kieler Förde + Europa-Übersichtskarte; Zürichsee vorbereitet.
Prioritäten: 1. Seekarte/Plotter, 2. Fotorealismus, dann Spielinhalt (Aufträge, Euro, echte Schiffstypen).

- Stand und offene Punkte: `PLAN_HEUTE.md` (Abschnitt „Ergebnis heute“ / „Offen“), Ideen: `IDEEN.md`
- Regionen-Umbau (Zürichsee): `REGIONEN.md`
- Bedienung, Datenquellen, Lizenzen: `README.md`
- Koordinaten: Welt (x, z) mit −z = Norden; Karte = (x, −z); Kurs 0 = Nord, im Uhrzeigersinn (FEHLER.md Regel 19)

## Rechner
- Linux-PC: 32 GB RAM – die Spar-Einstellungen vom Laptop (jobs = 2, Luftbild 512 px, 20 000 Bäume,
  Grafikbudget ~300 MB) dürfen hier gelockert werden, **wenn** die Grafikkarte es hergibt (`vulkaninfo`).
  Zuerst messen, dann lockern, Ergebnis in FEHLER.md/PLAN festhalten.
- Rechnerspezifische Cargo-Einstellungen gehören in `../.cargo/config.toml` (außerhalb des Projekts).
