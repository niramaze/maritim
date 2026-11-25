# Weitere Regionen – Entwurf (Stand 25.11.2026)

Ziel: Neben der Kieler Förde weitere Fahrgebiete, als Erstes der **Zürichsee** (Binnensee), danach ein
**Mittelmeerhafen**. Jede Region kommt aus offenen Daten und wird mit denselben Werkzeugen erzeugt.

## Datenlage Zürichsee (geprüft)

| Was | Quelle | Format | Lizenz |
|---|---|---|---|
| Seetiefen | swisstopo **swissBATHY3D** (`swissbathy3d_zuerichsee`) | ESRI-ASCII-Raster (zip), LV95 | swisstopo OGD, frei mit „© swisstopo“ |
| Gelände | swisstopo **swissALTI3D** (2 m / 0,5 m), ~100 Kacheln um den See | GeoTIFF, LV95 | dito |
| Luftbilder | swisstopo **SWISSIMAGE 10 cm**, ~100 Kacheln | GeoTIFF/COG, LV95 | dito |
| Ufer, Gebäude, Schifffahrtszeichen, Anleger | OpenStreetMap | Geofabrik `switzerland-latest.osm.pbf` (mit eigenem PBF-Leser) | ODbL |
| Fährlinie Horgen–Meilen, Kursschiffe | OSM `route=ferry` | – | ODbL |

Die Seetiefen-Datei wird bereits geladen (`assets/raw/zuerichsee/bathy.zip`).

## Was sich im Spiel ändern muss

1. **Regionen statt fester Kiel-Werte:** `geo::ORIGIN_*` und alle `assets/coast/kiel.*`-Pfade werden zu einer
   Regions-Beschreibung (`assets/regions/<name>/region.txt`: Name, Ausschnitt, Ursprung, Wasserspiegel).
   Auswahl per Startmenü oder `MARITIM_REGION=zuerichsee`.
2. **Ufer von Seen:** OSM-Seen sind Flächen (Multipolygone), keine Küstenlinien mit Laufrichtung.
   → Abstandsfeld aus „Punkt in Wasserfläche“ statt „Land links der Linie“. Der PBF-Leser muss dafür
   Relationen (Multipolygone) zusammensetzen.
3. **Wasserspiegel:** Zürichsee liegt auf 406 m ü. M. Gelände und Tiefen werden relativ zum Seespiegel geführt.
4. **Wellen:** Binnensee – kurze, niedrige Wellen (begrenzte Windwirklänge), Seegang höchstens 3.
5. **Koordinaten LV95 → WGS84:** Näherungsformel von swisstopo in den Werkzeugen (Genauigkeit ~1 m).
6. **Grafikspeicher:** SWISSIMAGE nur entlang des Ufers und verkleinert (wie die DOP-Kacheln in Kiel, Regel 25).

## Inhalte Zürichsee

- Schiffe: Autofähre (Typ Horgen–Meilen), Kursschiff, Raddampfer-ähnliches Fahrgastschiff, Seepolizeiboot,
  Seerettungsboot, Segelboote. Eigene Namen, keine Logos.
- Aufträge: Fährdienst Horgen–Meilen (echter Fahrplan-Takt), Seepolizei-Kontrolle, Rettung, Kursfahrt mit
  mehreren Anlegestellen.

## Reihenfolge (Vorschlag für morgen)

1. Regions-Beschreibung + Umstellung von Kiel darauf (Kiel muss danach unverändert laufen → Autotest).
2. Werkzeug `tools/region_zuerichsee.py`: Seetiefen umrechnen, Ufer aus OSM, Gelände, Luftbilder.
3. Abstandsfeld für Seen, Wasserspiegel, Binnensee-Wellen.
4. Schiffe und Aufträge Zürichsee.

Risiken: Multipolygone im PBF-Leser (mittel), Speicher bei swissALTI3D/SWISSIMAGE (hoch → stark verkleinern),
Koordinatenumrechnung (gering, mit Testpunkten prüfen).
