"""Gemeinsame Regions-Einstellungen fuer alle Daten-Werkzeuge.

Region waehlen:  MARITIM_REGION=<id>  (Standard: kiel). Gelesen wird assets/regions/<id>/region.txt
(ausschnitt = Sued West Nord Ost, praefix = Ausgabedateien ohne Endung, wasserspiegel = m ue. NN).
Damit schreiben alle fetch_*-Werkzeuge in die richtige Region, ohne dass dort etwas fest steht.
Nur Python-Standardbibliothek.
"""

import os
import pathlib
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
ID = os.environ.get("MARITIM_REGION", "kiel").strip() or "kiel"
REGION_FILE = ROOT / "assets" / "regions" / ID / "region.txt"
# Overpass lehnt Anfragen ohne Programmnamen ab (HTTP 406, FEHLER.md Nr. 33)
USER_AGENT = "maritim-datenwerkzeug/0.2 (Schiffssimulator, Einzelnutzer)"


def _read() -> dict:
    vals = {}
    if REGION_FILE.exists():
        for line in REGION_FILE.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if line.startswith("#") or "=" not in line:
                continue
            k, v = line.split("=", 1)
            vals[k.strip()] = v.strip()
    return vals


_V = _read()
if "ausschnitt" not in _V:
    raise SystemExit(f"{REGION_FILE} fehlt oder hat keinen 'ausschnitt'")
BBOX = tuple(float(x) for x in _V["ausschnitt"].split())  # Sued, West, Nord, Ost
WATER_LEVEL = float(_V.get("wasserspiegel", "0") or 0)
PREFIX = ROOT / _V.get("praefix", f"assets/regions/{ID}/{ID}")
RAW = ROOT / "assets" / "raw" / ID
NAME = _V.get("name", ID)

# Overpass-Server (26.11. getestet): Hauptserver oft ueberlastet (502), private.coffee/kumi haengen;
# maps.mail.ru weltweit und schnell (Zertifikat inzwischen gueltig, Pruefung bleibt an),
# overpass.osm.ch nur Schweiz, sehr schnell (FEHLER.md Nr. 36)
OVERPASS = [
    "https://maps.mail.ru/osm/tools/overpass/api/interpreter",
    "https://overpass-api.de/api/interpreter",
]
if 45.8 <= BBOX[0] and BBOX[2] <= 47.85 and 5.9 <= BBOX[1] and BBOX[3] <= 10.55:
    OVERPASS.insert(0, "https://overpass.osm.ch/api/interpreter")


def out(suffix: str) -> pathlib.Path:
    """Ausgabedatei der Region, z. B. out('.coast') oder out('_sat.png')."""
    p = PREFIX.with_name(PREFIX.name + suffix)
    p.parent.mkdir(parents=True, exist_ok=True)
    return p


def overpass(query: str, timeout: int = 300, tries: int = 3) -> bytes:
    """Overpass-Abfrage mit Programmnamen, Wiederholung, Pause und Ersatz-Servern (Regel 7)."""
    data = urllib.parse.urlencode({"data": query}).encode()
    last = None
    for attempt in range(tries):
        for url in OVERPASS:
            try:
                req = urllib.request.Request(url, data=data, headers={"User-Agent": USER_AGENT})
                with urllib.request.urlopen(req, timeout=timeout) as r:
                    body = r.read()
                if body.lstrip()[:1] in (b"{", b"["):
                    return body
                last = f"{url}: keine JSON-Antwort: {body[:200]!r}"
            except (urllib.error.URLError, TimeoutError, OSError) as e:
                last = f"{url}: {e}"
            print("  Overpass-Fehler:", last)
        time.sleep(20 * (attempt + 1))
    raise SystemExit(f"Overpass nicht erreichbar: {last}")
