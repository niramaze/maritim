# Ideenliste – Maritim

**OK erteilt am 25.11.2026 („Ja, alles abarbeiten“).**
`[x]` = eingebaut (erst nach dem Autotest mit Bildschirmfotos gilt es als geprüft).

Alle Ideen an einem Ort. **Du gibst einmal das OK, danach arbeite ich die Liste selbstständig ab** – in der Reihenfolge unten (wichtigstes zuerst). Was du streichen willst, einfach sagen.

Grundsatz: Du sollst so wenig wie möglich selbst machen müssen. Daten, Werkzeuge, Tests und Bildschirmfotos erledige ich automatisch.

---

## Stufe 1 – Seekarte fertig ausbauen (höchste Priorität)

- [x] **Karte drehbar:** neben „Norden oben“ auch „Kurs oben“ (Head-up) wie auf echten Plottern
- [x] **Wegpunkte und Routen:** Klick in die Karte setzt Wegpunkte, Route mit Kurs/Distanz je Etappe, Anzeige „nächster Wegpunkt: Peilung, Distanz, Ankunftszeit“
- [x] **Peillinie und Messring (EBL/VRM):** Abstand und Richtung zu beliebigen Punkten messen
- [x] **Flachwasser-Alarm:** Warnung, wenn die Tiefe unter einen einstellbaren Wert fällt oder der Kursvektor auf flaches Wasser zeigt
- [x] **Gefahren in die Karte:** 791 Unterwasser-Steine, 47 Wracks, Hindernisse (schon in den OSM-Daten) als Kartensymbole, im Spiel als echte Grundberührung
- [x] **Sektorenfeuer** mit farbigen Sektoren in Karte und 3D (rot/grün/weiß je Richtung)
- [x] **Beschriftungen ohne Überlappung** (automatisches Ausweichen der Texte)
- [x] **Nachtpalette** wie bei ECDIS (dunkler Hintergrund statt nur abgedunkelt)
- [x] **Eigene Schrift mit Umlauten und Gradzeichen** (ä, ö, ü, °) für Karte und Anzeige
- [x] **Plotter-Menü** direkt auf dem Bildschirm im Steuerstand (Zoom-Tasten, Modi), mit der Maus bedienbar
- [ ] **Maßstabsabhängige Detailstufen** noch feiner (z. B. Hafendetails erst ab 1:5 000)
- [x] **Kompass und Echolot** als eigene Instrumente am Steuerstand

## Stufe 2 – Fotorealistische Welt

- [x] **Satellitenbilder** (Copernicus Sentinel-2, frei nutzbar) als Bodentextur an Land
- [x] **Feineres Gelände** an Land (Copernicus DEM, 30 m) statt EMODnet (~100 m)
- [x] **Gebäude aus OSM** (Grundriss + Höhe) – Kiel, Laboe, Friedrichsort, Holtenau, Leuchttürme in echter Form
- [x] **Kaimauern, Molen und Brücken in 3D** (Stege mit Planken/Pfählen, Molen, Kais; Brücken noch offen) (die Linien haben wir schon)
- [x] **Realistischer Ozean:** Heckwelle (Kelvin-Keil), Bugwelle, Schaumspur (FFT-Wellen, Gischt noch offen)
- [x] **Himmel:** physikalische Atmosphäre, Sterne (drehen mit der Sternzeit), Mond mit Phase und Mondlicht (Wolken noch offen)
- [x] **Echter Sonnenstand** nach Datum und Position
- [x] **Wetter:** Regen, Nebel, Dunst (Taste Y); Wind noch offen
- [x] **Vegetation:** Bäume und Wiesen nach OSM-Landnutzung
- [x] **Beleuchtete Stadt bei Nacht** (Fenster, Straßenlaternen, Hafenbeleuchtung)

## Stufe 3 – Schiffe und Fahrgefühl

- [x] **Kollision mit Tonnen, Dalben, Molen**
- [x] **Schiffsmodelle nach echten Vorbildern:** Segelboot, Fähre, Lotsenboot, Seenotrettungskreuzer, Schlepper, Frachter, Binnenschiff
- [x] **Bessere Rumpfphysik:** Gleitfahrt, Krängung in Kurven, Schiffsgröße beeinflusst Wellenverhalten
- [ ] **Anlegen:** Fender, Leinen festmachen, Bugstrahlruder
- [x] **Sitzende/stehende Ego-Ansicht** mit Fernglas (Z, 7-fach); Kopfbewegung noch offen
- [x] **Sound:** Motor, Wellen, Wind, Nebelhorn, Funk
- [ ] **Gamepad-/Lenkrad-Unterstützung**

## Stufe 4 – Leben auf dem Wasser

- [x] **KI-Schiffsverkehr** auf realistischen Routen (Fähren Kiel–Oslo/Göteborg, Fördefähren, Segler)
- [ ] **Kollisionsverhütungsregeln (KVR)** für den KI-Verkehr; Bewertung des eigenen Verhaltens
- [x] **AIS-Anzeige** auf dem Plotter (andere Schiffe mit Name, Kurs, Geschwindigkeit)
- [x] **Radar** am Steuerstand (berechnet aus Küste, Schiffen, Tonnen)
- [ ] **UKW-Funk** (Kanal 16, Hafenfunk, Schleusenanmeldung Kiel-Holtenau)
- [x] **Gezeiten und Strömung** – Flussströmung aus dem Pegelgefälle (Gezeiten noch offen)

## Stufe 5 – Missionen und Spielinhalt (eigene, nichts übernommen)

- [x] **Freies Fahren** mit Zielen (Hafen anlaufen, Tonnenstrich abfahren)
- [x] **Berufsfelder:** Fährbetrieb, Lotsendienst, Seenotrettung, Schlepper, Frachttransport, Fischerei, Wassertaxi
- [ ] **Ausbildungsmodus:** Sportbootführerschein-Inhalte (Lichterführung, Seezeichen, Navigation) spielerisch lernen
- [ ] **Wetter- und Notfallszenarien** (Motorausfall, Mann über Bord, Nebel)

## Stufe 6 – Ganz Europa

- [x] **Kachelsystem** (als Regionen je Fahrgebiet, Ursprung je Region) mit „Floating Origin“ (große Welt ohne Rechenungenauigkeit)
- [x] **Automatischer Daten-Import** für jede Region (`tools/region_bauen.py`, aus dem Spiel heraus) (die Werkzeuge in `tools/` gibt es schon, sie müssen nur kachelweise laufen)
- [x] **Regionen:** ganz Europa wählbar (37 579 Seen, jede Küstenstelle)
- [x] **Binnenschifffahrt:** Flüsse mit Pegel und Strömung (Rhein getestet), Brücken; Schleusen noch offen
- [ ] **Hintergrund-Laden** beim Fahren (keine Ladebildschirme)

## Technik und Komfort

- [x] **Release-Build** (`./starten.sh`; Installer noch offen) (eine Datei zum Starten, schneller als die Entwickler-Version)
- [ ] **Einstellungen ausbauen:** Grafikqualität, Tastenbelegung, Lautstärke, Einheiten (kn/km/h, m/ft)
- [x] **Speichern/Laden** von Position, Uhrzeit, Route
- [x] **Automatische Tests** mit Bildschirmfotos bei jeder Änderung (Grundlage existiert: `src/autotest.rs`)
- [x] **Projekt sichern:** Git-Repository, damit nichts verloren geht
