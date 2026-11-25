"""Seetiefen Zuerichsee (swisstopo swissBATHY3D) -> Spielraster (WGS84, Textformat wie kiel.depth).

Quelle: swissBATHY3D, (c) swisstopo (Open Government Data, frei mit Quellenangabe).
Eingabe: assets/raw/zuerichsee/bathy.zip (ESRI-ASCII-Raster in LV95 / EPSG:2056, Hoehen in m ue. M.)
Ausgabe: assets/regions/zuerichsee/zuerichsee.depth  ("# grid w h lon0 lat0 dlon dlat", Zeilen N->S)
         Werte = Hoehe relativ zum Seespiegel (negativ = Tiefe), wie bei kiel.depth (Meeresgrund unter NN).

Speicher: das Raster ist riesig (1 m). Es wird gestreamt, nur jede STEP-te Zeile/Spalte gelesen und
in Zellen des Zielrasters gemittelt. Koordinaten: Naeherungsformeln von swisstopo (Genauigkeit ~1 m),
mit Testpunkt Bern geprueft.
"""

import io
import math
import pathlib
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = ROOT / "assets" / "raw" / "zuerichsee" / "bathy.zip"
OUT = ROOT / "assets" / "regions" / "zuerichsee" / "zuerichsee.depth"
LAKE_LEVEL = 405.96  # mittlerer Seespiegel Zuerichsee, m ue. M.
STEP = 10  # jede 10. Zeile/Spalte (bei 1-m-Raster = 10 m)
# Zielraster in WGS84
DLON = 0.0006  # ~45 m
DLAT = 0.0004  # ~45 m


def lv95_to_wgs84(e, n):
    y = (e - 2_600_000) / 1e6
    x = (n - 1_200_000) / 1e6
    lam = 2.6779094 + 4.728982 * y + 0.791484 * y * x + 0.1306 * y * x * x - 0.0436 * y ** 3
    phi = 16.9023892 + 3.238272 * x - 0.270978 * y * y - 0.002528 * x * x - 0.0447 * y * y * x - 0.0140 * x ** 3
    return phi * 100 / 36, lam * 100 / 36


def self_test():
    lat, lon = lv95_to_wgs84(2_600_000, 1_200_000)
    assert abs(lat - 46.95108) < 0.0005 and abs(lon - 7.43863) < 0.0005, (lat, lon)


def main():
    self_test()
    zf = zipfile.ZipFile(SRC)
    # Die Datei enthaelt viele 1x1-km-Kacheln (je ein ASCII-Raster) - alle einlesen
    names = [n for n in zf.namelist() if n.lower().endswith((".asc", ".txt", ".grd"))]
    if not names:
        sys.exit(f"kein ASCII-Raster in {SRC}: {zf.namelist()[:10]}")
    print(f"{len(names)} Kacheln in {SRC.name}")

    # Zielraster: Ausschnitt laut swisstopo-Metadaten (STAC bbox) des Zuerichsees
    lon_w, lat_s, lon_e, lat_n = 8.5207983, 47.1946069, 8.8287195, 47.368739
    gw = int((lon_e - lon_w) / DLON) + 1
    gh = int((lat_n - lat_s) / DLAT) + 1
    total = [0.0] * (gw * gh)
    count = [0] * (gw * gh)

    for t, name in enumerate(names):
        f = io.TextIOWrapper(zf.open(name), encoding="ascii", errors="replace")
        head = {}
        for _ in range(6):
            k, v = f.readline().split()
            head[k.lower()] = float(v)
        ncols, nrows, cell = int(head["ncols"]), int(head["nrows"]), head["cellsize"]
        x0 = head.get("xllcorner", head.get("xllcenter", 0.0) - cell / 2)
        y0 = head.get("yllcorner", head.get("yllcenter", 0.0) - cell / 2)
        nodata = head.get("nodata_value", -9999.0)
        for r in range(nrows):
            line = f.readline()
            if r % STEP:
                continue
            vals = line.split()
            n = y0 + (nrows - r - 0.5) * cell  # Zeile 0 = Norden
            for c in range(0, len(vals), STEP):
                v = float(vals[c])
                if v == nodata:
                    continue
                e = x0 + (c + 0.5) * cell
                lat, lon = lv95_to_wgs84(e, n)
                i = int((lon - lon_w) / DLON)
                j = int((lat_n - lat) / DLAT)
                if 0 <= i < gw and 0 <= j < gh:
                    total[j * gw + i] += v - LAKE_LEVEL
                    count[j * gw + i] += 1
        if t % 10 == 0:
            print(f"  Kachel {t + 1}/{len(names)}")

    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", encoding="ascii") as out:
        out.write("# swissBATHY3D Zuerichsee (c) swisstopo, relativ zum Seespiegel 405.96 m\n")
        out.write(f"# grid {gw} {gh} {lon_w + DLON / 2:.10f} {lat_n - DLAT / 2:.10f} {DLON:.12f} {-DLAT:.12f}\n")
        for j in range(gh):
            row = []
            for i in range(gw):
                k = j * gw + i
                row.append(f"{total[k] / count[k]:.2f}" if count[k] else "nan")
            out.write(" ".join(row) + "\n")
    filled = [total[k] / count[k] for k in range(gw * gh) if count[k]]
    print(f"{gw} x {gh} Zellen, {len(filled)} mit Daten, tiefste Stelle {min(filled):.1f} m -> {OUT}")


if __name__ == "__main__":
    main()
