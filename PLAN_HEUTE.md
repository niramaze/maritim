# Arbeitsplan 25.11.2026 bis ca. 22:00 (selbstständig)

Grundsätze: Fehler selbst lösen und in [FEHLER.md](FEHLER.md) eintragen, nach jedem Abschnitt Git-Commit,
nichts als fertig melden ohne Autotest mit Bildschirmfotos. Nie zwei Builds gleichzeitig.
**Nicht festbeißen:** Kommt ein Punkt nach 2–3 ernsthaften Versuchen nicht weiter, wird er hier als „offen“ notiert
(mit Grund) und der nächste Punkt begonnen.

## Plan 26.11.2026 (Linux-PC, Nico weg bis ca. 15:00 – durcharbeiten ohne Pause)

Rechner jetzt: 32 GB RAM, 12 Kerne, RTX 5060 (8 GB). Build in Distrobox `devbox` (~2,5 min voll, Sekunden inkrementell).
Ablauf je Punkt: kurz planen + Risiken → bauen → `cargo test` → passende Autotest-Szenarien → Fotos ansehen →
FEHLER.md bei Fehlern → Commit. Nach 2–3 Fehlversuchen: als „offen“ notieren, nächster Punkt.

| Zeit (ca.) | Punkt | Risiken |
|---|---|---|
| 09:00 | 0. Aufräumen: FEHLER-Regeln auf Linux anpassen, IDEEN.md abhaken (Nachtpalette, Kompass/Echolot sind fertig) | – |
| 09:15 | 1. Instrumententafel höher (verdeckt Horizont in der Ego-Ansicht) | Überdeckung mit HUD oben links |
| 09:30 | 2. **Plotter-Menü** im Steuerstand, mit der Maus bedienbar (Zoom +/−, Norden/Kurs oben, Modus Karte/Radar) | Mauskoordinaten auf 3D-Bildschirm abbilden (Raycast auf Plotter-Fläche); Konflikt mit Kamera-Drehen per Maus |
| 10:30 | 3. Grafik-Budget lockern (gemessen 1,5 GB von 8 GB): mehr Bäume, Satellit voll, Schatten-/Sichtweite | Ladezeit; Stabilität 3 Läufe (Regel 26) |
| 11:00 | 4. **Himmel:** Bevy-0.16-Atmosphäre (physikalisch), Sterne, Mond mit Phase | API neu in 0.16 → erst in Doku/Quelltext prüfen; HDR/Kamera-Einstellungen |
| 12:00 | 5. **Beleuchtete Stadt bei Nacht** (Fenster der OSM-Gebäude, Hafenlicht) | Gebäude-Mesh teilen (Emissive per Vertexfarbe statt neuer Lichter) |
| 12:45 | 6. **Kaimauern/Molen in 3D** aus den vorhandenen Linien | Höhe/Gelände-Anschluss; Kollision stimmt schon |
| 13:30 | 7. **Ozean besser:** Gerstner-Wellen im Shader, Heck-/Bugwelle, Schaum | Shader-Fehler zeigen sich erst zur Laufzeit → Log prüfen |
| 14:30 | 8. Release-Build + Startskript für Linux (schneller, eine Datei) | Release-Build dauert lange → im Hintergrund, nie parallel zu Debug-Build |
| 15:00 | Ergebnis-Zusammenfassung unten eintragen | – |

Danach / falls Zeit übrig: Maßstabsabhängige Detailstufen, Wetter (Nebel/Regen), Zürichsee-Umbau (REGIONEN.md).

## Phase A – Stand zum Laufen bringen (höchste Priorität)
1. Build fertig (läuft mit `-j 2`); stürzt rustc wieder ab → Debug-Infos der Abhängigkeiten aus (Regel 18).
2. Kompilierfehler im eigenen Code beheben.
3. `tools\autotest.ps1` (6 Szenarien), Fotos ansehen, Fehler beheben, wiederholen.
   - Risiken: Satellitenbild falsch ausgerichtet (Nord/Süd vertauscht), Gelände-Stufen an der Küste,
     Schrift fehlt/leer, Karte dreht falsch herum, Beschriftungen verschwinden komplett, Alarm dauerhaft an im Hafen.
4. Commit „Stand getestet“.

## Phase B – Gebäude-Daten
- Overpass ist überlastet (502/504). Später erneut in kleinen Kacheln mit langen Pausen.
- Plan B: OSM-Auszug von Geofabrik (Schleswig-Holstein, .osm.pbf) mit eigenem Python-PBF-Leser (nur Standardbibliothek: zlib + Protobuf von Hand).

## Phase C – Spielinhalt: Währung und Aufträge
- Währung: **Euro**, Kontostand im HUD, gespeichert im Spielstand.
- Auftragsbrett (Taste J): Aufträge mit Ziel, Zeitlimit, Bezahlung, Bewertung.
- Auftragsarten (erste Runde, alles in der Kieler Förde):
  1. **Lotse:** zum Lotsenversetzpunkt fahren, längsseits gehen, Lotse an Bord/von Bord.
  2. **Schlepper:** Schiff an der Schleuse Holtenau abholen und zum Liegeplatz begleiten.
  3. **Zoll:** verdächtiges Boot anlaufen und kontrollieren (nah heranfahren, Geschwindigkeit angleichen).
  4. **Feuerlöschboot:** Brand an einem Schiff/Kai, hinfahren, Löschen (Wasserwerfer halten).
  5. **SAR (Seenotrettung):** Notruf mit Position, Suchgebiet, Person im Wasser finden und aufnehmen.
  6. **Fähre/Wassertaxi:** Passagiere zwischen Anlegern (echte Fördefähr-Anleger) befördern.
- Bewertung: Zeit, Grundberührung, Kollisionen, Geschwindigkeit im Hafen.

## Phase D – Schiffe (eigene Modelle, nach echten Schiffstypen, ohne Logos/Markennamen)
- Schiffsdaten-Datei mit Abmessungen, Masse, Antrieb: Lotsenboot, Hafenschlepper (ASD), Seenotrettungskreuzer (28 m),
  Zollboot, Feuerlöschboot, Containerschiff (Feeder), Öltanker, Fähre, Binnenschiff (Rhein-Typ), Segelboot.
- Schiffswahl im Menü; Physik je Typ (Trägheit, Drehverhalten, Bugstrahlruder).
- Prozedurale 3D-Modelle (Rumpf, Aufbauten, Farben je Typ).

## Phase E – Verkehr
- KI-Schiffe auf echten Fährrouten und Fahrwassern (Kiel–Oslo, Kiel–Göteborg, Fördefähren).

## Phase F – Weitere Regionen (vorbereitet, Daten je Region automatisch)
- Werkzeuge auf Regions-Parameter umstellen (`--region kiel|zuerichsee|...`).
- Zürichsee (Binnensee, Fährverkehr) und ein Mittelmeerhafen als Nächstes.

## Fortschritt (laufend)
- [x] Plan B für Rust-Abstürze: `debug = false` für Abhängigkeiten, `jobs = 2`, kompletter Neubau gestartet
- [x] Phase C: `src/missions.rs` – Euro-Konto, Auftragsbrett (J), 6 Auftragsarten, Zielmarkierung in Karte + 3D (ungetestet)
- [x] Phase D/E: `src/ships.rs` (10 Schiffstypen, Modelle, Positionslaternen), `src/traffic.rs` (12 KI-Schiffe auf
      Foerderouten, Ausweichen vor dem Spieler, AIS-Dreiecke mit Namen in der Karte) (ungetestet)
- [x] Plan B für Gebäude: `tools/buildings_from_pbf.py` (eigener PBF-Leser) – nur falls Overpass wieder scheitert
- [x] Phase A: Build läuft (nach Neubau ohne Debug-Infos), 8 Autotest-Szenarien mit Fotos geprüft, gefundene Fehler behoben
- [x] Gelände geglättet (5×5-Median gegen Häuser/Bäume im Oberflächenmodell), Umlaute in den Texten
- [x] **Fotorealismus:** 33 amtliche Luftbild-Kacheln (DOP20 SH, ~2 m/Pixel) entlang der Küste, Gelände in 2-km-Kacheln
      mit eigenem Bild; Rest Sentinel-2. Getestet (Laboe deutlich schärfer).
- [x] Gebäude: Overpass gab nach 8/16 Kacheln auf → Plan B (eigener PBF-Leser, Geofabrik) lieferte 85 879 Gebäude,
      14 Fährrouten, 7 448 Landnutzungsflächen; im Spiel 60 419 Gebäude (kleine Schuppen weggelassen). Getestet.
- [x] Eigenes Schiff wählbar (B, im Stillstand): Physik aus Abmessungen (Auftrieb, Widerstand, Schub, Ruder,
      Gier-Dämpfung mit der Länge skaliert), Ruhe-Wasserlinie beim Wechsel, Augenpunkt auf der Brücke. Getestet
      (Schlepper, Container, Tanker inkl. Brückenblick; Motorboot unverändert 23 kn).
- [x] Aufträge sichtbar: brennendes Schiff mit Flammen, Rauchsäule und Feuerschein; Person im Wasser mit
      Blitzlicht; verdächtiges Boot kreist. Getestet.
- [x] Kollisionen mit 1 717 Molen-/Steg-/Kaistücken und 635 Seezeichen (Umrisspunkte des Rumpfs, waagerechter
      Stoß). Getestet: Boot prallt mit 20 kn an Tonne „8“ ab (Kurs 000° → 051°).
- [x] Radar (Taste O: 1,5 / 3 / 6 sm): drehender Strahl, Landechos mit Radarschatten, KI-Schiffe und Tonnen,
      Ringe, Vorauslinie. Getestet bei Friedrichsort.
- [x] Ton (Taste L): synthetischer Motor (Tonhöhe/Lautstärke nach Gas, träge Drehzahl) und Wasserrauschen
      nach Fahrt – ohne Tondateien. Geprüft per Messung (Autokorrelation), hören konnte ich ihn nicht.
- [x] Automatische Tests (`cargo test`, 4 Tests): Kalender, Sonnenauf-/untergang Kiel, Schwimmlage aller
      10 Schiffstypen, Motorklang. Haben 2 echte Fehler gefunden (Nr. 25).
- [x] Bäume: 20 000 in Wäldern/Parks (OSM), im Grafikspeicher-Budget (erst 60 000 → Absturz, Nr. 26). Getestet.
      Gebäudewände reichen jetzt immer bis unter NN (Sicherheitsnetz gegen Schweben am Hang).
- [x] KI-Verkehr: 5 echte „Fördelinie“-Routen aus OSM mit neuem Typ Fördefähre (38 m) → 17 KI-Schiffe.
- [x] Bugstrahlruder (Q/E) für alle Schiffe außer Motorboot/Segelyacht; Peillinie jetzt auf I. Tanker dreht im
      Stillstand ~0,07°/s (real eher 0,1–0,2°/s – kann man später nachschärfen).
- [x] Grafikspeicher: Luftbilder 512 px, Satellit halbiert; Stabilität mit mehreren Läufen geprüft (Nr. 28).
      Das alte Spielfenster von 13:53 (veraltete Version) habe ich geschlossen – es belegte 1,5 GB.
- [x] Zürichsee vorbereitet: Datenlage geprüft (swisstopo swissBATHY3D/swissALTI3D/SWISSIMAGE, OSM), Seetiefen
      umgerechnet (102 Kacheln → `assets/regions/zuerichsee/zuerichsee.depth`, tiefste Stelle −135,5 m),
      Umbauplan in [REGIONEN.md](REGIONEN.md).

## Ergebnis heute (25.11.2026, Stand ca. 20:10)

**Alles läuft und ist getestet:** 12 Autotest-Szenarien ohne Absturz, 4 Rechentests (`cargo test`) grün,
alles in Git gesichert (lokal, `git log` zeigt jeden Schritt).

**Neu im Spiel (Tasten in Klammern):**
- Seekarte: Europa-Übersicht mit Zoom/Verschieben (K, Mausrad, ziehen), Kurs oben (U), Route per Rechtsklick,
  Peillinie/Messring (I), Flachwasser-Alarm (, .), Sektorenfeuer, Steine/Wracks, AIS-Schiffe mit Namen,
  Beschriftungen ohne Überlappung, Umlaute in allen Texten
- Welt: amtliche Luftbilder an der Küste (DOP20 SH), Satellitenbild, 30-m-Gelände, 60 000 Gebäude, 20 000 Bäume,
  echter Sonnenstand nach Datum
- Spiel: Euro-Konto, Auftragsbrett (J) mit Lotse, Schlepper, Zoll, Feuer (brennendes Schiff), SAR (Person im
  Wasser), Fähre; 11 Schiffstypen zum Selberfahren (B) mit eigener Physik und Brückenblick; Bugstrahlruder (Q/E);
  Kollisionen mit Molen/Tonnen; Radar (O); Motor- und Wasserklang (L); 17 KI-Schiffe auf echten Routen;
  Spielstand mit Geld und Schiff (F5/F9)

**Nach 20:10 noch dazugekommen (getestet):**
- ECDIS-Nachtpalette der Seekarte (nachts dunkler Grund, helle Schrift, Farben bleiben) – auch auf dem Plotter
- Instrumente am Steuerstand (V): Kompassband und Echolot mit Grundprofil der letzten 60 s
- Spielstand speichert jetzt auch Kontostand und Schiff

**Warum ich um ~20:30 aufgehört habe:** Der PC hatte kaum noch Speicher frei (Zusage 62 von 63,5 GB;
`explorer.exe` allein 5,5 GB – vermutlich ein Speicherleck von Windows). Compiler und Spiel scheiterten schon an
1–2 MB. Deine Programme habe ich nicht angefasst; der Neustart heute Abend behebt das. Alles Fertige ist getestet
und in Git; die letzte kleine, nicht mehr testbare Änderung habe ich zurückgenommen.

**Offen / für morgen:**
- Instrumententafel 60 px höher setzen (verdeckt in der Ego-Ansicht etwas Horizont) – 1 Zeile, nur testen.
- Zürichsee: Seetiefen sind fertig umgerechnet, der Umbau auf mehrere Regionen ist in [REGIONEN.md](REGIONEN.md)
  geplant (Ufer als Seeflächen, Wasserspiegel 406 m, Binnensee-Wellen).
- Plotter-Menü (mit der Maus am Bildschirm im Steuerstand bedienbar).
- Bugstrahlruder großer Schiffe evtl. etwas stärker.
- **26.11. Umzug auf Linux erledigt:** Build in Distrobox `devbox` (Bazzite ohne Dev-Header), 4 Tests grün,
  Autotest 13/13 ohne Fehler auf RTX 5060 (Vulkan). Luftbilder jetzt standardmäßig 1024 px (~1,5 GB Grafikspeicher).
- Fehlerprotokoll: 29 Einträge, 27 Regeln ([FEHLER.md](FEHLER.md)).

**Starten:** `.\starten.ps1` im Ordner `maritim` (der Build ist aktuell, startet in Sekunden).

## Zum Schluss (vor 22:00)
- Alles committen, kurze Zusammenfassung in diese Datei („Ergebnis heute“), Spiel nicht laufen lassen.
