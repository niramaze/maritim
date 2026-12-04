# Maritim – Physik (0.3.1, Stand 4.12.2026, 45 Tests)

Rust-Bibliothek `maritim_physik`, ohne Abhängigkeiten. `cargo test`; `cargo run --release --example messfahrt` fährt alle Schiffe ab.
Einbau ins Spiel läuft auf dem Zweig `physik`.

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
Gütegrad der Schubgeräte, A_E/A_0 = 0,65, Ruderbeiwerte, Riggewicht, Begrenzung des Leerschiffs im Plan,
Flossen-/Skegfläche (L < 40 m), Rolldämpfung ζ44 0,12 (L < 30 m), Hebelzeiten 3 s/4 s der Schubgeräte, Squat-Abklingen bis h/T = 4,
Gleitfahrt in der Kurve (Übergang Fn 0,4–1,0, Querkraft-Hebel 2a/sin 2β mit a = 0,2 B, gekippter Auftrieb = Gewicht, Rolldämpfung aus Auftrieb mit CL_α = 1/rad).

## Bekannte Mängel
- Rolldämpfung kleiner Boote geschätzt, nicht berechnet: Lotsenboot rollt jetzt 9,3° bei Hs 1 m (vorher 40°).
- Flossenfläche ist so gewählt, dass das Schiff kursstabil ist (20 % Reserve): der Kurstest prüft daher keine Wirklichkeit.
  weidling_motor 25° liegt nahe an der Grenze 30°; hafenservice_18 an der Flossenobergrenze 0,30·L·T.
- polizei_see_11, sportboot_mahagoni_68/75: Vollgas + Hartruder → bei kleiner Fahrt Schleudern (50–80°/s) und Kentern (schon in 0.3.0).
- Gekenterte Boote bleiben liegen, Rumpf gilt als wasserdicht (kein Vollaufen).
- Schlepper 16,5 statt 13 kn: L/B 2,6 liegt ausserhalb von Holtrop. Feeder 15,9 statt 18 kn.
- Segelyacht: 10,6 kn bei 20 kn halbem Wind ist für 15 m hoch.
- Cp > 0,85 für Holtrop begrenzt. Seegang ohne Diffraktion. Strömung nur gleichförmig über die Schiffslänge.
- Stoss: Reibungs- und Normalanteil entkoppelt gerechnet; Umriss muss konvex sein.
- Plan-Geschwindigkeiten sind selbst Annahmen: der Vergleich prüft Stimmigkeit, nicht Wirklichkeit.
- Testgrenze Fahrt ±30 % zum Plan ist grob; Segelyacht unter Motor und zwei Weidlinge ohne Motor sind dort ausgenommen.
## Lage des Schiffs (seit 0.3.0)
zeta, phi, theta gelten um den Schwerpunkt G (lcg, kg), nicht um den Kiel. Höhe von G über ruhigem Wasser = kg − t0 − zeta.
Punkt (x, y, z) im Plan über G: [(z−kg)cosφ + y sinφ]cosθ − (x−lcg)sinθ. `nass`: Rumpf im Wasser. `stoerungen`: Zahl der abgefangenen ungültigen Schritte.

## Fremde Wasserfläche (Spiel-Ozean)
`Schiff::schritt_mit(dt, steuer, welt, Some(&feld))` mit Trait `seegang::Wasserflaeche`. Ohne eigenes `hoehe_tief` fehlt die Druckabnahme mit der Tiefe: kurze Wellen wirken dann zu stark. Eigene Bug-/Heckwelle nicht mitliefern.
