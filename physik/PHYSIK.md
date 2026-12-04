# Maritim – Physik (0.4.1, Stand 4.12.2026, 53 Tests)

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
Gütegrad der Schubgeräte, Antrieb aus bei Krängung > 80–90° oder > 30 % Wasser im Rumpf, A_E/A_0 = 0,65, Ruderbeiwerte, Riggewicht, Begrenzung des Leerschiffs im Plan,
Flossen-/Skegfläche (L < 40 m), Rolldämpfung ζ44 0,12 (L < 30 m), Hebelzeiten 3 s/4 s der Schubgeräte, Squat-Abklingen bis h/T = 4,
Gleitfahrt in der Kurve (Übergang Fn 0,4–1,0, Auslaufen bei Krängung über Aufkimmung, Querkraft-Hebel 2a/sin 2β mit a = 0,2 B, gekippter Auftrieb = Gewicht, Rolldämpfung aus Auftrieb mit CL_α = 1/rad).

## Bekannte Mängel
- Rolldämpfung kleiner Boote geschätzt, nicht berechnet: Lotsenboot rollt jetzt 9,3° bei Hs 1 m (vorher 40°).
- Flossenfläche ist so gewählt, dass das Schiff kursstabil ist (20 % Reserve): der Kurstest prüft daher keine Wirklichkeit.
  weidling_motor 25° liegt nahe an der Grenze 30°; hafenservice_18 an der Flossenobergrenze 0,30·L·T.
- polizei_see_11 (Wasserstrahl): Vollgas + Hartruder → bei kleiner Fahrt Schleudern (50–80°/s) wie ein Jetboot, Heck rutscht seitlich, Boot kentert nach aussen. Ursache: Querschub des Strahls bleibt voll, Rumpfdämpfung fällt mit der Fahrt; seitliches Rutschen (2,5 m/s) kippt über die Kimmkante. Ob das Ausmass stimmt, ist ohne Messung offen.
- Vollaufen: Öffnungsfläche geschätzt (offene Boote 0,05·L·B über Deckskante; gedeckte Schiffe 0,002·L·B, erst wenn die Deckmitte 1 m unter Wasser liegt), kein Auslaufen, keine freie Oberfläche, Wasser nur im Tauchen gerechnet (nicht in Längs-/Querträgheit).
- Schlepper 16,5 statt 13 kn: L/B 2,6 liegt ausserhalb von Holtrop; Widerstand bei Fn 0,38 etwa halb so gross wie für
  5300 kW / 13 kn nötig. Passende Methode (van Oortmerssen 1971, Schlepper/Trawler) nicht verlässlich verfügbar: Original
  nicht abgerufen, bekannte Umsetzungen widersprechen sich. Offen.
- Feeder 15,9 statt 18 kn: Kein Fehler der Physik. Motor gibt 7130 von 8000 kW ab, η0 = 0,54, η_D ≈ 0,56; nach Holtrop
  braucht der Plan-Rumpf (Cb 0,686) für 18 kn P_E ≈ 7000 kW, das geht mit 8000 kW nicht. Die Plan-Angabe 18 kn (Schätzung) passt nicht zum Plan.
- Segelyacht: 10,6 kn bei 20 kn halbem Wind ist für 15 m hoch.
- Cp > 0,85 für Holtrop begrenzt. Seegang ohne Diffraktion. Veränderliche Strömung nur über Bug/Heck gemittelt (kein Wirbelfeld).
- Belastungsprobe (Beispiel `belastung`, alle Pläne): kentern nur polizei_see_11 (Hartruder, siehe oben)
  und raddampfer_59 in 3,5 m Querseen (Resonanz, GM 0,67; ausserhalb des Einsatzgebiets). gms_110 mit 0,47 m Freibord nimmt
  in 4 m Querseen ~40 m³ Wasser über (Binnenschiff, ausserhalb des Einsatzgebiets).
- Gleitboote bei Hartruder in voller Fahrt: 15–31° Neigung in die Kurve (Motorboot 15°, Sportboote 31°); Gleitwirkung läuft zwischen Krängung = Aufkimmung und Aufkimmung + 20° aus (Schätzung).
- Aussenborder-Gleitboot (motorboot_65) mit Vollgas und Hartruder: in ruhigem Wasser Drehkreis mit 28 kn. Ab Hs 0,3 m taucht der Bug
  auf einer Welle ein (Trimm −6°), das Boot bricht aus und bleibt in einer Pirouette (≈ 120°/s, 0 kn); aus dem Stand dreht es ebenso
  auf der Stelle. Echte Boote fahren dabei einen engen Kreis. Unsicher: Pfahlzug Aussenborder (Strahltheorie, η 0,75 – für
  Gleitpropeller im Stand vermutlich zu hoch) und Gierdämpfung kleiner Gleiter bei kleiner Fahrt (Clarke für Verdränger,
  Querströmung). Ohne Messwerte nicht nachgestellt. Beispiel `kurve_see`.
- Stoss: Reibungs- und Normalanteil entkoppelt gerechnet; Umriss muss konvex sein.
- GZ-Kurve ohne Auftrieb der Aufbauten. Freie Oberflächen der Tanks nur im Bericht STABILITAET.md (Spalten *korr*, Tank als ungeteiltes Rechteck = obere Schranke), nicht in der Spielphysik. Auffällig: feeder_140 (GZ max 0,22 m bei 20°, Kenterwinkel 35°, Rollperiode 27 s) und raddampfer_59 (Kenterwinkel 45°) – Plan-Schwerpunkt prüfen. Mit freien Oberflächen hat feeder_140 bei 30° keinen aufrichtenden Hebel mehr (GZ −0,10 m): Plan braucht Tanks mit Längsschotten oder tieferen Schwerpunkt.
- Eigenperioden: Ausschwingen stimmt auf 2 % mit der Formel (Test) – das prüft Stimmigkeit, die Zusatzmassen bleiben Schätzungen.
- Plan-Geschwindigkeiten sind selbst Annahmen: der Vergleich prüft Stimmigkeit, nicht Wirklichkeit.
- Testgrenze Fahrt ±30 % zum Plan ist grob; Segelyacht unter Motor und zwei Weidlinge ohne Motor sind dort ausgenommen.
## Lage des Schiffs (seit 0.3.0)
zeta, phi, theta gelten um den Schwerpunkt G (lcg, kg), nicht um den Kiel. Höhe von G über ruhigem Wasser = kg − t0 − zeta.
Punkt (x, y, z) im Plan über G: [(z−kg)cosφ + y sinφ]cosθ − (x−lcg)sinθ. `nass`: Rumpf im Wasser. `stoerungen`: Zahl der abgefangenen ungültigen Schritte.

## Für das Spiel (seit 0.3.2)
- `punkt_erde(x, y, z)`: Planpunkt -> Erde (Nord, Ost, Höhe über ungestörtem Wasser). `lage_g()`: G und Winkel (Rollen Stb tief +, Nicken BUG HOCH +, Gieren), Reihenfolge z-y-x um G.
- `schritt_voll(dt, steuer, welt, wellen, Some(&feld))` mit Trait `wasser::Stroemungsfeld` (Nord, Ost in m/s): Strömung an Bug und Heck, Mittel versetzt, Unterschied dreht.
- `rumpf.netz(m)`: Dreiecksnetz aus den Spanten (Aussenhaut, Deck, Spiegel, Bug; nach aussen gerichtet), Volumen auf 0,3 % wie die Hydrostatik. Beispiel `netz_obj` schreibt OBJ.
- `schritt_felder(dt, steuer, welt, &Felder { wellen, stroemung, tiefe })` (seit 0.4.0): alle Felder optional. Trait `wasser::Tiefenfeld`
  (Tiefe in m je Nord/Ost, Land negativ): Flachwasser nach der Tiefe unter G, Grundberührung an 7 Kielpunkten (Kielhöhe aus den Spanten),
  `umgebung.tiefe` wird dann nicht benutzt. `schritt_voll` bleibt wie bisher. Beispiel `auflaufen`.
- Sprung in den Grund (Versetzen, Spielstand, Kante im Tiefenfeld: Eindringung wächst in einem Teilschritt um > 0,1 m) wird ohne Energie auf die dreifache statische Eindringung zurückgesetzt (seit 0.4.1).
- Grund federt nicht zurück (Herausbewegen gedämpft, 0,05 m/s Schätzung); Antrieb aus, wenn ausser Wasser (eingetaucht < 20 %).
- Vollaufen: `wasser_innen` (m³) von `raum`; Schiff sinkt, wenn das Deck unter Wasser liegt (gekentert, extreme Krängung).
- `eigenperioden()` -> (Tauchen, Rollen, Stampfen) in s. Stabilität aller Pläne (GZ-Kurve, Kenterwinkel, Perioden): `Bootsplaene/STABILITAET.md`, erzeugt mit Beispiel `stabilitaet`.

## Fremde Wasserfläche (Spiel-Ozean)
`Schiff::schritt_mit(dt, steuer, welt, Some(&feld))` mit Trait `seegang::Wasserflaeche`. Ohne eigenes `hoehe_tief` fehlt die Druckabnahme mit der Tiefe: kurze Wellen wirken dann zu stark. Eigene Bug-/Heckwelle nicht mitliefern.
