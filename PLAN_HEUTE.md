# Arbeitsplan 25.11.2026 bis ca. 22:00 (selbstständig)

Grundsätze: Fehler selbst lösen und in [FEHLER.md](FEHLER.md) eintragen, nach jedem Abschnitt Git-Commit,
nichts als fertig melden ohne Autotest mit Bildschirmfotos. Nie zwei Builds gleichzeitig.
**Nicht festbeißen:** Kommt ein Punkt nach 2–3 ernsthaften Versuchen nicht weiter, wird er hier als „offen“ notiert
(mit Grund) und der nächste Punkt begonnen.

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
- [ ] Eigenes Schiff wählbar: erst nach getestetem Grundstand. Achtung: Auftriebstiefe muss mit dem Tiefgang
      skalieren (sonst sinkt ein 140-m-Schiff), Widerstand/Schub/Ruder mit der Größe, Kamera und Steuerstand je Typ.

## Zum Schluss (vor 22:00)
- Alles committen, kurze Zusammenfassung in diese Datei („Ergebnis heute“), Spiel nicht laufen lassen.
