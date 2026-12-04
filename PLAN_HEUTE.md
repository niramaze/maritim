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
| 10:30 | 3. Grafik-Budget lockern ✔ (09:01: 109 547 Bäume, Satellit voll, Schatten 2,5 km; 1,95 GB, 60 fps) | – |
| 11:00 | 4. Himmel: physikalische Atmosphäre ✔ (09:05) – Sterne/Mond später | – |

**Neu von Nico (09:05): ganz Europa befahrbar** – alle Gewässer, die man befahren kann (Meer + Seen ab
Türlersee-Größe ≈ 0,5 km², Flüsse/Kanäle), mit Umgebung, Häfen, Stegen, Marinas; Gefühl „es geht weiter“.
Das wird der Hauptblock für den Rest des Tages (wichtiger als Stadtlicht/Kaimauern/Ozean):

| Schritt | Inhalt | Risiken |
|---|---|---|
| E1 ✔ 09:10 | **Regionen im Spiel:** `src/region.rs`, `assets/regions/<name>/region.txt` (Ausschnitt, Ursprung, Wasserspiegel, Dateien); `MARITIM_REGION=...`; Kiel läuft unverändert weiter | überall feste `kiel.*`-Pfade → per Grep alle finden; Autotest Kiel komplett |
| E2 ✔ 09:35 | **Ein Werkzeug baut jede Region:** `tools/region_bauen.py <name> <süd> <west> <nord> <ost>` – Ufer (OSM Küste + Seeflächen inkl. Multipolygone, richtig orientiert), Gelände (Copernicus 30 m, mehrere Kacheln, relativ zum Seespiegel), Häfen/Stege/Molen/Marinas, Seezeichen, Gebäude/Landnutzung, Satellitenbild (PNG direkt) | Overpass braucht User-Agent (sonst 406); Multipolygone zusammensetzen; COG mit mehreren Kacheln; nur Standardbibliothek (kein numpy) |
| E3 ✔ 10:05 | **Test Türlersee** (kleinste Größe, 643 m ü. M.), dann **Zürichsee** (echte Tiefen vorhanden) | Wasserspiegel ≠ 0; Seetiefe ohne Daten → Schätzung aus Uferabstand |
| E4 ✔ 09:33 (Seen; Küste = beliebiger Klick ins Meer) | **Europa-Katalog:** alle Seen ≥ 0,5 km² (HydroLAKES, CC BY 4.0) + Häfen/Marinas (OSM) als Liste und auf der Europa-Karte | große Dateien → vorher Größe prüfen, nur Europa ausschneiden |
| E5 ✔ 09:54 | **Region wählen im Spiel:** auf der Europa-Karte anklicken → Region wird (falls nötig) erzeugt und geladen | Neuaufbau der Welt → einfachster sicherer Weg: Spiel startet sich mit neuer Region neu |
| E6 ✔ 10:15 | **„Es geht weiter“:** Gelände-Rand größer als das Fahrgebiet, grobe Ferne bis zum Horizont, Atmosphäre/Dunst | Grafikspeicher (messen) |
| E7 ✔ 10:25 (Stege/Molen/Kais in 3D + Laufen; Gebäude noch ohne Kollision) | **Begehbar (Nico, 09:15):** zu Fuß aussteigen (Taste G), auf Stegen/Piers/Kais/Land laufen (Ego-Ansicht, WASD + Maus), wieder einsteigen | Bodenhöhe = Gelände bzw. Stegfläche; Kollision mit Gebäuden; Kamera-/Steuerungsumschaltung |

**Danach (Nico, 09:15): genaue 3D-Modelle** statt Klötzen – Häuser (Dachformen aus OSM `roof:shape`, Fenster,
Stockwerke), Hafenkräne, Schiffe (Rumpfform aus Spanten, Aufbauten, Details), Tonnen, Leuchttürme, Stege mit Pfählen.
Reihenfolge: Schiffe (sieht man immer) → Häuser am Ufer → Kräne/Hafen → Rest.
✔ 10:12 Schiffe · ✔ 10:15 Motorboot · ✔ 10:23 Häuser (Fenster, Satteldächer, Kollision zu Fuß) · ✔ 10:32 Kräne (OSM man_made=crane)
✔ 10:27 Stege (Planken/Pfähle) · ✔ 10:30 Leuchttürme · ✔ 10:31 Bäume · ✔ 10:35 Nachtlichter (Häuser/Schiffe) · ✔ 10:38 Helligkeitsnaht · ✔ 10:40 FEHLER 40 · ✔ 10:43 Brücken · ✔ 10:48 Sterne + Mond

**Rest bis 15:00 (Plan 10:50):**
| Zeit | Punkt | Risiken |
|---|---|---|
| 10:50 ✔ 10:53 | O1 Ozean: Bug- und Heckwelle, Schaumspur hinter dem Schiff | Shader/Mesh-Kosten; nur nahe Kamera |
| 11:40 ✔ 11:05 | V1 Verkehr + Aufträge in allen Regionen (OSM-Fährlinien, Anleger/Orte als Ziele) | Routen über Land → nur Stücke im Wasser |
| 12:30 ✔ 11:00 | F1 Fernglas (Taste Z, Zoom am Steuerstand und zu Fuß) | – |
| 12:45 ✔ 11:05 | W1 Wetter: Nebel (Sichtweite) und Regen | Partikelzahl/VRAM |
| 13:45 | puffer / Fehler aus den Tests |  |
| 14:30 ✔ 14:24 | R1 Release-Build + Startskript `starten.sh` ohne Distrobox-Wissen | Release-Build dauert (nicht parallel zu Debug-Build) |
| 14:45 | Aufräumen, alle Tests, „Stand 15:00“ | – |
✔ 11:25 **Flüsse mit Gefälle** (Pegelraster je Region, `--pegel`, Test Mittelrhein/Loreley). ✔ Strömung (aus dem Pegelgefälle, im HUD), ✔ Flüsse auf der Europa-Karte anwählbar. Offen: Schleusen/Staustufen (Pegelsprünge). Früher: (Rhein, Elbe, NOK mit Schleusen) – braucht Wasserspiegel je Abschnitt statt einem pro Region.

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


## Stand 15:00 (26.11.2026) – für Nico

**Alles getestet und in Git** (git status sauber): `cargo test` 5/5 grün, `tools/autotest.sh` 25/25 Szenarien
ohne Fehler, alle mit Fotos (welt, europa, route, nacht, alarm, kueste, auftrag, schiffe, einsatz, kollision, radar,
bugstrahl, spielstand, plotter, ziel, laufen, modelle, steg, leuchtturm, bruecke, himmel, welle, fernglas, wetter, rhein).
Grafik: ~2,2 GB von 8 GB, 60 Bilder/s (Kiel und Zürichsee).

**Starten:** `./starten.sh` (schnelle Version, gebaut und getestet 14:24, 60 Bilder/s; baut bei Codeänderungen selbst neu), Region wählen auf der
Europa-Karte (K, herauszoomen, Ziel anklicken, Enter) oder `MARITIM_REGION=zuerichsee ./starten.sh`.

**Neu heute (Tasten):**
- Ganz Europa befahrbar: 37 579 Seen ab Türlersee-Größe, jede Küstenstelle, Flüsse/Kanäle (mit Gefälle und Strömung);
  fehlende Regionen werden aus offenen Daten gebaut (einige Minuten). Fertig gebaut: Kiel, Türlersee, Zürichsee,
  Plöner See, Mittelrhein (Loreley). Rundherum 20 km Landschaft bis zum Horizont.
- Zu Fuß (G): aussteigen, auf Stegen/Molen/Kais/Brücken/Land laufen, Häuser sind fest. Fernglas (Z). Wetter (Y).
- Genauere 3D-Modelle: Schiffe (glatte Rümpfe, Fenster, Reling, Container), Motorboot, Häuser (Fenster, Satteldächer),
  Kräne, Holzstege mit Pfählen, Leuchttürme, Brücken, Bäume; neue Typen Raddampfer, Kursschiff, Motoryacht, Fischkutter.
- Himmel: physikalische Atmosphäre, Sterne, Mond mit Phase; nachts leuchten Fenster in Häusern und auf Schiffen.
- Bug-/Heckwelle mit Schaumspur; Plotter am Steuerstand mit der Maus bedienbar.
- Verkehr und Aufträge in jeder Region (passend zum Gewässer).

**Offen / nächste Schritte:** Schleusen und Staustufen (Pegelsprünge); Gezeiten; Wolken; Brücken mit Bögen/Hängeseilen;
Gebäudeformen über Satteldach hinaus (Walm-, Flachdach mit Aufbauten, Kirchtürme); Kopfbewegung in der Ego-Ansicht;
UKW-Funk; Ausbildungsmodus. Fehlerprotokoll: FEHLER.md Nr. 33–43 heute (alle behoben).

## Stand 11:15 (26.11.) – Nutzungslimit erreicht, Arbeit hier unterbrochen
Fertig und getestet (alles committet): Umzug Linux, Plotter-Menü, Grafik ausgereizt, Atmosphäre, E1–E7 (Regionen,
region_bauen.py, Europa-Katalog 37 579 Seen, Zielwahl auf der Karte, Ferne, begehbar), 3D-Modelle (Schiffe, Motorboot,
Häuser, Kräne, Stege, Leuchttürme, Bäume, Brücken), Nachtlichter, Sterne/Mond, Bug-/Heckwelle, Verkehr+Aufträge überall,
Fernglas (Z), Wetter (Y), Flüsse mit Pegel und Strömung (Loreley), neue Schiffstypen Raddampfer/Kursschiff/Motoryacht/
Fischkutter (Rechentests grün; Fotos noch nicht angesehen).
Offen: Fotos der neuen Schiffstypen prüfen, passender Verkehr je Gewässer (Raddampfer auf Seen, Binnenschiffe auf
Flüssen), Schleusen/Staustufen, Release-Build + Startskript, kompletter Autotest-Durchlauf.

## Stand Abend 26.11. – Grafik-Runde „wie ein Foto“ (Nicos Auftrag nach dem Probespielen)

Nico: „Steg steht mitten im Wasser ohne Verbindung zum Land“ und „sieht noch aus wie Roblox“.

Erledigt (je mit Testfotos, alle 25 Szenarien grün, 60 fps im Release-Build):
- Stege: Flächen-Stege (Plattformen) werden ausgefüllt statt als Rahmen gezeichnet; Stege ohne
  Landverbindung bekommen einen Zugangssteg zum nächsten Ufer, lange Stege ohne Ufer werden ausgeblendet.
- Uferstreifen (`shore.rs`): schmale Molen/Kaizungen (10–20 m) fehlten im 25-m-Raster → exakt entlang der
  OSM-Küstenlinie mit Kaimauer (Steinquader), Betonkai, begehbar, Boote prallen ab.
- Licht: Himmels-Umgebungskarte (`envmap.rs`, Glanz/Spiegelung passend zum Sonnenstand), SSAO, SMAA.
- Texturen (`textures.rs`, `facades.rs`): Beton, Kaimauer, Holzbohlen, Wasserbausteine, Wiese,
  Klinker/Putz-Fassaden mit Fensterlaibung, Gardinen, spiegelndem Glas, Dachziegel, Flachdach, Trapezblech –
  alle mit Normalenkarten, prozedural (keine fremden Bilder).
- Schiffe: Rumpftextur mit Plattennähten, Schmutzrand, Rostläufern; Aufbauten mit runden Kanten.
- Eigenes Boot: GFK-Konsole, Polstersitze, Fender, Klampen, Außenborder mit Propeller, Gelcoat-Glanz.
- Bäume (`trees.rs`): nahe Bäume aus Blattkarten mit Rinde und Ästen; Jahreszeiten (kahl ab November).

Ehrliche Einschätzung: deutlich näher am Foto, aber noch nicht „kein Unterschied erkennbar“.
Nächste Hebel: Schiffsrümpfe/Aufbauten im Detail (Fensterrahmen, Türen, Lüfter, Rettungsinseln),
Kräne als Fachwerk, Uferkanten mit Steinschüttung, Gras/Büsche am Boden, Wolken, Wasser-Schaum an Ufern.

## Stand 04.12.2026 (Zweig `physik`)
- Schiffsphysik vom Schullaptop (Crate `physik/`, Version 0.3.9, Lieferung per `tools/physik_holen.sh`) und Rümpfe/Aufbauten aus den Plänen (`assets/plaene/`) für Motorboot und 10 Schiffstypen; nur mit `./starten.sh --physik-neu`.
- Geprüft: Lage Spiel = Physik (Test `lage_wie_physik`), Gesamttest 29 Szenarien ohne Absturz, Fahrtests `crashstopp`, `drehkreis`.
- Offen:
  - **Pirouette:** Motorboot bei Vollgas + Hartruder dreht auf der Stelle (Ursache laut Physik-Sitzung: Clarke-Rumpfmodell für Gleiter; erster Punkt der nächsten Physik-Runde). Nicht im Spiel kaschieren.
  - **Auflaufen:** Szenario `auflaufen` (Startpunkt per Test `flache_stelle` aus den Tiefendaten). Boot springt bei 29 kn auf Sand 2 m hoch – Physik kennt nur eine Tiefe fürs ganze Schiff; Tiefenfeld je Punkt bei der Physik-Sitzung angefragt.
  - **Planmaße:** Lotse, Seenotretter, Feuerlöschboot, Segler, Motoryacht weichen stark ab – Entscheidung Nico.
  - **Hauptzweig:** erst nach Nicos Probefahrt umstellen.
