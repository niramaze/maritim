"""Laedt das EMODnet-Hoehenmodell (Wassertiefe + Landhoehe) fuer ein Gebiet
und speichert es als Textdatei fuer das Spiel.

Aufruf:  python tools/fetch_depth.py
Ausgabe: assets/coast/kiel.depth

Quelle: EMODnet Bathymetry Consortium, EMODnet Digital Bathymetry (DTM),
Coverage "emodnet:mean", Aufloesung 1/16 Bogenminute. Lizenz CC BY 4.0.

Format der Ausgabe:
    # grid W H LON0 LAT0 DLON DLAT    (LON0/LAT0 = Mitte der ersten Zelle, DLAT < 0)
    danach H Zeilen mit je W Hoehenwerten in Metern (negativ = unter NN), "nan" = keine Daten
Es wird nur die Python-Standardbibliothek benoetigt (eigener kleiner TIFF-Leser).
"""

import math
import pathlib
import struct
import urllib.parse
import urllib.request
import zlib

BBOX = (54.30, 10.02, 54.56, 10.42)  # Sued, West, Nord, Ost (wie fetch_coast.py)
RES = 1.0 / 960.0  # 1/16 Bogenminute = native Aufloesung
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "coast" / "kiel.depth"
URL = "https://ows.emodnet-bathymetry.eu/wcs"

TYPE_SIZE = {1: 1, 2: 1, 3: 2, 4: 4, 5: 8, 11: 4, 12: 8, 16: 8}
TYPE_FMT = {1: "B", 3: "H", 4: "I", 11: "f", 12: "d", 16: "Q"}


def read_tiff(data: bytes):
    """Minimaler GeoTIFF-Leser: 1 Kanal float32, unkomprimiert oder Deflate."""
    bo = "<" if data[:2] == b"II" else ">"
    ifd = struct.unpack(bo + "I", data[4:8])[0]
    count = struct.unpack(bo + "H", data[ifd : ifd + 2])[0]
    tags = {}
    for i in range(count):
        e = ifd + 2 + i * 12
        tag, typ, cnt = struct.unpack(bo + "HHI", data[e : e + 8])
        size = TYPE_SIZE.get(typ, 1) * cnt
        raw = data[e + 8 : e + 8 + size] if size <= 4 else data[struct.unpack(bo + "I", data[e + 8 : e + 12])[0] :][:size]
        fmt = TYPE_FMT.get(typ)
        tags[tag] = list(struct.unpack(bo + fmt * cnt, raw)) if fmt else raw

    w, h = tags[256][0], tags[257][0]
    if tags.get(258, [32])[0] != 32 or tags.get(339, [3])[0] != 3:
        raise ValueError("erwartet float32")
    compression = tags.get(259, [1])[0]
    if compression not in (1, 8, 32946):
        raise ValueError(f"Kompression {compression} nicht unterstuetzt")

    def decode(chunk):
        return zlib.decompress(chunk) if compression != 1 else chunk

    grid = [[math.nan] * w for _ in range(h)]
    if 322 in tags:  # gekachelt
        tw, th = tags[322][0], tags[323][0]
        across = (w + tw - 1) // tw
        for k, (off, n) in enumerate(zip(tags[324], tags[325])):
            vals = struct.unpack(bo + "f" * (tw * th), decode(data[off : off + n])[: tw * th * 4])
            tx, ty = (k % across) * tw, (k // across) * th
            for r in range(th):
                if ty + r >= h:
                    break
                for c in range(tw):
                    if tx + c < w:
                        grid[ty + r][tx + c] = vals[r * tw + c]
    else:  # Streifen
        rps = tags.get(278, [h])[0]
        for k, (off, n) in enumerate(zip(tags[273], tags[279])):
            chunk = decode(data[off : off + n])
            rows = min(rps, h - k * rps)
            vals = struct.unpack(bo + "f" * (w * rows), chunk[: w * rows * 4])
            for r in range(rows):
                grid[k * rps + r] = list(vals[r * w : (r + 1) * w])

    # Georeferenz: ModelTransformation (34264) oder Tiepoint (33922) + PixelScale (33550)
    if 34264 in tags:
        m = tags[34264]
        dlon, lon_edge, dlat, lat_edge = m[0], m[3], m[5], m[7]
    else:
        tp, sc = tags[33922], tags[33550]
        dlon, dlat, lon_edge, lat_edge = sc[0], -sc[1], tp[3], tp[4]
    return w, h, grid, lon_edge, lat_edge, dlon, dlat



def main():
    params = {
        "service": "WCS",
        "version": "1.0.0",
        "request": "GetCoverage",
        "coverage": "emodnet:mean",
        "crs": "EPSG:4326",
        "bbox": f"{BBOX[1]},{BBOX[0]},{BBOX[3]},{BBOX[2]}",
        "format": "GeoTIFF",
        "resx": f"{RES:.16f}",
        "resy": f"{RES:.16f}",
        "interpolation": "nearest",
    }
    req = urllib.request.Request(
        URL + "?" + urllib.parse.urlencode(params),
        headers={"User-Agent": "maritim-prototype/0.1 (bathymetry import)"},
    )
    with urllib.request.urlopen(req, timeout=240) as resp:
        data = resp.read()
    if data[:2] not in (b"II", b"MM"):
        raise SystemExit("Keine TIFF-Antwort:\n" + data[:500].decode(errors="replace"))

    w, h, grid, lon_edge, lat_edge, dlon, dlat = read_tiff(data)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", encoding="ascii") as f:
        f.write("# EMODnet Digital Bathymetry (DTM) emodnet:mean, EMODnet Bathymetry Consortium, CC BY 4.0\n")
        f.write(f"# grid {w} {h} {lon_edge + dlon / 2:.10f} {lat_edge + dlat / 2:.10f} {dlon:.12f} {dlat:.12f}\n")
        for row in grid:
            f.write(" ".join("nan" if not math.isfinite(v) or abs(v) > 1e4 else f"{v:.2f}" for v in row) + "\n")

    vals = [v for row in grid for v in row if math.isfinite(v) and abs(v) < 1e4]
    print(f"{w} x {h} Zellen, {min(vals):.1f} .. {max(vals):.1f} m -> {OUT}")


if __name__ == "__main__":
    main()
