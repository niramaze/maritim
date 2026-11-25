"""Laedt Seezeichen (OpenSeaMap, OSM-Tags seamark:*) fuer ein Gebiet.

Aufruf:  python tools/fetch_seamarks.py
Ausgabe: assets/coast/kiel.seamarks

Format (eine Zeile pro Seezeichen, Felder durch | getrennt):
    lat|lon|typ|form|farben|muster|kategorie|topzeichen|licht_farbe|licht_kennung|licht_periode|licht_gruppe|name
Fehlende Werte sind leer. Bei Sektorenfeuern wird der erste Sektor verwendet.

Daten: (c) OpenStreetMap-Mitwirkende, ODbL 1.0 (OpenSeaMap)
"""

import collections
import json
import pathlib
import urllib.parse
import urllib.request

BBOX = (54.30, 10.02, 54.56, 10.42)  # Sued, West, Nord, Ost (wie fetch_coast.py)
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "coast" / "kiel.seamarks"
URL = "https://overpass-api.de/api/interpreter"

query = f"""
[out:json][timeout:180];
(
  node["seamark:type"]({BBOX[0]},{BBOX[1]},{BBOX[2]},{BBOX[3]});
);
out body;
"""

req = urllib.request.Request(
    URL,
    data=urllib.parse.urlencode({"data": query}).encode(),
    headers={"User-Agent": "maritim-prototype/0.1 (seamark import)"},
)
with urllib.request.urlopen(req, timeout=240) as resp:
    data = json.load(resp)


def first(tags, *keys):
    for k in keys:
        v = tags.get(k)
        if v:
            return v.replace("|", "/").strip()
    return ""


rows = []
types = collections.Counter()
for e in data["elements"]:
    if e.get("type") != "node":
        continue
    t = e.get("tags", {})
    typ = t["seamark:type"]
    types[typ] += 1
    p = f"seamark:{typ}:"
    rows.append(
        "|".join(
            [
                f"{e['lat']:.7f}",
                f"{e['lon']:.7f}",
                typ,
                first(t, p + "shape"),
                first(t, p + "colour"),
                first(t, p + "colour_pattern"),
                first(t, p + "category"),
                first(t, "seamark:topmark:shape", "seamark:daymark:shape"),
                first(t, "seamark:light:colour", "seamark:light:1:colour"),
                first(t, "seamark:light:character", "seamark:light:1:character"),
                first(t, "seamark:light:period", "seamark:light:1:period"),
                first(t, "seamark:light:group", "seamark:light:1:group"),
                first(t, "seamark:name", "name"),
            ]
        )
    )

OUT.parent.mkdir(parents=True, exist_ok=True)
with OUT.open("w", encoding="utf-8") as f:
    f.write("# OpenSeaMap seamark:*, (c) OpenStreetMap-Mitwirkende, ODbL 1.0\n")
    f.write("# lat|lon|typ|form|farben|muster|kategorie|topzeichen|licht_farbe|licht_kennung|licht_periode|licht_gruppe|name\n")
    for r in rows:
        f.write(r + "\n")

print(f"{len(rows)} Seezeichen -> {OUT}")
for typ, n in types.most_common():
    print(f"  {n:4d}  {typ}")
