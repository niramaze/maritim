"""Laedt eine Europa-Uebersicht (Wassertiefe + Landhoehe) von EMODnet in Kacheln.

Aufruf:  python tools/fetch_europe.py
Ausgabe: assets/europe/europe.bin

Gebiet: 25 W bis 45 O, 30 N bis 72 N (Mittelmeer, Atlantikkueste, Nordsee,
Ostsee, Nordmeer, Island). Aufloesung 1/30 Grad (~2-3.7 km).
EMODnet erlaubt pro Anfrage nur ~100 MB Quelldaten (gemessen: 4x4 Grad = 112 MB),
daher 3x3-Grad-Kacheln.

Binaerformat (little endian):
    b"MDEP", u32 Breite, u32 Hoehe, f64 lon0, f64 lat0, f64 dlon, f64 dlat,
    danach Breite*Hoehe float32 (Zeile fuer Zeile, Norden zuerst; NaN = keine Daten)
lon0/lat0 = Mitte der ersten Zelle (Nordwesten), dlat < 0.

Quelle: EMODnet Bathymetry Consortium, EMODnet Digital Bathymetry (DTM), CC BY 4.0
"""

import concurrent.futures as cf
import math
import pathlib
import struct
import sys
import urllib.parse
import urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from fetch_depth import read_tiff  # noqa: E402  (eigener TIFF-Leser)

WEST, SOUTH, EAST, NORTH = -25, 30, 45, 72
TILE = 3
RES_PER_DEG = 30
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "europe" / "europe.bin"
URL = "https://ows.emodnet-bathymetry.eu/wcs"

W = (EAST - WEST) * RES_PER_DEG
H = (NORTH - SOUTH) * RES_PER_DEG
grid = [math.nan] * (W * H)


def fetch(lon0, lat0):
    lon1, lat1 = min(lon0 + TILE, EAST), min(lat0 + TILE, NORTH)
    params = {
        "service": "WCS",
        "version": "1.0.0",
        "request": "GetCoverage",
        "coverage": "emodnet:mean",
        "crs": "EPSG:4326",
        "bbox": f"{lon0},{lat0},{lon1},{lat1}",
        "format": "GeoTIFF",
        "width": str((lon1 - lon0) * RES_PER_DEG),
        "height": str((lat1 - lat0) * RES_PER_DEG),
        "interpolation": "nearest",
    }
    req = urllib.request.Request(
        URL + "?" + urllib.parse.urlencode(params),
        headers={"User-Agent": "maritim-prototype/0.1 (europe overview)"},
    )
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=180) as resp:
                data = resp.read()
            if data[:2] in (b"II", b"MM"):
                return lon0, lat1, read_tiff(data)
            print(f"  Kachel {lon0},{lat0}: {data[:300].decode(errors='replace').strip()}")
            return lon0, lat1, None
        except Exception as e:  # noqa: BLE001
            if attempt == 2:
                print(f"  Kachel {lon0},{lat0} fehlgeschlagen: {e}")
    return lon0, lat1, None


tiles = [(lon, lat) for lon in range(WEST, EAST, TILE) for lat in range(SOUTH, NORTH, TILE)]
print(f"{len(tiles)} Kacheln werden geladen ...")
done = 0
with cf.ThreadPoolExecutor(max_workers=4) as pool:
    for lon0, lat_top, result in pool.map(lambda t: fetch(*t), tiles):
        done += 1
        if result is None:
            continue
        w, h, g, _, _, _, _ = result
        col0 = (lon0 - WEST) * RES_PER_DEG
        row0 = (NORTH - lat_top) * RES_PER_DEG
        for r in range(h):
            for c in range(w):
                v = g[r][c]
                if math.isfinite(v) and abs(v) < 1e4 and 0 <= row0 + r < H and 0 <= col0 + c < W:
                    grid[(row0 + r) * W + col0 + c] = v
        if done % 10 == 0:
            print(f"  {done}/{len(tiles)}")

OUT.parent.mkdir(parents=True, exist_ok=True)
d = 1.0 / RES_PER_DEG
with OUT.open("wb") as f:
    f.write(b"MDEP")
    f.write(struct.pack("<II", W, H))
    f.write(struct.pack("<dddd", WEST + d / 2, NORTH - d / 2, d, -d))
    f.write(struct.pack(f"<{W * H}f", *grid))

valid = [v for v in grid if math.isfinite(v)]
print(f"{W} x {H} Zellen, {len(valid)} mit Daten, {min(valid):.0f} .. {max(valid):.0f} m -> {OUT}")
