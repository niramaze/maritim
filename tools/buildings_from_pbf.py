"""Plan B fuer Gebaeude & Co., wenn Overpass ueberlastet ist:
OSM-Auszug von Geofabrik (.osm.pbf) herunterladen und selbst lesen.

Daten (c) OpenStreetMap-Mitwirkende, ODbL. Auszug: https://download.geofabrik.de
Ergebnis: assets/coast/kiel.world im selben Format wie tools/fetch_buildings.py.

Eigener PBF-Leser (nur Standardbibliothek: zlib, struct, array, bisect).
Speichersparend: nur Knoten im Kiel-Ausschnitt, in kompakten Zahlenfeldern.
Aufruf:  python -I -u tools/buildings_from_pbf.py [pfad.osm.pbf]
"""

import array
import bisect
import importlib.util
import pathlib
import struct
import sys
import urllib.request
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
URL = "https://download.geofabrik.de/europe/germany/schleswig-holstein-latest.osm.pbf"
RAW = ROOT / "assets" / "raw" / "schleswig-holstein-latest.osm.pbf"
OUT = ROOT / "assets" / "coast" / "kiel.world"

# gemeinsame Regeln (Hoehen, Landnutzung) aus fetch_buildings.py laden (ohne sys.path)
_spec = importlib.util.spec_from_file_location("fb", pathlib.Path(__file__).with_name("fetch_buildings.py"))
fb = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fb)
S, W, N, E = fb.BBOX


# ---------------------------------------------------------------------------
# Protobuf von Hand
# ---------------------------------------------------------------------------

def varint(buf, i):
    shift = 0
    result = 0
    while True:
        b = buf[i]
        i += 1
        result |= (b & 0x7F) << shift
        if b < 0x80:
            return result, i
        shift += 7


def zigzag(v):
    return (v >> 1) ^ -(v & 1)


def fields(buf):
    """(feldnummer, wiretyp, wert) - Wert ist int oder memoryview."""
    i = 0
    n = len(buf)
    while i < n:
        key, i = varint(buf, i)
        f, wt = key >> 3, key & 7
        if wt == 0:
            v, i = varint(buf, i)
        elif wt == 2:
            ln, i = varint(buf, i)
            v = buf[i:i + ln]
            i += ln
        elif wt == 1:
            v = buf[i:i + 8]
            i += 8
        elif wt == 5:
            v = buf[i:i + 4]
            i += 4
        else:
            raise ValueError(f"Wiretyp {wt}")
        yield f, wt, v


def packed(buf):
    i = 0
    n = len(buf)
    out = []
    while i < n:
        v, i = varint(buf, i)
        out.append(v)
    return out


def blocks(path):
    """Alle OSMData-Bloecke als entpackte Bytes."""
    with open(path, "rb") as fh:
        while True:
            head = fh.read(4)
            if len(head) < 4:
                return
            (hlen,) = struct.unpack(">I", head)
            header = fh.read(hlen)
            btype, size = "", 0
            for f, _, v in fields(memoryview(header)):
                if f == 1:
                    btype = bytes(v).decode()
                elif f == 3:
                    size = v
            blob = fh.read(size)
            if btype != "OSMData":
                continue
            raw = None
            for f, _, v in fields(memoryview(blob)):
                if f == 1:
                    raw = bytes(v)
                elif f == 3:
                    raw = zlib.decompress(v)
            if raw is not None:
                yield memoryview(raw)


# ---------------------------------------------------------------------------
# Auswertung
# ---------------------------------------------------------------------------

def main():
    path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else RAW
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        print("lade", URL)
        req = urllib.request.Request(URL, headers={"User-Agent": "maritim-sim-datatool/0.1"})
        with urllib.request.urlopen(req, timeout=1800) as r, open(path, "wb") as out:
            while True:
                chunk = r.read(1 << 20)
                if not chunk:
                    break
                out.write(chunk)
        print(f"  {path.stat().st_size / 1e6:.0f} MB")

    # Knoten im Ausschnitt (IDs aufsteigend, wie in sortierten Auszuegen)
    ids = array.array("q")
    lats = array.array("i")  # Grad * 1e7
    lons = array.array("i")
    lines = []
    nb = nf = nu = 0
    nblocks = 0
    unsorted = False

    for blk in blocks(path):
        nblocks += 1
        strings = []
        gran, lat_off, lon_off = 100, 0, 0
        groups = []
        for f, _, v in fields(blk):
            if f == 1:
                strings = [bytes(s).decode("utf-8", "replace") for ff, _, s in fields(v) if ff == 1]
            elif f == 2:
                groups.append(v)
            elif f == 17:
                gran = v
            elif f == 19:
                lat_off = v
            elif f == 20:
                lon_off = v
        for g in groups:
            for f, _, v in fields(g):
                if f == 2:  # DenseNodes
                    nid_d, lat_d, lon_d = [], [], []
                    for ff, _, vv in fields(v):
                        if ff == 1:
                            nid_d = packed(vv)
                        elif ff == 8:
                            lat_d = packed(vv)
                        elif ff == 9:
                            lon_d = packed(vv)
                    nid = la = lo = 0
                    for a, b, c in zip(nid_d, lat_d, lon_d):
                        nid += zigzag(a)
                        la += zigzag(b)
                        lo += zigzag(c)
                        lat = (lat_off + gran * la) * 1e-9
                        lon = (lon_off + gran * lo) * 1e-9
                        if S - 0.01 <= lat <= N + 0.01 and W - 0.01 <= lon <= E + 0.01:
                            if ids and nid < ids[-1]:
                                unsorted = True
                            ids.append(nid)
                            lats.append(int(round(lat * 1e7)))
                            lons.append(int(round(lon * 1e7)))
                elif f == 3:  # Way
                    keys, vals, refs = [], [], []
                    for ff, _, vv in fields(v):
                        if ff == 2:
                            keys = packed(vv)
                        elif ff == 3:
                            vals = packed(vv)
                        elif ff == 8:
                            refs = packed(vv)
                    if not keys:
                        continue
                    tags = {strings[k]: strings[x] for k, x in zip(keys, vals)}
                    kind = None
                    if "building" in tags and tags["building"] != "no":
                        kind = "B"
                    elif tags.get("route") == "ferry":
                        kind = "F"
                    else:
                        for (k, val), name in fb.LANDUSE.items():
                            if tags.get(k) == val:
                                kind = "U:" + name
                                break
                    if kind is None:
                        continue
                    pts = []
                    ref = 0
                    ok = True
                    for r in refs:
                        ref += zigzag(r)
                        j = bisect.bisect_left(ids, ref)
                        if j >= len(ids) or ids[j] != ref:
                            ok = False
                            break
                        pts.append(f"{lats[j] * 1e-7:.6f} {lons[j] * 1e-7:.6f}")
                    if not ok or len(pts) < 2:
                        continue
                    coords = " ".join(pts)
                    if kind == "B":
                        lines.append(f"B|{fb.height_of(tags):.1f}|{fb.clean(tags['building'])}|{coords}")
                        nb += 1
                    elif kind == "F":
                        lines.append(f"F|{fb.clean(tags.get('name', ''))}|{coords}")
                        nf += 1
                    else:
                        lines.append(f"U|{kind[2:]}|{coords}")
                        nu += 1
        if nblocks % 200 == 0:
            print(f"  Block {nblocks}: {len(ids)} Knoten im Ausschnitt, {nb} Gebaeude")

    if unsorted:
        print("WARNUNG: Knoten-IDs nicht sortiert - Ergebnis kann unvollstaendig sein")
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"gespeichert: {OUT}  Gebaeude {nb}, Faehrrouten {nf}, Landnutzung {nu}")


if __name__ == "__main__":
    main()
