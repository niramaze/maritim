"""Laedt OSM-Kuestenlinien (natural=coastline) fuer ein Gebiet und speichert sie
als einfache Textdatei fuer das Spiel.

Aufruf:  python tools/fetch_coast.py
Ausgabe: assets/coast/kiel.coast

Format der Ausgabe (eine Zeile pro OSM-Weg):
    lat lon lat lon lat lon ...
OSM-Konvention: Land liegt LINKS der Laufrichtung, Wasser RECHTS.

Daten: (c) OpenStreetMap-Mitwirkende, ODbL 1.0
"""

import json
import pathlib
import urllib.parse
import urllib.request

# Gebiet: Kieler Foerde + innere Kieler Bucht (Sued, West, Nord, Ost)
BBOX = (54.30, 10.02, 54.56, 10.42)
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "coast" / "kiel.coast"
URL = "https://overpass-api.de/api/interpreter"

query = f"""
[out:json][timeout:180];
way["natural"="coastline"]({BBOX[0]},{BBOX[1]},{BBOX[2]},{BBOX[3]});
out geom;
"""

req = urllib.request.Request(
    URL,
    data=urllib.parse.urlencode({"data": query}).encode(),
    headers={"User-Agent": "maritim-prototype/0.1 (coastline import)"},
)
with urllib.request.urlopen(req, timeout=240) as resp:
    data = json.load(resp)

ways = [e for e in data["elements"] if e["type"] == "way" and "geometry" in e]
OUT.parent.mkdir(parents=True, exist_ok=True)
points = 0
with OUT.open("w", encoding="ascii") as f:
    f.write("# OSM natural=coastline, (c) OpenStreetMap-Mitwirkende, ODbL 1.0\n")
    f.write(f"# bbox {BBOX[0]} {BBOX[1]} {BBOX[2]} {BBOX[3]}\n")
    for w in ways:
        coords = " ".join(f"{p['lat']:.7f} {p['lon']:.7f}" for p in w["geometry"])
        points += len(w["geometry"])
        f.write(coords + "\n")

print(f"{len(ways)} Wege, {points} Punkte -> {OUT}")
