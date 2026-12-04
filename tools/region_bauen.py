"""Baut eine komplette Region fuer Maritim aus offenen Daten (nur Python-Standardbibliothek).

Aufruf:
    python3 tools/region_bauen.py <id> "<Name>" <sued> <west> <nord> <ost> [--start <breite> <laenge>]
Beispiel:
    python3 tools/region_bauen.py tuerlersee "Türlersee" 47.262 8.483 47.284 8.511

Schritte (jeder Schritt speichert sofort, ein neuer Aufruf setzt fort - Regel 20):
  1. Ufer: OSM natural=coastline + Wasserflaechen (natural=water, waterway=riverbank, inkl. Multipolygone)
     -> <id>.coast. Seeflaechen werden so gedreht, dass wie bei der Kuestenlinie Land links liegt
     (Aussenring im Uhrzeigersinn, Inseln gegen den Uhrzeigersinn).
  2. Gelaende: Copernicus DEM GLO-30 (alle noetigen 1-Grad-Kacheln) -> <id>.land, relativ zum Wasserspiegel;
     dazu die Ferne (20 km Rand, ~90 m) -> <id>.fern + <id>_fern.png (Satellit), damit es weitergeht.
     Nur Ferne nachruesten:  python3 tools/region_bauen.py kiel --nur-fern
  3. Wasserspiegel: Meer = 0; See = OSM 'ele' oder Uferhoehe aus dem Gelaende. Gewaesser auf anderer Hoehe
     (Teiche am Hang) werden weggelassen, sonst entstuenden Loecher im Gelaende.
  4. Startpunkt: Stelle im Hauptgewaesser mit dem groessten Uferabstand (oder --start).
  5. Seekarte/Stege/Molen, Seezeichen, Sektorenfeuer, Gebaeude/Landnutzung, Satellitenbild, bei Meer Tiefen
     (EMODnet) - mit den vorhandenen fetch_*-Werkzeugen (MARITIM_REGION=<id>).

Quellen/Lizenzen: OpenStreetMap (ODbL), Copernicus DEM GLO-30, Sentinel-2 cloudless 2016 (EOX, CC BY 4.0),
EMODnet Bathymetry (CC BY 4.0).
"""

import json
import math
import os
import pathlib
import struct
import subprocess
import sys
import urllib.request
import zlib
from itertools import accumulate

ROOT = pathlib.Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
UA = "maritim-datenwerkzeug/0.2 (Schiffssimulator, Einzelnutzer)"
EARTH = 6_371_000.0
MIN_WATER_AREA = 500.0  # m^2, kleinere Wasserflaechen weglassen
LEVEL_TOLERANCE = 3.0  # m, Gewaesser mit anderem Spiegel weglassen


# ---------------------------------------------------------------------------
# Hilfen
# ---------------------------------------------------------------------------

def local(lat, lon, lat0, lon0):
    """(Breite, Laenge) -> (Ost, Nord) in Metern um einen Bezugspunkt."""
    return (
        math.radians(lon - lon0) * EARTH * math.cos(math.radians(lat0)),
        math.radians(lat - lat0) * EARTH,
    )


def ring_area(ring, lat0, lon0):
    """Vorzeichenbehaftete Flaeche (m^2) in Ost/Nord: positiv = gegen den Uhrzeigersinn."""
    pts = [local(a, b, lat0, lon0) for a, b in ring]
    s = 0.0
    for i in range(len(pts)):
        x1, y1 = pts[i]
        x2, y2 = pts[(i + 1) % len(pts)]
        s += x1 * y2 - x2 * y1
    return s / 2


def join_ways(ways):
    """Wege (Listen von (lat, lon)) an gleichen Endpunkten zu Ringen verbinden."""
    ways = [list(w) for w in ways if len(w) >= 2]
    rings = []
    while ways:
        cur = ways.pop(0)
        changed = True
        while cur[0] != cur[-1] and changed:
            changed = False
            for i, w in enumerate(ways):
                if w[0] == cur[-1]:
                    cur += w[1:]
                elif w[-1] == cur[-1]:
                    cur += w[-2::-1]
                elif w[-1] == cur[0]:
                    cur = w[:-1] + cur
                elif w[0] == cur[0]:
                    cur = w[:0:-1] + cur
                else:
                    continue
                ways.pop(i)
                changed = True
                break
        if cur[0] == cur[-1] and len(cur) >= 4:
            rings.append(cur)
    return rings


def point_in_rings(lat, lon, rings):
    """Gerade-ungerade-Regel ueber alle Ringe eines Polygons (Loecher zaehlen mit)."""
    inside = False
    for ring in rings:
        n = len(ring)
        j = n - 1
        for i in range(n):
            yi, xi = ring[i]
            yj, xj = ring[j]
            if (yi > lat) != (yj > lat) and lon < (xj - xi) * (lat - yi) / (yj - yi + 1e-15) + xi:
                inside = not inside
            j = i
    return inside


def overpass(query, cache):
    if cache.exists():
        return json.loads(cache.read_text(encoding="utf-8"))
    sys.path.insert(0, str(TOOLS))
    os.environ.setdefault("MARITIM_REGION", "kiel")
    from region_env import overpass as op  # gleiche Wiederholung/Ersatz-Server wie alle Werkzeuge

    body = op(query)
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_bytes(body)
    return json.loads(body)


# ---------------------------------------------------------------------------
# 1. Ufer
# ---------------------------------------------------------------------------

def fetch_water(bbox, raw):
    s, w, n, e = bbox
    bb = f"{s},{w},{n},{e}"
    q = f"""
[out:json][timeout:240];
(
  way["natural"="coastline"]({bb});
  way["natural"="water"]({bb});
  relation["natural"="water"]({bb});
  way["waterway"="riverbank"]({bb});
  relation["waterway"="riverbank"]({bb});
  way["water"~"^(lake|river|reservoir|canal|harbour|lagoon|basin)$"]({bb});
);
out geom;
"""
    return overpass(q, raw / "wasser.json")


def water_polygons(data):
    """-> (Kuestenlinien, Polygone). Polygon = dict(rings=[aussen, loecher...], ele, name, outer=n)."""
    coast, polys = [], []
    for el in data.get("elements", []):
        tags = el.get("tags", {})
        ele = None
        try:
            ele = float(tags.get("ele", "").replace(",", ".").split()[0])
        except (ValueError, IndexError):
            pass
        if el["type"] == "way":
            pts = [(g["lat"], g["lon"]) for g in el.get("geometry", [])]
            if tags.get("natural") == "coastline":
                coast.append(pts)
            elif len(pts) >= 4 and pts[0] == pts[-1]:
                polys.append({"outer": [pts], "inner": [], "ele": ele, "name": tags.get("name", "")})
        elif el["type"] == "relation":
            outer = [[(g["lat"], g["lon"]) for g in m.get("geometry", [])] for m in el.get("members", [])
                     if m.get("role") == "outer" and m.get("type") == "way"]
            inner = [[(g["lat"], g["lon"]) for g in m.get("geometry", [])] for m in el.get("members", [])
                     if m.get("role") == "inner" and m.get("type") == "way"]
            o, i = join_ways(outer), join_ways(inner)
            if o:
                polys.append({"outer": o, "inner": i, "ele": ele, "name": tags.get("name", "")})
    return coast, polys


# ---------------------------------------------------------------------------
# 2. Gelaende (Copernicus DEM GLO-30, Cloud-Optimized GeoTIFF)
# ---------------------------------------------------------------------------

def ifd(d):
    off = struct.unpack("<I", d[4:8])[0]
    n = struct.unpack("<H", d[off:off + 2])[0]
    size = {3: 2, 4: 4, 12: 8}
    fmt = {3: "H", 4: "I", 12: "d"}
    tags = {}
    for i in range(n):
        ent = d[off + 2 + 12 * i: off + 14 + 12 * i]
        tag, typ, cnt = struct.unpack("<HHI", ent[:8])
        if typ not in fmt:
            continue
        sz = size[typ] * cnt
        raw = ent[8:8 + sz] if sz <= 4 else d[struct.unpack("<I", ent[8:12])[0]:][:sz]
        tags[tag] = struct.unpack("<" + fmt[typ] * cnt, raw)
    return tags


def decode_tile(blob, tw, th):
    """Deflate + Gleitkomma-Praediktor (TIFF Predictor 3), float32."""
    raw = zlib.decompress(blob)
    rows = []
    rb = tw * 4
    for y in range(th):
        row = raw[y * rb:(y + 1) * rb]
        b = bytes(v & 0xFF for v in accumulate(row))
        inter = bytearray(rb)
        for k in range(4):
            inter[k::4] = b[k * tw:(k + 1) * tw]
        rows.append(struct.unpack(f">{tw}f", bytes(inter)))
    return rows


class DemTile:
    def __init__(self, lat, lon, raw_dir):
        ns = f"N{lat:02d}" if lat >= 0 else f"S{-lat:02d}"
        ew = f"E{lon:03d}" if lon >= 0 else f"W{-lon:03d}"
        name = f"Copernicus_DSM_COG_10_{ns}_00_{ew}_00_DEM"
        path = raw_dir / f"cop30_{ns}_{ew}.tif"
        self.ok = False
        if not path.exists():
            url = f"https://copernicus-dem-30m.s3.amazonaws.com/{name}/{name}.tif"
            print("  lade", url)
            try:
                req = urllib.request.Request(url, headers={"User-Agent": UA})
                with urllib.request.urlopen(req, timeout=600) as r:
                    data = r.read()
            except Exception as ex:  # Meereskacheln gibt es nicht (404) -> Hoehe 0
                print("  keine Kachel:", ex)
                return
            if data[:2] != b"II":
                print("  keine TIFF-Antwort")
                return
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        d = path.read_bytes()
        t = ifd(d)
        self.d = d
        self.w, self.h = t[256][0], t[257][0]
        self.tw, self.th = t[322][0], t[323][0]
        assert t[259][0] == 8 and t[258][0] == 32 and t.get(317, (1,))[0] == 3, "erwartet Deflate/float32/Praediktor 3"
        self.offs, self.cnts = t[324], t[325]
        self.sx, self.sy = t[33550][0], t[33550][1]
        self.lon_e, self.lat_e = t[33922][3], t[33922][4]
        self.tiles_x = (self.w + self.tw - 1) // self.tw
        self.cache = {}
        self.ok = True

    def value(self, lat, lon):
        if not self.ok:
            return 0.0
        c = int((lon - self.lon_e) / self.sx)
        r = int((self.lat_e - lat) / self.sy)
        if not (0 <= c < self.w and 0 <= r < self.h):
            return float("nan")
        k = (c // self.tw, r // self.th)
        if k not in self.cache:
            i = k[1] * self.tiles_x + k[0]
            self.cache[k] = decode_tile(self.d[self.offs[i]:self.offs[i] + self.cnts[i]], self.tw, self.th)
        v = self.cache[k][r % self.th][c % self.tw]
        return v if v == v and v > -100 else float("nan")


class Dem:
    def __init__(self, raw_dir):
        self.raw = raw_dir
        self.tiles = {}

    def value(self, lat, lon):
        k = (math.floor(lat), math.floor(lon))
        if k not in self.tiles:
            self.tiles[k] = DemTile(k[0], k[1], self.raw)
        return self.tiles[k].value(lat, lon)

    def spacing(self, lat, lon):
        self.value(lat, lon)
        t = self.tiles[(math.floor(lat), math.floor(lon))]
        return (t.sx, t.sy) if t.ok else (1 / 3600, 1 / 3600)


def build_land(dem, bbox):
    """Raster ueber den Ausschnitt in Kachel-Aufloesung, 5x5-Median gegen Haeuser/Baumkronen."""
    s, w, n, e = bbox
    sx, sy = dem.spacing((s + n) / 2, (w + e) / 2)
    gw = int((e - w) / sx) + 1
    gh = int((n - s) / sy) + 1
    print(f"  Gelaende {gw} x {gh} Zellen")
    grid = [[dem.value(n - (r + 0.5) * sy, w + (c + 0.5) * sx) for c in range(gw)] for r in range(gh)]
    R = 2
    out = []
    for y in range(gh):
        row = []
        for x in range(gw):
            win = [grid[yy][xx] for yy in range(max(0, y - R), min(gh, y + R + 1))
                   for xx in range(max(0, x - R), min(gw, x + R + 1)) if grid[yy][xx] == grid[yy][xx]]
            if win:
                win.sort()
                row.append(win[len(win) // 2])
            else:
                row.append(float("nan"))
        out.append(row)
    return out, (w + 0.5 * sx, n - 0.5 * sy, sx, -sy)


# ---------------------------------------------------------------------------
# Pegel (Fluesse/Kanaele mit Gefaelle): Wasserspiegelhoehe je Zelle
# ---------------------------------------------------------------------------

PEGEL_STEP = 50.0  # m


def rasterize(rings, s, w, n, e, dlat, dlon, gw, gh):
    """Zellen (r, c) innerhalb der Ringe (gerade-ungerade-Regel) per Zeilenabtastung."""
    edges = []
    for ring in rings:
        for i in range(len(ring) - 1):
            edges.append((ring[i], ring[i + 1]))
    cells = set()
    for r in range(gh):
        lat = n - (r + 0.5) * dlat
        xs = []
        for (a_lat, a_lon), (b_lat, b_lon) in edges:
            if (a_lat > lat) != (b_lat > lat):
                xs.append(a_lon + (lat - a_lat) * (b_lon - a_lon) / (b_lat - a_lat))
        xs.sort()
        for k in range(0, len(xs) - 1, 2):
            c0 = max(0, int((xs[k] - w) / dlon - 0.5) + 1)
            c1 = min(gw - 1, int((xs[k + 1] - w) / dlon - 0.5))
            for c in range(c0, c1 + 1):
                cells.add((r, c))
    return cells


def build_pegel(polys, bbox, dem):
    """Wasserspiegel (m ue. NN) je 50-m-Zelle: DEM ueber Wasser (Copernicus glaettet Gewaesser),
    Median ueber Nachbar-Wasserzellen, dann zum Land hin fortgesetzt (naechste Wasserzelle)."""
    s, w, n, e = bbox
    lat_c = (s + n) / 2
    dlat = PEGEL_STEP / 111_320
    dlon = PEGEL_STEP / (111_320 * math.cos(math.radians(lat_c)))
    gw, gh = int((e - w) / dlon) + 1, int((n - s) / dlat) + 1
    wet = set()
    for p in polys:
        wet |= rasterize(p["outer"] + p["inner"], s, w, n, e, dlat, dlon, gw, gh)
    print(f"  Pegel {gw} x {gh} Zellen, {len(wet)} Wasserzellen")
    raw = {}
    for (r, c) in wet:
        v = dem.value(n - (r + 0.5) * dlat, w + (c + 0.5) * dlon)
        if v == v:
            raw[(r, c)] = v
    grid = {}
    R = 3
    for (r, c) in raw:
        win = sorted(raw[(rr, cc)] for rr in range(r - R, r + R + 1) for cc in range(c - R, c + R + 1) if (rr, cc) in raw)
        grid[(r, c)] = win[len(win) // 2]
    # zum Land hin fortsetzen (Breitensuche), damit die Interpolation am Ufer stimmt
    from collections import deque
    q = deque(grid.keys())
    while q:
        r, c = q.popleft()
        v = grid[(r, c)]
        for rr, cc in ((r + 1, c), (r - 1, c), (r, c + 1), (r, c - 1)):
            if 0 <= rr < gh and 0 <= cc < gw and (rr, cc) not in grid:
                grid[(rr, cc)] = v
                q.append((rr, cc))
    return grid, (gw, gh, w + 0.5 * dlon, n - 0.5 * dlat, dlon, -dlat)


# ---------------------------------------------------------------------------
# Ferne: grobes Gelaende + Satellitenbild rund um die Region ("es geht weiter")
# ---------------------------------------------------------------------------

FERN_KM = 20.0  # so weit reicht die Ferne ueber den Ausschnitt hinaus
FERN_STEP = 3 / 3600  # ~90 m


def build_far(bbox, level, prefix, dem):
    s, w, n, e = bbox
    lat_c = (s + n) / 2
    dlat = FERN_KM / 111.32
    dlon = FERN_KM / (111.32 * math.cos(math.radians(lat_c)))
    fs, fw, fn, fe = s - dlat, w - dlon, n + dlat, e + dlon
    sx = FERN_STEP / max(0.2, math.cos(math.radians(lat_c)))  # Zellen ungefaehr quadratisch
    sy = FERN_STEP
    gw, gh = int((fe - fw) / sx) + 1, int((fn - fs) / sy) + 1
    print(f"  Ferne {gw} x {gh} Zellen ({FERN_KM:.0f} km Rand)")
    out = ROOT / f"{prefix}.fern"
    with open(out, "w", encoding="ascii") as f:
        f.write("# Copernicus DEM GLO-30 (c) DLR e.V. 2010-2014 / Airbus DS 2014-2018, Copernicus / EU / ESA\n")
        f.write(f"# Ferne, relativ zum Wasserspiegel {level:.1f} m ue. NN\n")
        f.write(f"# grid {gw} {gh} {fw + 0.5 * sx:.10f} {fn - 0.5 * sy:.10f} {sx:.12f} {-sy:.12f}\n")
        for r in range(gh):
            row = []
            for c in range(gw):
                v = dem.value(fn - (r + 0.5) * sy, fw + (c + 0.5) * sx)
                row.append("nan" if v != v else f"{v - level:.0f}")
            f.write(" ".join(row) + "\n")
    print(f"  -> {prefix}.fern")
    # Satellitenbild der Ferne (EOX Sentinel-2 cloudless 2016, CC BY 4.0)
    import urllib.parse
    h_m = (fn - fs) * 111_320
    w_m = (fe - fw) * 111_320 * math.cos(math.radians(lat_c))
    k = min(1.0, 4096 / max(h_m / 10, w_m / 10))
    params = {
        "service": "WMS", "request": "GetMap", "version": "1.1.1", "layers": "s2cloudless", "styles": "",
        "srs": "EPSG:4326", "bbox": f"{fw},{fs},{fe},{fn}", "width": str(max(64, int(w_m / 10 * k))),
        "height": str(max(64, int(h_m / 10 * k))), "format": "image/png",
    }
    url = "https://tiles.maps.eox.at/wms?" + urllib.parse.urlencode(params)
    png = ROOT / f"{prefix}_fern.png"
    try:
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        with urllib.request.urlopen(req, timeout=300) as r:
            data = r.read()
        if data.startswith(b"\x89PNG"):
            png.write_bytes(data)
        elif data.startswith(b"\xff\xd8"):
            import shutil
            jpg = png.with_suffix(".jpg")
            jpg.write_bytes(data)
            tool = shutil.which("magick") or shutil.which("convert")
            if tool:
                subprocess.run([tool, str(jpg), str(png)], check=True)
                jpg.unlink()
        print(f"  -> {png.name} ({params['width']} x {params['height']})")
    except Exception as ex:
        print("  Satellitenbild Ferne fehlgeschlagen:", ex)
    return fs, fw, fn, fe


# ---------------------------------------------------------------------------
# Hauptablauf
# ---------------------------------------------------------------------------

def main():
    a = sys.argv[1:]
    if len(a) == 2 and a[1] == "--nur-fern":
        # nur die Ferne fuer eine vorhandene Region (z. B. kiel) nachruesten
        os.environ["MARITIM_REGION"] = a[0]
        sys.path.insert(0, str(TOOLS))
        import region_env as re_
        pre = str(re_.PREFIX.relative_to(ROOT))
        far = build_far(re_.BBOX, re_.WATER_LEVEL, pre, Dem(ROOT / "assets" / "raw"))
        print("Ferne:", far)
        return
    if len(a) < 6:
        print(__doc__)
        sys.exit(1)
    rid, name = a[0], a[1]
    bbox = tuple(float(v) for v in a[2:6])
    start = None
    pegel = "--pegel" in a
    if "--start" in a:
        i = a.index("--start")
        start = (float(a[i + 1]), float(a[i + 2]))
    s, w, n, e = bbox
    lat0, lon0 = (s + n) / 2, (w + e) / 2
    rdir = ROOT / "assets" / "regions" / rid
    raw = ROOT / "assets" / "raw" / rid
    rdir.mkdir(parents=True, exist_ok=True)
    prefix = f"assets/regions/{rid}/{rid}"
    log = open(rdir / "bauen.log", "a", encoding="utf-8")  # Regel 16: Ergebnis uebersteht Abbrueche

    class Tee:
        def write(self, t):
            sys.__stdout__.write(t)
            log.write(t)
            log.flush()

        def flush(self):
            sys.__stdout__.flush()

    sys.stdout = Tee()

    print("1/5 Ufer (OSM)")
    coast, polys = water_polygons(fetch_water(bbox, raw))
    print(f"  {len(coast)} Kuestenlinien, {len(polys)} Wasserflaechen")
    sea = bool(coast)

    print("2/5 Gelaende (Copernicus)")
    dem = Dem(ROOT / "assets" / "raw")

    def shore_level(p):
        if p["ele"] is not None:
            return p["ele"]
        ring = max(p["outer"], key=len)
        step = max(1, len(ring) // 200)
        hs = sorted(h for h in (dem.value(la, lo) for la, lo in ring[::step]) if h == h)
        return hs[len(hs) // 10] if hs else 0.0

    for p in polys:
        p["area"] = sum(abs(ring_area(r, lat0, lon0)) for r in p["outer"]) - sum(
            abs(ring_area(r, lat0, lon0)) for r in p["inner"])
    polys = [p for p in polys if p["area"] >= MIN_WATER_AREA]

    # Hauptgewaesser: enthaelt den Startpunkt, sonst das groesste
    main_poly = None
    if start:
        for p in polys:
            if point_in_rings(start[0], start[1], p["outer"] + p["inner"]):
                main_poly = p
                break
    if main_poly is None and polys and not sea:
        main_poly = max(polys, key=lambda p: p["area"])
    level = 0.0 if sea else shore_level(main_poly) if main_poly else 0.0
    pegel_grid = None
    if pegel:
        # Fluss/Kanal mit Gefaelle: alle Wasserflaechen, Pegel je Zelle, Bezug = Pegel am Startpunkt
        pegel_grid, pegel_hdr = build_pegel(polys, bbox, dem)
        if start:
            gw_, gh_, lon0_, lat0_, dlon_, dlat_ = pegel_hdr
            rc = (int(round((start[0] - lat0_) / dlat_)), int(round((start[1] - lon0_) / dlon_)))
            level = pegel_grid.get(rc, level)
    print(f"  Wasserspiegel {level:.1f} m ue. NN" + (f" ({main_poly['name']})" if main_poly else ""))
    kept = [p for p in polys if pegel or p is main_poly or abs(shore_level(p) - level) <= LEVEL_TOLERANCE]
    if pegel_grid is not None:
        gw_, gh_, lon0_, lat0_, dlon_, dlat_ = pegel_hdr
        with open(ROOT / f"{prefix}.pegel", "w", encoding="ascii") as f:
            f.write("# Wasserspiegel aus Copernicus DEM GLO-30 (Gewaesser geglaettet), relativ zum Bezug\n")
            f.write(f"# bezug {level:.2f} m ue. NN\n")
            f.write(f"# grid {gw_} {gh_} {lon0_:.10f} {lat0_:.10f} {dlon_:.12f} {dlat_:.12f}\n")
            for r in range(gh_):
                f.write(" ".join(f"{pegel_grid[(r, c)] - level:.2f}" if (r, c) in pegel_grid else "nan" for c in range(gw_)) + "\n")
        print(f"  -> {prefix}.pegel")
    print(f"  {len(kept)} von {len(polys)} Wasserflaechen auf diesem Spiegel")

    # Ufer-Datei
    lines = []
    for c in coast:
        lines.append(c)
    for p in kept:
        for r in p["outer"]:
            lines.append(r if ring_area(r, lat0, lon0) < 0 else r[::-1])  # Uhrzeigersinn: Land links
        for r in p["inner"]:
            lines.append(r if ring_area(r, lat0, lon0) > 0 else r[::-1])  # Insel: gegen den Uhrzeigersinn
    with open(ROOT / f"{prefix}.coast", "w", encoding="utf-8") as f:
        f.write("# OSM natural=coastline + Wasserflaechen (Land links), (c) OpenStreetMap-Mitwirkende, ODbL 1.0\n")
        f.write(f"# bbox {s} {w} {n} {e}\n")
        for ln in lines:
            f.write(" ".join(f"{la:.7f} {lo:.7f}" for la, lo in ln) + "\n")
    print(f"  {len(lines)} Uferlinien -> {prefix}.coast")

    land_file = ROOT / f"{prefix}.land"
    grid, (glon0, glat0, gdx, gdy) = build_land(dem, bbox)
    with open(land_file, "w", encoding="ascii") as f:
        f.write("# Copernicus DEM GLO-30 (c) DLR e.V. 2010-2014 / Airbus DS 2014-2018, Copernicus / EU / ESA\n")
        f.write(f"# relativ zum Wasserspiegel {level:.1f} m ue. NN\n")
        f.write(f"# grid {len(grid[0])} {len(grid)} {glon0:.10f} {glat0:.10f} {gdx:.12f} {gdy:.12f}\n")
        for row in grid:
            f.write(" ".join("nan" if v != v else f"{v - level:.1f}" for v in row) + "\n")
    print(f"  -> {prefix}.land")
    build_far(bbox, level, prefix, dem)

    print("3/5 Startpunkt")
    if not start:
        target = [main_poly] if main_poly else kept
        best, best_d = None, -1.0
        segs = []
        for p in kept:
            for r in p["outer"] + p["inner"]:
                pts = [local(la, lo, lat0, lon0) for la, lo in r]
                segs += list(zip(pts, pts[1:]))
        for c in coast:
            pts = [local(la, lo, lat0, lon0) for la, lo in c]
            segs += list(zip(pts, pts[1:]))
        # nur innerhalb des Uferrasters suchen (das Spiel rueckt 0,01 Grad ein, FEHLER.md Nr. 43)
        ins = 0.013
        for k in range(40):
            for m in range(40):
                la = s + ins + (n - s - 2 * ins) * (k + 0.5) / 40
                lo = w + ins + (e - w - 2 * ins) * (m + 0.5) / 40
                if target and target[0] is not None:
                    if not any(point_in_rings(la, lo, p["outer"] + p["inner"]) for p in target):
                        continue
                elif sea:
                    if dem.value(la, lo) == dem.value(la, lo) and dem.value(la, lo) > 0.5:
                        continue
                x, y = local(la, lo, lat0, lon0)
                d = min((dist_seg(x, y, a_, b_) for a_, b_ in segs), default=0.0)
                if d > best_d:
                    best, best_d = (la, lo), d
        start = best or (lat0, lon0)
        print(f"  {start[0]:.5f} {start[1]:.5f} ({best_d:.0f} m vom Ufer)")

    with open(rdir / "region.txt", "w", encoding="utf-8") as f:
        f.write(f"# Region {name}, erzeugt mit tools/region_bauen.py\n")
        f.write(f"name = {name}\n")
        f.write(f"ursprung = {start[0]:.5f} {start[1]:.5f}\n")
        f.write(f"ausschnitt = {s} {w} {n} {e}\n")
        f.write(f"wasserspiegel = {level:.1f}\n")
        f.write(f"praefix = {prefix}\n")
        f.write(f"art = {'meer' if sea else 'fluss' if pegel else 'see'}\n")

    print("4/5 Seekarte, Seezeichen, Gebaeude, Satellitenbild")
    env = dict(os.environ, MARITIM_REGION=rid)
    steps = ["fetch_chartdata.py", "fetch_seamarks.py", "fetch_sectors.py", "fetch_buildings.py", "fetch_satellite.py"]
    if sea:
        steps.append("fetch_depth.py")
    failed = []
    for tool in steps:
        print(" ", tool)
        r = subprocess.run([sys.executable, str(TOOLS / tool)], env=env, cwd=str(ROOT),
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        print(r.stdout[-2000:])
        if r.returncode != 0:
            failed.append(tool)
    if name == "auto":
        # Name aus OSM: Hauptgewaesser, sonst naechster Ort aus der Seekarte
        name = (main_poly or {}).get("name") or ""
        chart = ROOT / f"{prefix}.chart"
        if not name and chart.exists():
            best = None
            for ln in chart.read_text(encoding="utf-8").splitlines():
                f = ln.split("|")
                if len(f) >= 5 and f[0] == "P" and f[4]:  # P|art|breite|laenge|name
                    try:
                        d = math.dist((float(f[2]), float(f[3])), start)
                    except ValueError:
                        continue
                    if best is None or d < best[0]:
                        best = (d, f[4])
            name = best[1] if best else ""
        name = name or ("Küste" if sea else "See")
        txt = (rdir / "region.txt").read_text(encoding="utf-8").replace("name = auto", f"name = {name}")
        (rdir / "region.txt").write_text(txt, encoding="utf-8")
        print(f"  Name: {name}")
    print("5/5 fertig" + (f" - fehlgeschlagen: {', '.join(failed)} (neu starten setzt fort)" if failed else ""))
    print(f"Starten:  MARITIM_REGION={rid} target/debug/maritim")


def dist_seg(x, y, a, b):
    ax, ay = a
    bx, by = b
    dx, dy = bx - ax, by - ay
    l2 = dx * dx + dy * dy
    t = 0.0 if l2 == 0 else max(0.0, min(1.0, ((x - ax) * dx + (y - ay) * dy) / l2))
    px, py = ax + t * dx - x, ay + t * dy - y
    return math.hypot(px, py)


if __name__ == "__main__":
    main()
