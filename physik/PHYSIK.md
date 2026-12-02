# Maritim – Physik (Stand 2.12.2026, 40 Tests)

Rust-Bibliothek `maritim_physik`, ohne Abhängigkeiten. `cargo test`; `cargo run --release --example messfahrt` fährt alle Schiffe ab.
Noch NICHT ins Spiel eingebaut.

## Gegen Originalquelle geprüft
- Holtrop & Mennen 1982 (Scan): Zahlenbeispiel, 28 Werte, Toleranz je Wert 0,1–5 %, Gesamtwiderstand 0,5 %.
- MMG / KVLCC2 (Yasukawa & Yoshimura 2015, open access, Tab. 1–4, Gl. 16, 38, Abschn. 5.1). Drehkreis 35°, A_D/D_T in L:
  +35°: 3,26/3,24 (Versuch 3,25/3,34; Autoren 3,31/3,36). −35°: 3,27/3,24 (Versuch 3,11/3,08; Autoren 3,26/3,26).
  Grenzen: ≤ 6 % zur Autorenrechnung, ≤ 10 % zum Versuch. Eigene Annahmen dabei: benetzte Fläche, Formfaktor 1,2, x_P' = −0,5.
- Isherwood-Tabellen: maschinell mit MSS-Quelldatei verglichen, 0 Abweichungen. Blendermann-Tabelle: von Auge verglichen.
- Wageningen B-Serie: 86 Terme maschinell mit der Quelldatei verglichen, 0 Abweichungen (Quelldatei ist selbst eine Abschrift).

## Aus Fachwissen eingesetzt, Original nicht abgerufen
ITTC-1957 und -Wasserwerte, Savitsky, Lackenby, Barrass, ICORELS, JONSWAP, STAWAVE-1, Clarke 1983, Minorsky, Helmbold.
Holtrop 1984: aus dem Scan übernommen, ohne Zahlenvergleich.

## Schätzungen (im Code markiert)
Hoerner-Kurve, Rückwärtsschub, Windmühlen-Grenze, Ruderabriss, Flachwasserfaktor, Ufersog, Böen, Motorzeiten, Querstrahler,
Segelabriss, Zusatzmassen und Dämpfung, Fender, Grundsteifigkeit, Beultiefe, Buckelwiderstand 0,16·G, Spiegelwiderstand rückwärts,
Gütegrad der Schubgeräte, A_E/A_0 = 0,65, Ruderbeiwerte, Riggewicht, Begrenzung des Leerschiffs im Plan.

## Bekannte Mängel
- Rollen des Lotsenboots in kurzer See bis 40° (Hs 1 m): Rolldämpfung kantiger Boote zu klein.
- Schlepper 16,5 statt 13 kn: L/B 2,6 liegt ausserhalb von Holtrop. Tanker 12,2 statt 14,5 kn, Feeder 15,7 statt 18 kn.
- Segelyacht: 10,6 kn bei 20 kn halbem Wind ist für 15 m hoch.
- Cp > 0,85 für Holtrop begrenzt. Seegang ohne Diffraktion. Strömung nur gleichförmig über die Schiffslänge.
- Stoss: Reibungs- und Normalanteil entkoppelt gerechnet; Umriss muss konvex sein.
- Plan-Geschwindigkeiten sind selbst Annahmen: der Vergleich prüft Stimmigkeit, nicht Wirklichkeit.
- Testgrenze Fahrt ±30 % zum Plan ist grob; Segelyacht unter Motor und zwei Weidlinge ohne Motor sind dort ausgenommen.
## Fremde Wasserfläche (Spiel-Ozean)
`Schiff::schritt_mit(dt, steuer, welt, Some(&feld))` mit Trait `seegang::Wasserflaeche`. Ohne eigenes `hoehe_tief` fehlt die Druckabnahme mit der Tiefe: kurze Wellen wirken dann zu stark. Eigene Bug-/Heckwelle nicht mitliefern.
