> **Status: Alpha-Phase** - fruehe Entwicklungsversion. Funktionen koennen fehlen, sich aendern oder fehlerhaft sein.
# Maritim – Prototyp

Eigener maritimer Simulator in **Rust** mit der Engine **Bevy** – aus echten, offenen Daten.
Stand: Motorboot in der echten **Kieler Förde** (Küste, Tiefen, Gelände, Satellitenbild, Gebäude, Seezeichen),
elektronische Seekarte mit **Europa-Übersicht**, Route, Peillinie und Flachwasser-Alarm.

## Starten

```powershell
.\starten.ps1          # Windows
```
```bash
./starten.sh            # Linux: schnelle Version, baut bei Bedarf selbst (Distrobox devbox)
./starten.sh --entwickler   # Entwickler-Version
```

Der erste Build dauert auf diesem PC sehr lange (ganze Engine, 30–60 Minuten). Danach wird nur noch der eigene Code neu übersetzt.
Auf dem Windows-Laptop (16 GB) baut Cargo mit höchstens 2 parallelen Prozessen – eingestellt in `../.cargo/config.toml` außerhalb des Projekts. Autotest: `tools/autotest.ps1` (Windows) bzw. `tools/autotest.sh` (Linux), Szenarien in `tools/szenarien.txt`.

Optionen über Umgebungsvariablen:

```powershell
$env:MARITIM_UHRZEIT = "22"; $env:MARITIM_DATUM = "21.06."; .\starten.ps1
```

## Steuerung

| Taste | Funktion |
|---|---|
| W / S | Gas voraus / zurück |
| A / D | Ruder Backbord / Steuerbord |
| Q / E | Bugstrahlruder Backbord / Steuerbord (große Schiffe, wirkt bei wenig Fahrt) |
| Leertaste | Leerlauf |
| R | Boot zurücksetzen |
| 0–6 | Seegang (Douglas-Skala) |
| N | Tageszeit: Mittag → Sonnenuntergang → Nacht → Sonnenaufgang (echter Sonnenstand) |
| T | Zeitraffer an/aus |
| V | Verfolgerkamera ↔ Steuerstand (Ego-Ansicht mit Kartenplotter, Kompass und Echolot) |
| L | Ton (Motor, Wasser) an/aus |
| P | Am Steuerstand: Blick auf den Plotter |
| Y | Wetter: klar → Dunst → Nebel → Regen |
| Z | Fernglas (7-fach) am Steuerstand oder zu Fuß |
| G | Aussteigen (Boot steht, Ufer/Steg höchstens 15 m entfernt) bzw. wieder einsteigen |
| Zu Fuß | W/S/A/D laufen, Shift rennen, Maus ziehen = umsehen; Stege, Molen, Kais und Land sind begehbar |
| Maus am Plotter | Tastenleiste klicken (Zoom +/−, Nord/Kurs oben, Folgen, Peillinie, Route löschen); aufs Kartenbild: Rechtsklick = Wegpunkt, ziehen = verschieben, Mausrad = Zoom |
| Maus ziehen / Mausrad / C | Kamera drehen / zoomen / zurücksetzen |
| H | Anzeige: kompakt → ausführlich mit Hilfe → aus |
| Esc | Einstellungen (Gamma-Regler, gespeichert in `einstellungen.txt`) |
| J | Auftragsbrett (annehmen mit F1–F4, F6, F7; X bricht ab) |
| B | Schiff wechseln (im Stillstand): Lotsenboot, Schlepper, Seenotretter, Zoll, Feuerlöschboot, Containerfeeder, Tanker, Fähre, Binnenschiff, Segelyacht |
| O | Radar 1,5 / 3 / 6 sm / aus |
| F5 / F9 | Spielstand speichern / laden (Position, Kurs, Datum, Uhrzeit, Route → `spielstand.txt`) |
| **Seekarte** | |
| K | Vollbild-Karte an/aus |
| M | Karte: aus → Mini-Karte → Vollbild |
| Mausrad / Bild auf, Bild ab | Zoomen (zum Mauszeiger hin), bis ganz Europa |
| Linke Maustaste ziehen | Karte verschieben |
| F | Karte folgt wieder dem Schiff |
| Rechtsklick | Wegpunkt setzen (Route) |
| Rücktaste / Entf | letzten Wegpunkt / ganze Route löschen |
| I | Peillinie + Messring zum Mauszeiger an/aus |
| U | Kurs oben ↔ Norden oben |
| , / . | Flachwasser-Alarm tiefer / höher stellen |
| **Europa** | |
| Klick in die Übersicht (Vollbild-Karte, herausgezoomt) | Ziel wählen: blauer Seepunkt (37 579 Seen ab 0,4 km²), grüne Region, eine Stelle im Meer oder (näher herangezoomt) ein Fluss/Kanal an Land |
| Enter | zum Ziel fahren – fehlt die Region, wird sie aus offenen Daten erzeugt (einige Minuten), dann Neustart dort |

## Seekarte

Die Karte wird komplett aus offenen Daten erzeugt und erscheint als Vollbild, Mini-Karte und auf dem Kartenplotter im Steuerstand.

- Europa-Übersicht (EMODnet, ~2 km) mit Meeresnamen und Städten; Detailkarte Kieler Förde
- Tiefenzonen und Tiefenlinien, Tiefenzahlen, Küste, Molen, Fahrwasser, Sperrgebiete, Ortsnamen
- Seezeichen mit Kennung nach INT 1, Unterwasser-Gefahren (Steine, Wracks, Hindernisse)
- Eigenes Schiff, Kursvektor, Spur, Gradnetz, Maßstab
- Route mit Kurs/Distanz je Etappe, nächster Wegpunkt mit Peilung, Distanz, Restzeit und Querablage
- Peillinie und Messring (EBL/VRM), Flachwasser-Alarm mit Vorausschau
- Nachts ECDIS-Nachtpalette (dunkler Grund, helle Schrift, Farben bleiben) – auch auf dem Plotter

## Automatischer Test

```powershell
$env:MARITIM_SHOT_DIR = "fotos"; $env:MARITIM_SCRIPT = "2:K;3:cursor:0.5,0.5;3.5:wheel:-10;6:shot:europa;7:quit"; .\starten.ps1
```

Befehle: Tasten (`W`, `K`, `ESC` …), `W+3` (halten), `shot:name`, `cursor:x,y`, `wheel:n`, `click:x,y`, `rclick:x,y`, `drag:x0,y0,x1,y1,dauer`, `goto:breite,länge,kurs`, `quit`.

## Regionen

Jedes Fahrgebiet liegt in `assets/regions/<id>/` (`region.txt` + Daten). Start in einer Region: `MARITIM_REGION=zuerichsee ./starten.sh`
oder im Spiel auf der Europa-Karte wählen (merkt sich `region_aktiv.txt`). Neue Region von Hand:

```bash
python3 tools/region_bauen.py tuerlersee "Türlersee" 47.250 8.470 47.300 8.530
```

Erzeugte Regionen und die Ferne (`--nur-fern`) liegen nur lokal (nicht im Git, jederzeit neu erzeugbar).
Flüsse mit Gefälle: `--pegel` (Wasserspiegel je Ort aus dem Gelände), z. B. `python3 tools/region_bauen.py loreley "Mittelrhein (Loreley)" 50.10 7.66 50.20 7.80 --pegel`.
Seenkatalog: `tools/europa_katalog.py` (HydroLAKES). Alle `fetch_*`-Werkzeuge arbeiten mit `MARITIM_REGION=<id>`.

## Daten holen (nur nötig, wenn die Dateien in `assets/` fehlen)

| Werkzeug | Ergebnis |
|---|---|
| `tools/fetch_coast.py` | Küstenlinie Kiel (`kiel.coast`) |
| `tools/fetch_depth.py` | Wassertiefen (`kiel.depth`) |
| `tools/build_land.py` | Landhöhen 30 m (`kiel.land`) |
| `tools/fetch_satellite.py` + `tools/jpg_to_png.ps1` | Satellitenbild (`kiel_sat.png`) |
| `tools/fetch_seamarks.py` | Seezeichen und Gefahren (`kiel.seamarks`) |
| `tools/fetch_chartdata.py` | Kartenlinien und Orte (`kiel.chart`) |
| `tools/fetch_buildings.py` | Gebäude, Fährrouten, Landnutzung (`kiel.world`) |
| `tools/fetch_europe.py`, `tools/fetch_europe_places.py` | Europa-Übersicht |

## Weitere Dateien

- [IDEEN.md](IDEEN.md) – Ideenliste (freigegeben, wird der Reihe nach abgearbeitet)
- [FEHLER.md](FEHLER.md) – Fehlerprotokoll mit Ursachen und Regeln, damit sich nichts wiederholt

## Lizenzen der Daten (Pflichtangaben beim Veröffentlichen)

- **OpenStreetMap / OpenSeaMap:** © OpenStreetMap-Mitwirkende, ODbL 1.0 (Küste, Seezeichen, Gebäude, Kartenlinien, Orte).
- **EMODnet Bathymetry:** EMODnet Bathymetry Consortium, EMODnet Digital Bathymetry (DTM), CC BY 4.0.
- **Copernicus DEM GLO-30:** © DLR e.V. 2010–2014 und © Airbus Defence and Space GmbH 2014–2018, bereitgestellt im Rahmen von COPERNICUS durch die Europäische Union und die ESA.
- **Satellitenbild:** „Sentinel-2 cloudless 2016“ von EOX IT Services GmbH (enthält modifizierte Copernicus-Sentinel-Daten 2016), CC BY 4.0 – https://s2maps.eu
- **Luftbilder (DOP20) Küstenkacheln Kieler Förde:** © GeoBasis-DE/LVermGeo SH/CC BY 4.0 (`tools/fetch_dop.py`).
- **Schrift Noto Sans:** © The Noto Project Authors, SIL Open Font License 1.1 (`assets/fonts/OFL.txt`).
- **Seenkatalog:** HydroLAKES v1.0 (Messager et al. 2016), CC BY 4.0.
- **Seetiefen Zürichsee:** swissBATHY3D © swisstopo.
- **Echte Schiffe:** Typen und Abmessungen sind frei; Logos und Farben von Reedereien sind Marken – dafür eigene Fantasie-Reedereien.

## Datenquellen

Die Spieldaten werden aus offenen Quellen erzeugt (Skripte in `tools/`):

- Kuesten, Gebaeude, Seezeichen: (c) OpenStreetMap-Mitwirkende, ODbL - https://www.openstreetmap.org/copyright
- Gelaende: Copernicus DEM GLO-30, (c) DLR e.V. / Airbus, bereitgestellt im Rahmen von Copernicus
- Wassertiefen: EMODnet Bathymetry Consortium (CC BY 4.0)
- Satellitenbild: Sentinel-2 cloudless by EOX IT Services GmbH - https://s2maps.eu (enthaelt veraenderte Copernicus-Sentinel-Daten, CC BY-NC-SA 4.0)
- Luftbilder: Landesamt fuer Vermessung und Geoinformation Schleswig-Holstein (dl-de/by-2.0)
- Schrift: Noto Sans (SIL Open Font License, siehe `assets/fonts/OFL.txt`)

Diese Daten unterliegen ihren eigenen Lizenzen; die PolyForm-Lizenz gilt fuer den eigenen Code.
## Lizenz

Copyright (c) 2026 Nico Mazenauer ([niramaze](https://github.com/niramaze)).

Freigegeben unter der **PolyForm Noncommercial License 1.0.0** ([LICENSE.md](LICENSE.md)):

- Forken und verwenden ist frei erlaubt.
- Namensnennung mit Verweis auf dieses Repository ist Pflicht: https://github.com/niramaze/maritim
- Keine kommerzielle Nutzung.

Die Datei [NOTICE](NOTICE) muss bei jeder Weitergabe mitgegeben werden.