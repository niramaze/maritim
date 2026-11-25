"""Ersetzt Umlaut-Ersatzschreibungen (ae/oe/ue/ss) durch echte Umlaute -
NUR innerhalb von Rust-Zeichenketten ("..."), nie in Bezeichnern oder Kommentaren.
Aufruf: python -I tools/umlaute.py datei1.rs datei2.rs ...
Gibt jede Aenderung aus. Woerter-Liste bewusst explizit (keine Pauschalregel,
weil z. B. "Steuerung", "neue", "Feuer", "aktuell" ein echtes ue enthalten).
"""

import re
import sys

WORDS = {
    "fuer": "für", "Fuer": "Für", "ueber": "über", "Ueber": "Über",
    "Verdaechtig": "Verdächtig", "Brandbekaempfung": "Brandbekämpfung",
    "Faehrdienst": "Fährdienst", "Foerdefaehre": "Fördefähre", "Faehre": "Fähre",
    "Foerde": "Förde", "loeschen": "löschen", "Loeschen": "Löschen",
    "ausruecken": "ausrücken", "Bruecke": "Brücke", "Muendung": "mündung",
    "muendung": "mündung", "Moenkeberg": "Mönkeberg",
    "Grundberuehrungen": "Grundberührungen", "Grundberuehrung": "Grundberührung",
    "schliessen": "schließen", "zurueck": "zurück", "zuruecksetzen": "zurücksetzen",
    "laedt": "lädt", "Laengsseits": "Längsseits", "Rueck": "Rück", "rueck": "rück",
    "Kueste": "Küste", "Naehe": "Nähe", "Schaetzung": "Schätzung",
    "Gebaeude": "Gebäude", "Gelaende": "Gelände", "Uebersicht": "Übersicht",
    "Massstab": "Maßstab", "gescheitert": "gescheitert", "ueberschritten": "überschritten",
    "Fahrgastwechsel": "Fahrgastwechsel", "Waehrung": "Währung", "Seegang": "Seegang",
    "Ruecktaste": "Rücktaste", "Daten:": "Daten:", "verfuegbar": "verfügbar",
    "Auftraege": "Aufträge", "Auftragsbrett": "Auftragsbrett", "gewaehlt": "gewählt",
    "Kontrolle": "Kontrolle", "Tiefe": "Tiefe",
}
LIT = re.compile(r'"(?:[^"\\]|\\.)*"')
# laengste Woerter zuerst, damit "Faehrdienst" vor "Faehre" greift
ORDER = sorted(WORDS, key=len, reverse=True)


def fix(lit: str) -> str:
    out = lit
    for w in ORDER:
        if WORDS[w] != w:
            out = out.replace(w, WORDS[w])
    return out


for path in sys.argv[1:]:
    text = open(path, encoding="utf-8").read()
    changes = []

    def repl(m):
        new = fix(m.group(0))
        if new != m.group(0):
            changes.append((m.group(0), new))
        return new

    new_text = LIT.sub(repl, text)
    if changes:
        open(path, "w", encoding="utf-8", newline="").write(new_text)
    print(f"{path}: {len(changes)} Zeichenketten geaendert")
    for a, b in changes[:40]:
        print("   ", a[:70], "->", b[:70])
