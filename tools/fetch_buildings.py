"""Gebaeude, Faehrrouten und Landnutzung der Kieler Foerde aus OpenStreetMap holen.

Daten (c) OpenStreetMap-Mitwirkende, ODbL.
Ergebnis: assets/coast/kiel.world  (Textformat, eine Zeile je Objekt)
  B|hoehe_m|art|lat lon lat lon ...      Gebaeude-Grundriss (geschlossen)
  F|name|lat lon lat lon ...             Faehrroute
  U|art|lat lon lat lon ...              Landnutzung (wald, wiese, acker, wohnen, industrie, hafen, park, sand)
Nur Python-Standardbibliothek.
"""

import json
import pathlib
import sys
import time
import urllib.parse
import urllib.request

from region_env import BBOX, RAW, USER_AGENT, out  # Region: MARITIM_REGION
SERVERS = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
    # maps.mail.ru: ungueltiges Zertifikat - nicht verwenden (Pruefung nie abschalten)
]
OUT = out(".world")

LANDUSE = {
    ("landuse", "forest"): "wald",
    ("natural", "wood"): "wald",
    ("landuse", "meadow"): "wiese",
    ("landuse", "grass"): "wiese",
    ("natural", "grassland"): "wiese",
    ("landuse", "farmland"): "acker",
    ("landuse", "residential"): "wohnen",
    ("landuse", "industrial"): "industrie",
    ("landuse", "commercial"): "industrie",
    ("landuse", "port"): "hafen",
    ("leisure", "park"): "park",
    ("natural", "beach"): "sand",
    ("natural", "sand"): "sand",
}

# typische Hoehen, wenn weder height noch building:levels angegeben sind
DEFAULT_HEIGHT = {
    "house": 7.0, "detached": 7.0, "semidetached_house": 7.0, "terrace": 9.0,
    "garage": 3.0, "garages": 3.0, "shed": 3.0, "hut": 3.0, "roof": 4.0,
    "apartments": 15.0, "residential": 12.0, "commercial": 12.0, "office": 18.0,
    "industrial": 10.0, "warehouse": 10.0, "retail": 8.0, "church": 20.0,
    "school": 12.0, "university": 15.0, "hospital": 18.0, "hangar": 12.0,
    "lighthouse": 25.0,
}


def query_tile(s: float, w: float, n: float, e: float) -> dict:
    bb = f"{s:.5f},{w:.5f},{n:.5f},{e:.5f}"
    q = f"""
[out:json][timeout:180];
(
  way["building"]({bb});
  way["route"="ferry"]({bb});
  way["landuse"~"forest|meadow|grass|farmland|residential|industrial|commercial|port"]({bb});
  way["natural"~"wood|grassland|beach|sand"]({bb});
  way["leisure"="park"]({bb});
);
out tags geom qt;
"""
    data = urllib.parse.urlencode({"data": q}).encode()
    last = None
    for attempt in range(6):
        url = SERVERS[attempt % len(SERVERS)]
        try:
            print("frage", url, "...")
            req = urllib.request.Request(url, data=data, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
                return json.loads(r.read())
        except Exception as ex:  # naechsten Server versuchen
            print("  fehlgeschlagen:", ex)
            last = ex
            time.sleep(10 + 10 * attempt)
    raise SystemExit(f"Overpass nicht erreichbar: {last}")


def height_of(tags: dict) -> float:
    for key in ("height", "building:height"):
        v = tags.get(key, "").replace("m", "").replace(",", ".").strip()
        try:
            return max(2.0, float(v))
        except ValueError:
            pass
    lv = tags.get("building:levels", "").replace(",", ".")
    try:
        return max(2.5, float(lv) * 3.0 + 1.5)
    except ValueError:
        pass
    return DEFAULT_HEIGHT.get(tags.get("building", ""), 8.0)


def coords(el: dict) -> str:
    return " ".join(f"{p['lat']:.6f} {p['lon']:.6f}" for p in el.get("geometry", []))


def clean(s: str) -> str:
    return s.replace("|", "/").replace("\n", " ")


# Kacheln von hoechstens ~0,065 Grad (Kiel: 4 x 4), damit Overpass nicht ablehnt
# Zeitlimit je Server: klein fuer kleine Ausschnitte (FEHLER.md Nr. 34)
TIMEOUT = 240
N_TILES = max(1, int(max(BBOX[2] - BBOX[0], BBOX[3] - BBOX[1]) / 0.065 + 0.999))


def main() -> None:
    s, w, n, e = BBOX
    seen = set()
    elements = []
    for iy in range(N_TILES):
        for ix in range(N_TILES):
            ts = s + (n - s) * iy / N_TILES
            tn = s + (n - s) * (iy + 1) / N_TILES
            tw = w + (e - w) * ix / N_TILES
            te = w + (e - w) * (ix + 1) / N_TILES
            k = iy * N_TILES + ix + 1
            # Zwischenspeicher je Kachel: ein neuer Versuch holt nur die fehlenden
            cache = RAW / f"overpass_{k:02d}.json"
            cache.parent.mkdir(parents=True, exist_ok=True)
            if cache.exists():
                res = json.loads(cache.read_text(encoding="utf-8"))
                print(f"Kachel {k}/{N_TILES * N_TILES} (Zwischenspeicher)")
            else:
                print(f"Kachel {k}/{N_TILES * N_TILES}")
                res = query_tile(ts, tw, tn, te)
                cache.parent.mkdir(parents=True, exist_ok=True)
                cache.write_text(json.dumps(res), encoding="utf-8")
            for el in res.get("elements", []):
                if el.get("id") not in seen:
                    seen.add(el.get("id"))
                    elements.append(el)
    res = {"elements": elements}
    lines = []
    nb = nf = nu = 0
    for el in res.get("elements", []):
        if el.get("type") != "way" or len(el.get("geometry", [])) < 2:
            continue
        t = el.get("tags", {})
        if "building" in t and t["building"] != "no":
            lines.append(f"B|{height_of(t):.1f}|{clean(t['building'])}|{coords(el)}")
            nb += 1
        elif t.get("route") == "ferry":
            lines.append(f"F|{clean(t.get('name', ''))}|{coords(el)}")
            nf += 1
        else:
            for (k, v), kind in LANDUSE.items():
                if t.get(k) == v:
                    lines.append(f"U|{kind}|{coords(el)}")
                    nu += 1
                    break
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"gespeichert: {OUT}  Gebaeude {nb}, Faehrrouten {nf}, Landnutzung {nu}  ({OUT.stat().st_size / 1e6:.1f} MB)")


if __name__ == "__main__":
    sys.exit(main())
