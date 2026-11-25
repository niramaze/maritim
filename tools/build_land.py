"""Feines Landhoehen-Raster (30 m) fuer die Kieler Foerde aus Copernicus DEM GLO-30.

Quelle: Copernicus DEM GLO-30 (frei, AWS Open Data):
  https://copernicus-dem-30m.s3.amazonaws.com/Copernicus_DSM_COG_10_N54_00_E010_00_DEM/...
  (c) DLR e.V. 2010-2014 und (c) Airbus Defence and Space GmbH 2014-2018,
  bereitgestellt im Rahmen von COPERNICUS durch die Europaeische Union und die ESA.
Hinweis: Oberflaechenmodell (DSM) - Waelder/Gebaeude sind teilweise mit drin.

Laedt die Kachel bei Bedarf herunter (assets/raw/), schneidet den Bereich aus
fetch_coast.py aus und schreibt assets/coast/kiel.land im selben Textformat
wie kiel.depth ("# grid w h lon0 lat0 dlon dlat", dann Zeilen von Norden nach Sueden).
Nur Python-Standardbibliothek (zlib, struct).
"""

import pathlib
import struct
import urllib.request
import zlib
from itertools import accumulate

BBOX = (54.30, 10.02, 54.56, 10.42)  # Sued, West, Nord, Ost
ROOT = pathlib.Path(__file__).resolve().parent.parent
TILE = "Copernicus_DSM_COG_10_N54_00_E010_00_DEM"
URL = f"https://copernicus-dem-30m.s3.amazonaws.com/{TILE}/{TILE}.tif"
RAW = ROOT / "assets" / "raw" / "cop30_N54_E010.tif"
OUT = ROOT / "assets" / "coast" / "kiel.land"


def ifd(d: bytes) -> dict:
    off = struct.unpack("<I", d[4:8])[0]
    n = struct.unpack("<H", d[off:off + 2])[0]
    size = {3: 2, 4: 4, 12: 8}
    fmt = {3: "H", 4: "I", 12: "d"}
    tags = {}
    for i in range(n):
        e = d[off + 2 + 12 * i: off + 14 + 12 * i]
        tag, typ, cnt = struct.unpack("<HHI", e[:8])
        if typ not in fmt:
            continue
        sz = size[typ] * cnt
        raw = e[8:8 + sz] if sz <= 4 else d[struct.unpack("<I", e[8:12])[0]:][:sz]
        tags[tag] = struct.unpack("<" + fmt[typ] * cnt, raw)
    return tags


def decode_tile(blob: bytes, tw: int, th: int) -> list:
    """Deflate + Gleitkomma-Praediktor (TIFF Predictor 3), float32."""
    raw = zlib.decompress(blob)
    rows = []
    rb = tw * 4
    for y in range(th):
        row = raw[y * rb:(y + 1) * rb]
        # horizontale Differenzen auf Byte-Ebene rueckgaengig machen
        b = bytes(v & 0xFF for v in accumulate(row))
        # Byte-Ebenen (hoechstwertiges Byte zuerst) wieder zusammensetzen
        inter = bytearray(rb)
        for k in range(4):
            inter[k::4] = b[k * tw:(k + 1) * tw]
        rows.append(struct.unpack(f">{tw}f", bytes(inter)))
    return rows


def main() -> None:
    if not RAW.exists():
        RAW.parent.mkdir(parents=True, exist_ok=True)
        print("lade", URL)
        req = urllib.request.Request(URL, headers={"User-Agent": "maritim-sim-datatool/0.1"})
        with urllib.request.urlopen(req, timeout=600) as r:
            RAW.write_bytes(r.read())
    d = RAW.read_bytes()
    t = ifd(d)
    w, h = t[256][0], t[257][0]
    tw, th = t[322][0], t[323][0]
    assert t[259][0] == 8 and t[258][0] == 32, "erwartet Deflate/float32"
    pred = t.get(317, (1,))[0]
    offs, cnts = t[324], t[325]
    sx, sy = t[33550][0], t[33550][1]
    lon_e, lat_e = t[33922][3], t[33922][4]  # Ecke oben links (Pixelkante)
    tiles_x = (w + tw - 1) // tw

    s, west, n, e = BBOX
    c0 = int((west - lon_e) / sx)
    c1 = int((e - lon_e) / sx) + 1
    r0 = int((lat_e - n) / sy)
    r1 = int((lat_e - s) / sy) + 1
    print(f"Kachel {w}x{h}, Ausschnitt Spalten {c0}..{c1}, Zeilen {r0}..{r1}")

    cache = {}

    def tile(tx, ty):
        k = (tx, ty)
        if k not in cache:
            i = ty * tiles_x + tx
            blob = d[offs[i]:offs[i] + cnts[i]]
            assert pred == 3, f"Praediktor {pred} nicht unterstuetzt"
            cache[k] = decode_tile(blob, tw, th)
        return cache[k]

    grid = []
    for r in range(r0, r1):
        row = []
        for c in range(c0, c1):
            v = tile(c // tw, r // th)[r % th][c % tw]
            row.append(v)
        grid.append(row)

    gw, gh = c1 - c0, r1 - r0
    # Oberflaechenmodell -> Gelaende annaehern: 5x5-Median entfernt Haeuser und
    # Baumkronen (einzelne Spitzen), sanfte Huegel bleiben erhalten.
    R = 2
    smooth = []
    for y in range(gh):
        row = []
        for x in range(gw):
            win = [
                grid[yy][xx]
                for yy in range(max(0, y - R), min(gh, y + R + 1))
                for xx in range(max(0, x - R), min(gw, x + R + 1))
                if grid[yy][xx] == grid[yy][xx] and grid[yy][xx] > -100
            ]
            if win:
                win.sort()
                row.append(win[len(win) // 2])
            else:
                row.append(float("nan"))
        smooth.append(row)
    grid = smooth
    lon0 = lon_e + (c0 + 0.5) * sx
    lat0 = lat_e - (r0 + 0.5) * sy
    with OUT.open("w", encoding="ascii") as f:
        f.write("# Copernicus DEM GLO-30 (c) DLR e.V. 2010-2014 / Airbus DS 2014-2018, Copernicus / EU / ESA\n")
        f.write(f"# grid {gw} {gh} {lon0:.10f} {lat0:.10f} {sx:.12f} {-sy:.12f}\n")
        for row in grid:
            f.write(" ".join("nan" if v < -100 or v != v else f"{v:.1f}" for v in row) + "\n")
    flat = [v for row in grid for v in row if v == v and v > -100]
    print(f"{gw} x {gh} Zellen, {min(flat):.1f} .. {max(flat):.1f} m -> {OUT}")


if __name__ == "__main__":
    main()
