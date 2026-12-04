"""Europa-Katalog der befahrbaren Seen (nur Python-Standardbibliothek).

Quelle: HydroLAKES v1.0 (Messager et al. 2016, CC BY 4.0), https://www.hydrosheds.org/products/hydrolakes
Liest die DBF-Tabelle direkt aus der ZIP (Datenstrom, 377 MB), behaelt Seen in Europa ab MIN_AREA km^2
(Untergrenze Tuerlersee: in HydroLAKES 0,43 km^2) und schreibt assets/europe/seen.txt:
    id|name|land|breite|laenge|flaeche_km2|hoehe_m|tiefe_mittel_m
Breite/Laenge = Abflusspunkt (Pour point) des Sees; der Ausschnitt einer Region kommt spaeter aus OSM.
"""

import pathlib
import struct
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
ZIP = ROOT / "assets" / "raw" / "europa" / "HydroLAKES_points_v10_shp.zip"
OUT = ROOT / "assets" / "europe" / "seen.txt"
MIN_AREA = float(__import__("os").environ.get("MARITIM_MIN_KM2", "0.4"))
# Europa grob (inkl. Island, ohne Ural-Osten); Continent-Feld zusaetzlich
BOX = (34.0, -25.0, 72.0, 45.0)


def main():
    if not ZIP.exists():
        sys.exit(f"{ZIP} fehlt: https://data.hydrosheds.org/file/hydrolakes/HydroLAKES_points_v10_shp.zip")
    with zipfile.ZipFile(ZIP) as z:
        name = next(n for n in z.namelist() if n.endswith(".dbf"))
        with z.open(name) as f:
            head = f.read(32)
            n_rec, hlen, rlen = struct.unpack("<IHH", head[4:12])
            fields = []
            rest = f.read(hlen - 32)
            for i in range(0, len(rest) - 1, 32):
                d = rest[i:i + 32]
                if d[0] == 0x0D:
                    break
                fname = d[:11].split(b"\0")[0].decode("ascii")
                fields.append((fname, d[11:12].decode(), d[16]))
            pos, offs = 1, {}
            for fname, _, flen in fields:
                offs[fname] = (pos, flen)
                pos += flen
            print(f"{n_rec} Seen, Felder: {[x[0] for x in fields]}")

            def get(rec, k):
                p, l = offs[k]
                return rec[p:p + l].decode("latin-1").strip()

            rows = []
            for _ in range(n_rec):
                rec = f.read(rlen)
                if len(rec) < rlen:
                    break
                if get(rec, "Continent") != "Europe":
                    continue
                area = float(get(rec, "Lake_area") or 0)
                if area < MIN_AREA:
                    continue
                lat, lon = float(get(rec, "Pour_lat")), float(get(rec, "Pour_long"))
                if not (BOX[0] <= lat <= BOX[2] and BOX[1] <= lon <= BOX[3]):
                    continue
                rows.append((get(rec, "Hylak_id"), get(rec, "Lake_name").replace("|", "/"), get(rec, "Country"),
                             lat, lon, area, float(get(rec, "Elevation") or 0), float(get(rec, "Depth_avg") or 0)))
    rows.sort(key=lambda r: -r[5])
    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", encoding="utf-8") as o:
        o.write(f"# HydroLAKES v1.0 (Messager et al. 2016), CC BY 4.0 - Seen in Europa ab {MIN_AREA} km2\n")
        o.write("# id|name|land|breite|laenge|flaeche_km2|hoehe_m|tiefe_mittel_m\n")
        for r in rows:
            o.write(f"{r[0]}|{r[1]}|{r[2]}|{r[3]:.5f}|{r[4]:.5f}|{r[5]:.2f}|{r[6]:.0f}|{r[7]:.1f}\n")
    print(f"{len(rows)} Seen -> {OUT}")


if __name__ == "__main__":
    main()
