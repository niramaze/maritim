"""Sektorenfeuer der Kieler Foerde aus OpenSeaMap holen.

Daten (c) OpenStreetMap-Mitwirkende, ODbL.
Ergebnis: assets/coast/kiel.sectors, eine Zeile je Sektor:
  lat|lon|farbe|anfang_grad|ende_grad|reichweite_sm|kennung|periode|name
Winkel wie in der Seekarte: rechtweisende Peilung VON SEE ZUM FEUER.
Nur Python-Standardbibliothek.
"""

import json
import pathlib
import time
import urllib.parse
import urllib.request

BBOX = (54.30, 10.02, 54.56, 10.42)  # Sued, West, Nord, Ost
SERVERS = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
]
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "coast" / "kiel.sectors"


def query() -> dict:
    s, w, n, e = BBOX
    q = f"""
[out:json][timeout:120];
node["seamark:light:1:sector_start"]({s},{w},{n},{e});
out body;
"""
    data = urllib.parse.urlencode({"data": q}).encode()
    last = None
    for attempt in range(6):
        url = SERVERS[attempt % len(SERVERS)]
        try:
            req = urllib.request.Request(url, data=data, headers={"User-Agent": "maritim-sim-datatool/0.1"})
            with urllib.request.urlopen(req, timeout=300) as r:
                return json.loads(r.read())
        except Exception as ex:
            print("fehlgeschlagen:", url, ex)
            last = ex
            time.sleep(10 + 10 * attempt)
    raise SystemExit(f"Overpass nicht erreichbar: {last}")


def num(v: str, default: float) -> float:
    try:
        return float(v.replace(",", ".").split()[0])
    except (ValueError, IndexError, AttributeError):
        return default


def main() -> None:
    res = query()
    rows = []
    for el in res.get("elements", []):
        t = el.get("tags", {})
        name = t.get("seamark:name", t.get("name", "")).replace("|", "/")
        for i in range(1, 40):
            p = f"seamark:light:{i}:"
            if p + "colour" not in t:
                break
            start = num(t.get(p + "sector_start", ""), -1)
            end = num(t.get(p + "sector_end", ""), -1)
            if start < 0 or end < 0:
                continue  # Rundumfeuer-Anteil ohne Sektor
            rows.append("|".join([
                f"{el['lat']:.7f}", f"{el['lon']:.7f}",
                t[p + "colour"],
                f"{start:.1f}", f"{end:.1f}",
                f"{num(t.get(p + 'range', ''), 5.0):.1f}",
                t.get(p + "character", t.get("seamark:light:character", "")),
                f"{num(t.get(p + 'period', t.get('seamark:light:period', '')), 0.0):.1f}",
                name,
            ]))
    OUT.write_text("# Sektorenfeuer, (c) OpenStreetMap-Mitwirkende, ODbL\n"
                   "# lat|lon|farbe|anfang|ende|reichweite_sm|kennung|periode|name\n"
                   + "\n".join(rows) + "\n", encoding="utf-8")
    print(f"{len(res.get('elements', []))} Feuer, {len(rows)} Sektoren -> {OUT}")


if __name__ == "__main__":
    main()
