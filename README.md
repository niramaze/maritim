# Maritim – Prototyp

Eigener maritimer Simulator in **Rust** mit der Engine **Bevy**.
Stand: Basis mit einem Motorboot auf offener See (Kieler Bucht, noch ohne Küste).

## Starten

```powershell
.\starten.ps1
```

Der erste Build hat auf diesem PC rund 55 Minuten gedauert (ganze Engine). Danach wird nur noch der eigene Code neu übersetzt, das dauert Sekunden.
`cargo run --release` würde alles noch einmal komplett bauen und lohnt sich erst für eine fertige Version.

Direkt nachts starten:

```powershell
$env:MARITIM_UHRZEIT = "22"; .\starten.ps1
```

## Steuerung

| Taste | Funktion |
|---|---|
| W / S (oder Pfeil hoch/runter) | Gas voraus / zurück |
| A / D (oder Pfeil links/rechts) | Ruder Backbord / Steuerbord |
| Leertaste | Leerlauf |
| R | Boot zurücksetzen |
| 0–6 | Seegang (Douglas-Skala) |
| N | Tageszeit: Mittag → Dämmerung → Nacht → Morgengrauen |
| T | Zeitraffer an/aus (1 Spielminute pro halbe Sekunde) |
| Esc | Einstellungen (Gamma-Regler für die Helligkeit, gespeichert in `einstellungen.txt`) |
| M | Seekarte: aus → Mini-Karte → Vollbild |
| Mausrad / Bild auf, Bild ab | Karte zoomen (im Vollbild zum Mauszeiger hin) |
| Linke Maustaste ziehen (Vollbild) | Karte verschieben |
| F | Karte folgt wieder dem Schiff |
| V | Ansicht: Verfolgerkamera ↔ Steuerstand (Ego-Ansicht mit Kartenplotter) |
| P | Am Steuerstand: Blick auf den Plotter und zurück |
| H | Anzeige: kompakt → ausführlich mit Hilfe → aus |

## Seekarte

Die Karte wird komplett aus offenen Daten erzeugt und erscheint an drei Stellen: Vollbild, Mini-Karte und Kartenplotter im Steuerstand.

- Tiefenzonen (0–2, 2–5, 5–10, 10–20, über 20 m) und Tiefenlinien aus EMODnet
- Küste, Molen, Seebrücken, Fahrwasser, Sperrgebiete, Ortsnamen aus OSM
- Tiefenzahlen (Lotungen) und Seezeichen mit Kennung nach INT 1 (z. B. „Fl(3)R.15s“)
- Eigenes Schiff mit Vorausrichtung, 6-Minuten-Kursvektor mit Minutenstrichen und gefahrener Spur
- Gradnetz, Maßstab, Position, Tiefe und Cursor-Peilung
- Nachts automatisch abgedunkelt

## Automatischer Test

Ein Skript drückt Tasten und speichert Bildschirmfotos (für die Entwicklung):

```powershell
$env:MARITIM_SHOT_DIR = "fotos"; $env:MARITIM_SCRIPT = "1:W+5;3:M;3.3:M;6:shot:karte;7:quit"; .\starten.ps1
```

Ideen für die nächsten Schritte: siehe [IDEEN.md](IDEEN.md).
| Maus ziehen | Kamera drehen |
| Mausrad | Zoom |
| C | Kamera zurücksetzen |

## Aufbau

| Datei | Inhalt |
|---|---|
| `src/ocean.rs` | Wellenmodell (Tiefwasser-Dispersion, Seegang → Wellenhöhe) und Wasseroberfläche |
| `src/boat.rs` | 6-DOF-Schiffsphysik: Auftrieb pro Rumpfpunkt, Längs-/Querwiderstand, Propeller, Ruder |
| `src/camera.rs` | Verfolgerkamera |
| `src/geo.rs` | Spielkoordinaten ↔ Breite/Länge |
| `src/hud.rs` | Anzeige |

Physik und Grafik nutzen dieselbe Wellenfunktion, das Boot liegt also genau auf der sichtbaren Welle.

## Fahrplan (Vorschlag)

1. **Welt-Kacheln + Floating Origin:** f64-Weltkoordinaten, Europa in Kacheln, nur die Umgebung geladen.
2. **Küsten und Wassertiefe:** ✅ OSM-Küstenlinie Kieler Förde (`tools/fetch_coast.py` → `assets/coast/kiel.coast`, im Spiel `src/coast.rs`). ✅ Echte Wassertiefen und Landhöhen von EMODnet Bathymetry (`tools/fetch_depth.py` → `assets/coast/kiel.depth`, ~70 × 115 m Raster). Offen: feineres Gelände an Land (Copernicus DEM 30 m), feinere Hafentiefen, Kaimauern und Molen.
3. **Seezeichen:** ✅ Tonnen, Baken, Leuchtfeuer, Leuchttürme, Dalben aus OpenSeaMap (`tools/fetch_seamarks.py` → `assets/coast/kiel.seamarks`, im Spiel `src/seamarks.rs`), Feuer blinken mit echter Kennung. Offen: Kollision mit Tonnen/Dalben, Unterwasser-Gefahren (Steine, Wracks), Sektorenfeuer, Nachtmodus.
4. **Satelliten-Texturen:** Copernicus Sentinel-2 (frei nutzbar).
5. **Besserer Ozean:** FFT-Wellen (Tessendorf), JONSWAP-Spektrum, Gischt, Heckwelle, Flachwasser-Effekte.
6. **Binnenschifffahrt:** Flüsse, Strömung, Schleusen, Pegel.
7. **Weitere Schiffe** mit eigener Physik: Segelboot, Fähre, Frachter, Binnenschiff, Schlepper.
8. **Wetter und Gezeiten**, später optional aus echten Vorhersagedaten.
9. **KI-Verkehr** mit realistischen Routen.

## Lizenzen der Daten (wichtig fürs Veröffentlichen)

- **OpenStreetMap / OpenSeaMap:** ODbL. Namensnennung „© OpenStreetMap-Mitwirkende“ nötig; veränderte *Datenbanken* müssen unter ODbL bleiben.
- **EMODnet Bathymetry:** CC BY 4.0. Quellenangabe „EMODnet Bathymetry Consortium, EMODnet Digital Bathymetry (DTM)“ nötig (steht im HUD).
- **Copernicus (Sentinel, DEM), GEBCO:** frei nutzbar mit Quellenangabe.
- **Echte Schiffe:** Schiffstypen und Abmessungen sind frei. **Logos und Farbgebungen von Reedereien** sind Marken: Dafür eigene Fantasie-Reedereien verwenden oder Erlaubnis einholen.
