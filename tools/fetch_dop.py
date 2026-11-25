"""Amtliche Luftbilder (DOP20) Schleswig-Holstein fuer die Kuestenkacheln der Kieler Foerde.

Quelle: WMS "sh_dop20_rgb", (c) GeoBasis-DE/LVermGeo SH/CC BY 4.0
        https://dienste.gdi-sh.de/WMS_SH_DOP20col_OpenGBD
Kacheln: 2 x 2 km (in Breite/Laenge), je 1024 x 1024 Pixel (~2 m/Pixel).
Nur Kacheln, die Land UND Wasser enthalten (Kuestenstreifen) - spart Grafikspeicher.
Land/Wasser-Entscheidung aus assets/coast/kiel.land (Copernicus-Hoehen).
Ergebnis: assets/dop/<i>_<j>.png und assets/dop/kacheln.txt
          (Zeile: datei|sued|west|nord|ost)
Bereits vorhandene Kacheln werden uebersprungen (Neustart setzt fort).
Nur Python-Standardbibliothek.
"""

import math
import pathlib
import time
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "dop"
LAND = ROOT / "assets" / "coast" / "kiel.land"
URL = "https://dienste.gdi-sh.de/WMS_SH_DOP20col_OpenGBD"

# Spielbereich (etwas kleiner als die Kuestendaten): Innen- und Aussenfoerde
AREA = (54.305, 10.085, 54.515, 10.305)  # Sued, West, Nord, Ost
TILE_KM = 2.0
PX = 1024
DLAT = TILE_KM / 111.32
DLON = TILE_KM / (111.32 * math.cos(math.radians(54.4)))


def load_land():
    header = None
    rows = []
    for line in LAND.read_text(encoding="ascii").splitlines():
        if line.startswith("# grid"):
            header = [float(v) for v in line.split()[2:]]
            continue
        if line.startswith("#") or not line.strip():
            continue
        rows.append([float(v) for v in line.split()])
    w, h, lon0, lat0, dlon, dlat = header
    return rows, lon0, lat0, dlon, dlat


def coastal(grid, s, w, n, e):
    rows, lon0, lat0, dlon, dlat = grid
    land = water = 0
    steps = 12
    for a in range(steps + 1):
        for b in range(steps + 1):
            lat = s + (n - s) * a / steps
            lon = w + (e - w) * b / steps
            c = int(round((lon - lon0) / dlon))
            r = int(round((lat - lat0) / dlat))
            if 0 <= r < len(rows) and 0 <= c < len(rows[0]):
                v = rows[r][c]
                if v != v:
                    continue
                if v > 1.0:
                    land += 1
                elif v < 0.5:
                    water += 1
    return land >= 4 and water >= 4


def fetch(s, w, n, e, path):
    params = {
        "SERVICE": "WMS", "VERSION": "1.3.0", "REQUEST": "GetMap",
        "LAYERS": "sh_dop20_rgb", "STYLES": "", "CRS": "EPSG:4326",
        # WMS 1.3.0 mit EPSG:4326: Achsenreihenfolge Breite, Laenge
        "BBOX": f"{s},{w},{n},{e}", "WIDTH": str(PX), "HEIGHT": str(PX),
        "FORMAT": "image/png",
    }
    url = URL + "?" + urllib.parse.urlencode(params)
    last = None
    for attempt in range(4):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "maritim-sim-datatool/0.1"})
            with urllib.request.urlopen(req, timeout=180) as r:
                data = r.read()
            if not data.startswith(b"\x89PNG"):
                raise RuntimeError("keine PNG-Antwort: " + data[:200].decode("latin-1"))
            path.write_bytes(data)
            return len(data)
        except Exception as ex:
            last = ex
            time.sleep(5 + 10 * attempt)
    raise RuntimeError(last)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    grid = load_land()
    s0, w0, n0, e0 = AREA
    ni = int(math.ceil((n0 - s0) / DLAT))
    nj = int(math.ceil((e0 - w0) / DLON))
    index = []
    total = got = 0
    for i in range(ni):
        for j in range(nj):
            s = s0 + i * DLAT
            w = w0 + j * DLON
            n, e = s + DLAT, w + DLON
            if not coastal(grid, s, w, n, e):
                continue
            total += 1
            name = f"{i:02d}_{j:02d}.png"
            path = OUT / name
            if not path.exists():
                try:
                    size = fetch(s, w, n, e, path)
                    got += 1
                    print(f"  {name}: {size / 1e6:.1f} MB")
                except Exception as ex:
                    print(f"  {name}: FEHLER {ex}")
                    continue
            index.append(f"{name}|{s:.7f}|{w:.7f}|{n:.7f}|{e:.7f}")
    (OUT / "kacheln.txt").write_text(
        "# DOP20 (c) GeoBasis-DE/LVermGeo SH/CC BY 4.0\n# datei|sued|west|nord|ost\n" + "\n".join(index) + "\n",
        encoding="utf-8",
    )
    print(f"{len(index)} von {total} Kuestenkacheln vorhanden ({got} neu geladen)")


if __name__ == "__main__":
    main()
