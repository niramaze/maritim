"""Satellitenbild (Sentinel-2, wolkenfrei) fuer die Kieler Foerde holen.

Quelle: "Sentinel-2 cloudless 2016" von EOX IT Services GmbH
(enthaelt modifizierte Copernicus-Sentinel-Daten 2016), Lizenz CC BY 4.0.
https://s2maps.eu  -  nur die Ausgabe 2016 ist CC BY (spaetere: CC BY-NC-SA).

Ergebnis: assets/coast/kiel_sat.png (gleicher Ausschnitt wie fetch_coast.py),
Bild in geographischen Koordinaten (EPSG:4326), Norden oben.
Nur Python-Standardbibliothek.
"""

import pathlib
import sys
import urllib.parse
import urllib.request

from region_env import BBOX, RAW, USER_AGENT, out  # Region: MARITIM_REGION
# ~10 m pro Pixel (Sentinel-2-Aufloesung)
# ~10 m je Pixel (Sentinel-2), hoechstens 4096 (Kiel: 2600 x 2900)
import math as _m
_H_M = (BBOX[2] - BBOX[0]) * 111_320
_W_M = (BBOX[3] - BBOX[1]) * 111_320 * _m.cos(_m.radians((BBOX[0] + BBOX[2]) / 2))
_F = min(1.0, 4096 / max(_H_M / 10, _W_M / 10))
WIDTH = max(64, int(_W_M / 10 * _F))
HEIGHT = max(64, int(_H_M / 10 * _F))
URL = "https://tiles.maps.eox.at/wms"

OUT = out("_sat.png")


def main() -> None:
    params = {
        "service": "WMS",
        "request": "GetMap",
        "version": "1.1.1",
        "layers": "s2cloudless",
        "styles": "",
        "srs": "EPSG:4326",
        "bbox": f"{BBOX[1]},{BBOX[0]},{BBOX[3]},{BBOX[2]}",
        "width": str(WIDTH),
        "height": str(HEIGHT),
        "format": "image/png",
    }
    url = URL + "?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    print("lade", url)
    with urllib.request.urlopen(req, timeout=300) as r:
        data = r.read()
        ctype = r.headers.get("Content-Type", "")
    if data.startswith(b"\xff\xd8"):
        # Server liefert JPEG; als .jpg speichern und in PNG umwandeln (Linux: ImageMagick,
        # Windows: tools/jpg_to_png.ps1)
        jpg = OUT.with_suffix(".jpg")
        jpg.write_bytes(data)
        print(f"gespeichert: {jpg} ({len(data) / 1e6:.1f} MB, JPEG)")
        import shutil
        import subprocess
        tool = shutil.which("magick") or shutil.which("convert")
        if tool:
            subprocess.run([tool, str(jpg), str(OUT)], check=True)
            print(f"umgewandelt: {OUT}")
        return
    if not data.startswith(b"\x89PNG"):
        print("Antwort ist kein PNG:", ctype, data[:400], file=sys.stderr)
        sys.exit(1)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(data)
    print(f"gespeichert: {OUT} ({len(data) / 1e6:.1f} MB)")


if __name__ == "__main__":
    main()
