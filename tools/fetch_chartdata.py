"""Laedt zusaetzliche Seekarten-Daten aus OSM: Molen, Seebruecken, Buhnen,
Fahrwasser, Leitlinien, empfohlene Kurse und Ortsnamen.

Aufruf:  python tools/fetch_chartdata.py
Ausgabe: assets/coast/kiel.chart

Format:
    L|art|lat lon lat lon ...      Linie (Weg)
    P|art|lat|lon|name             Ort / Name
Daten: (c) OpenStreetMap-Mitwirkende, ODbL 1.0
"""

import json
import pathlib
import urllib.parse
import urllib.request

BBOX = (54.30, 10.02, 54.56, 10.42)  # wie fetch_coast.py
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "coast" / "kiel.chart"
URL = "https://overpass-api.de/api/interpreter"
B = f"({BBOX[0]},{BBOX[1]},{BBOX[2]},{BBOX[3]})"

query = f"""
[out:json][timeout:180];
(
  way["man_made"~"^(pier|breakwater|groyne|quay)$"]{B};
  way["seamark:type"~"^(fairway|recommended_track|navigation_line|harbour_basin|restricted_area|anchorage)$"]{B};
  node["place"~"^(city|town|village|suburb|quarter)$"]["name"]{B};
);
out geom;
"""

req = urllib.request.Request(
    URL,
    data=urllib.parse.urlencode({"data": query}).encode(),
    headers={"User-Agent": "maritim-prototype/0.1 (chart import)"},
)
with urllib.request.urlopen(req, timeout=240) as resp:
    data = json.load(resp)

lines, places = [], []
for e in data["elements"]:
    t = e.get("tags", {})
    if e["type"] == "way" and "geometry" in e:
        kind = t.get("man_made") or t.get("seamark:type") or "line"
        coords = " ".join(f"{p['lat']:.7f} {p['lon']:.7f}" for p in e["geometry"])
        lines.append(f"L|{kind}|{coords}")
    elif e["type"] == "node":
        name = t.get("name", "").replace("|", "/")
        places.append(f"P|{t['place']}|{e['lat']:.7f}|{e['lon']:.7f}|{name}")

OUT.parent.mkdir(parents=True, exist_ok=True)
with OUT.open("w", encoding="utf-8") as f:
    f.write("# OSM Seekartendaten, (c) OpenStreetMap-Mitwirkende, ODbL 1.0\n")
    for row in lines + places:
        f.write(row + "\n")

kinds = {}
for r in lines + places:
    k = r.split("|")[1]
    kinds[k] = kinds.get(k, 0) + 1
print(f"{len(lines)} Linien, {len(places)} Orte -> {OUT}")
for k, n in sorted(kinds.items(), key=lambda x: -x[1]):
    print(f"  {n:4d}  {k}")
