"""Laedt Grossstaedte und Hauptstaedte Europas aus OSM (fuer die Uebersichtskarte).

Aufruf:  python tools/fetch_europe_places.py
Ausgabe: assets/europe/places.txt   (art|lat|lon|name|einwohner|hauptstadt)
Namen bevorzugt deutsch (name:de), sonst englisch, sonst Originalname.
Daten: (c) OpenStreetMap-Mitwirkende, ODbL 1.0
"""

import json
import pathlib
import urllib.parse
import urllib.request

WEST, SOUTH, EAST, NORTH = -25, 30, 45, 72
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "europe" / "places.txt"
URL = "https://overpass-api.de/api/interpreter"

query = f"""
[out:json][timeout:300];
node["place"="city"]({SOUTH},{WEST},{NORTH},{EAST});
out;
"""
req = urllib.request.Request(
    URL,
    data=urllib.parse.urlencode({"data": query}).encode(),
    headers={"User-Agent": "maritim-prototype/0.1 (europe places)"},
)
with urllib.request.urlopen(req, timeout=360) as resp:
    data = json.load(resp)

rows = []
for e in data["elements"]:
    t = e.get("tags", {})
    name = t.get("name:de") or t.get("name:en") or t.get("name") or ""
    if not name:
        continue
    try:
        pop = int(str(t.get("population", "0")).replace(" ", "").replace(",", "").replace(".", ""))
    except ValueError:
        pop = 0
    capital = "1" if t.get("capital") in ("yes", "2") else "0"
    rows.append((pop, f"city|{e['lat']:.5f}|{e['lon']:.5f}|{name.replace('|', '/')}|{pop}|{capital}"))

rows.sort(reverse=True)
OUT.parent.mkdir(parents=True, exist_ok=True)
with OUT.open("w", encoding="utf-8") as f:
    f.write("# OSM place=city, (c) OpenStreetMap-Mitwirkende, ODbL 1.0\n")
    for _, r in rows:
        f.write(r + "\n")
caps = sum(1 for _, r in rows if r.endswith("|1"))
print(f"{len(rows)} Staedte ({caps} Hauptstaedte) -> {OUT}")
