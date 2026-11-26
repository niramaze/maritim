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

from region_env import BBOX, RAW, USER_AGENT, out, overpass  # Region: MARITIM_REGION
OUT = out(".chart")
URL = "https://overpass-api.de/api/interpreter"
B = f"({BBOX[0]},{BBOX[1]},{BBOX[2]},{BBOX[3]})"

query = f"""
[out:json][timeout:180];
(
  way["man_made"~"^(pier|breakwater|groyne|quay)$"]{B};
  way["seamark:type"~"^(fairway|recommended_track|navigation_line|harbour_basin|restricted_area|anchorage)$"]{B};
  node["place"~"^(city|town|village|suburb|quarter)$"]["name"]{B};
  way["bridge"]["highway"]{B};
  way["bridge"]["railway"]{B};
  node["man_made"="crane"]{B};
  way["man_made"="crane"]{B};
);
out geom;
"""

data = json.loads(overpass(query))  # mit Ersatz-Servern (region_env.py)

lines, places = [], []
for e in data["elements"]:
    t = e.get("tags", {})
    if t.get("man_made") == "crane":
        # Kran: C|typ|breite|laenge|richtung (Grad, Schiene bei Wegen, sonst leer)
        ctype = t.get("crane:type", "").replace("|", "/")
        if e["type"] == "node":
            lines.append(f"C|{ctype}|{e['lat']:.7f}|{e['lon']:.7f}|")
        elif e.get("geometry"):
            g = [p for p in e["geometry"] if p]
            la = sum(p["lat"] for p in g) / len(g)
            lo = sum(p["lon"] for p in g) / len(g)
            import math as _m
            dn = (g[-1]["lat"] - g[0]["lat"]) * 111320
            de = (g[-1]["lon"] - g[0]["lon"]) * 111320 * _m.cos(_m.radians(la))
            brg = _m.degrees(_m.atan2(de, dn)) % 180 if (dn or de) else ""
            lines.append(f"C|{ctype}|{la:.7f}|{lo:.7f}|{brg if brg == '' else f'{brg:.0f}'}")
        continue
    if "bridge" in t and t.get("bridge") != "no" and e.get("geometry"):
        # Bruecke: R|art|koordinaten (Strasse/Weg/Bahn; im Spiel nur die ueber Wasser)
        art = t.get("highway") or ("railway" if "railway" in t else "way")
        coords = " ".join(f"{p['lat']:.7f} {p['lon']:.7f}" for p in e["geometry"] if p)
        lines.append(f"R|{art}|{coords}")
        continue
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
