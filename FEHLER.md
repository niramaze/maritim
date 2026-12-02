# Fehlerprotokoll – Maritim

Jeder Fehler wird hier mit **Ursache** und **Regel** festgehalten. Vor riskanten Schritten
(Build, Dateiänderungen per Shell, Downloads, neue Bevy-APIs) lese ich die Regeln.
Ziel: **Kein Fehler darf zweimal aus demselben Grund passieren.**

## Regeln (Kurzfassung – vor jedem Schritt prüfen)

1. **Build-Ordner:** Windows-Laptop `C:/Users/niram/AppData/Local/maritim-build`; Linux-PC `./target`. Linux-Build nur in der Distrobox `devbox` (`distrobox enter devbox -- bash -lc 'cd ~/Maritim/maritim && cargo build'`), Spiel/Autotest auf dem Host.
2. **Arbeitsspeicher:** Laptop höchstens `jobs = 3`, Linux-PC (32 GB) alle Kerne; nie zwei Builds gleichzeitig; das laufende Spiel belegt Speicher.
3. **(Windows)** **Quelltext nie mit PowerShell umschreiben** (`Get-Content`/`WriteAllText` zerstört Umlaute/Kodierung). Immer das Edit-Werkzeug.
4. **(Windows)** **Keine kurzen Hilfsfunktionsnamen in PowerShell** (`R`, `rd`, `rm`, `sc`, … sind eingebaute Aliase). Lieber Edit-Werkzeug.
5. **Endlosschleifen:** jede Schleife, die mit Gleitkomma vorrückt, braucht einen Mindestschritt.
6. **Bevy-Abfragen** auf dieselbe Komponente (z. B. `Transform`, `Node`, `Visibility`) immer mit `Without<…>` trennen.
7. **Web-Dienste:** große Abfragen in Kacheln teilen, mit Wiederholung und Wartezeit; Größenlimits vorher prüfen.
8. **Antworten prüfen, nicht annehmen:** Dateiformat an den ersten Bytes erkennen (PNG/JPEG/TIFF/HTML-Fehlerseite); Archive (ZIP) vorher auflisten – wie viele Dateien, welche Art.
9. **Python-Werkzeuge** haben `if __name__ == "__main__": main()`, damit Import nichts herunterlädt.
10. **Nachschlagetabellen** (z. B. Zeichenumsetzung) mit einem Skript auf Länge/Inhalt prüfen, nicht von Hand zählen.
11. **Schrift-Teilmengen** (z. B. „latin-ext“) prüfen, ob die benötigten Zeichen (ä ö ü ß °) wirklich drin sind.
12. **Systemabfragen unter Volllast** (`Get-CimInstance`) können hängen: kurz halten, im Hintergrund, nicht darauf warten.
13. **Nach Kompilieren immer selbst testen** (Autotest mit Bildschirmfotos) bevor ich dir etwas als fertig zeige.
14. **Ehrlich melden**, was ungetestet ist.
16. **Lange Hintergrundjobs** (Build, Downloads) schreiben zusätzlich in eine Logdatei im Projekt (`build.log`, `*.log`), damit das Ergebnis eine abgebrochene Sitzung übersteht. Nach einem Neustart zuerst prüfen, welche Prozesse noch laufen, bevor etwas neu gestartet wird (nie zwei Builds).
17. **Mehrere Änderungen an einer Stelle** nach einem Abbruch einzeln prüfen (Grep), statt sie blind zu wiederholen (sonst doppelt).
18. **Compiler-Absturz 0xc0000409** (STATUS_STACK_BUFFER_OVERRUN) bei wenig freiem RAM: erst mit `-j 2` und `RUST_MIN_STACK=33554432` wiederholen (behält fertige Teile); hilft das nicht, Debug-Infos der Abhängigkeiten abschalten (`[profile.dev.package."*"] debug = false`, erzwingt Neubau). Build-Ausgabe immer in `build.log` und nur gefiltert lesen (Absturzmeldungen enthalten seitenlange Befehlszeilen).
19. **Koordinatensysteme:** Welt = (x, z) mit -z = Nord; Karte = (x, y) mit y = Nord; `to_chart(x, z)` macht das Vorzeichen. Ein `Vec2` aus Weltkoordinaten nie zusätzlich negieren. Kurs-Konvention: 0 = Nord, im Uhrzeigersinn; Welt-Vorwärts = (sin h, -cos h), Karte-Vorwärts = (sin h, cos h).
20. **Lange Downloads in Teilen** speichern jedes Teil sofort (Zwischenspeicher), damit ein Abbruch nicht alles Bisherige vernichtet; Neustart holt nur die fehlenden Teile.
21. **Pflicht-Prüfung vor jedem Build** für jedes neue/geänderte System: Hat es eine Abfrage mit `&mut X`? Dann muss jede andere Abfrage im selben System, die `X` liest oder schreibt, per `With`/`Without` sicher getrennt sein (z. B. `Without<Boat>`). Mit `grep "&mut Transform"` alle Fundstellen durchgehen.
22. **Automatische Codeänderungen** (Skripte, Regex) immer mit `git diff` gegenprüfen, bevor gebaut wird.
23. **Testpositionen** (goto) vorher gegen die Daten prüfen: Tiefe am Startpunkt, Ziel liegt im Wasser.
24. **Rechnungen mit Tests absichern** (`cargo test`): Physik je Schiffstyp, Sonnenstand, Klang. Was ich nicht sehen/hören kann, messe ich.
25. **Grafikspeicher-Budget** (Laptop: Intel-Grafik teilt den RAM, oft nur 2–3 GB frei; Linux-PC: RTX 5060 8 GB, Ziel < 4 GB, mit `nvidia-smi` messen) vor jedem großen Inhalt überschlagen. Stand: Gelände ~60 MB, Luftbilder 33 × 1,4 MB ≈ 46 MB, Satellit ~10 MB, Gebäude ≈ 68 MB, Bäume ≈ 29 MB, Karte/Radar ~30 MB ≈ 250 MB. Ziel: unter 300 MB bleiben. **Linux-PC (26.11., gemessen mit `nvidia-smi`):** alles zusammen 1,95 GB bei 60 fps (Luftbilder 1024 px, Satellit 2600 px, 109 547 Bäume, Schatten 4096 px/2,5 km). Für schwache Rechner: `MARITIM_LUFTBILD=512 MARITIM_SATELLIT=1400 MARITIM_BAEUME=20000`. Messen: `MARITIM_FPS=1` schreibt die Bildrate in die Ausgabe.
26. **Stabilität** nach Speicher-Änderungen mit mindestens 3 Läufen hintereinander prüfen (ein Erfolg beweist nichts).
27. **Größenskalierung:** Wird eine Formel auf andere Schiffsgrößen übertragen, jeden Summanden/Beiwert einzeln prüfen (nicht nur den offensichtlichen).
28. **Vor jedem Build/Test freien Speicher prüfen** (Zusage frei > 3 GB). Darunter erst Ursache suchen (fremde Programme nicht ohne Rückfrage beenden).
29. **Pfade für Prozesse/Ordner immer absolut machen** (`canonicalize`), bevor man `parent()` nimmt oder sie als Arbeitsordner übergibt. „No such file“ beim Start eines Prozesses kann auch der Arbeitsordner sein.
30. **Nie `pkill -f <Text>`** mit Text, der in der eigenen Befehlszeile steht – erst `pgrep -af`, dann `kill <PID>`.
31. **Fallback-Rückgabewerte** (z. B. „Originalpunkt, wenn nichts gefunden“) beim Aufrufer ausdrücklich prüfen.
32. **Keine `Mesh::generate_tangents()` (mikktspace) für große zusammengefasste Meshes** – `textures::fast_tangents` nehmen. Nach jeder neuen Startup-Arbeit die Startzeit messen (`time`, Ziel < 10 s Debug).
33. **Rasterauflösung gegen Objektgröße prüfen:** Was schmaler als 2 Rasterzellen ist (Molen, Kaizungen), geht im Raster verloren – dann vektoriell nachbilden (shore.rs).
34. **Lichtwerte im Shader nie absolut addieren:** `light.color` ist schon mit Beleuchtungsstärke und Belichtung multipliziert. Zusätzliche Lichteffekte (Streuung, Glanz) als Albedo/Material einbringen oder auf eine vorhandene Größe beziehen. Neue Spektren/Statistik immer per Test gegen die Sollgröße prüfen (z. B. Hs = 4σ).
35. **Neue Systemreihenfolgen gegen die große `.chain()` in main.rs prüfen** (Zyklen fallen erst beim Start auf). Zweite Kameras: alle `Query<…, With<Camera3d>>` mit `.single()` auf `ChaseCam` einschränken.
36. **Auffälligkeiten in Fotos messen, nicht wegerklären.** Blickabhängige Effekte immer aus mindestens 3 Richtungen prüfen; fps nur mit `MARITIM_VSYNC=0`; „Autotest ok“ heißt nur „kein Absturz“, solange die Fotos nicht angesehen sind.
37. **Fahr- und Regelmodelle immer mit kleiner Störung testen** (Seitenwind, Gierrate) – störungsfrei geradeaus sagt nichts über Stabilität. Fremde Lieferungen erst einzeln nachstellen, bevor man am Einbau sucht.
15. **Overpass-Ausgabe:** `out tags` liefert keine Koordinaten. Für Knoten `out body`, für Wege `out geom`. Neue Abfragen erst mit kleinem Ausschnitt testen.

## Protokoll

| # | Datum | Symptom | Ursache | Behebung | Regel |
|---|-------|---------|---------|----------|-------|
| 54 | 02.12. | Neue Physik: Motorboot kentert bei Vollgas, „fliegt“ 400 m hoch, NaN | Fehler in der Physik 0.2.0 (ohne Spiel nachgestellt, schon bei 0,5 m/s Wind); deren Tests fahren störungsfrei | an Laptop-Sitzung gemeldet, Motorboot bleibt beim alten Modell; ungültige Werte schalten sichtbar zurück. Regel: Fahrmodelle immer mit kleiner Störung testen | 37 |
| 53 | 02.12. | Testfotos mit offenem Einstellungsfenster und verstellter Uhrzeit | vermutlich Tastendrücke des Nutzers im Testfenster (`focused: false` verhindert das nicht) | Testlauf verwirft echte Eingaben (`drop_real_input`), Skript versetzt den echten Mauszeiger nicht mehr | 36 |
| 52 | 02.12. | `pkill -f`/`pgrep -f`-Muster traf die eigene Shell (Exit 144) – **Wiederholung von Nr. 37** | Regel 30 bekannt, beim schnellen Abbrechen nicht beachtet | Prozesse mit `ps -eo pid,comm,args` auflisten, dann `kill <PID>` in einem zweiten Aufruf | 30 |
| 51 | 02.12. | Spiegelung war eingefroren (immer dasselbe Heckbild) und wurde als fertig gemeldet; 60 fps dadurch ohne laufende Spiegelung gemessen | Zielbild nur `RENDER_WORLD` → nach dem 1. Bild aus `Assets<Image>` entfernt, Kamera hat kein `physical_target_size` mehr; auffällige Fotos (gleiche Flecken in verschiedenen Blickrichtungen) wegerklärt statt gemessen; fps durch VSync begrenzt | `MAIN_WORLD` + `RENDER_WORLD`; Szenario `spiegel` (3 Blickrichtungen); `MARITIM_VSYNC=0` für fps-Messung | 36 |
| 50 | 26.11. | Spiegelung zeigte dunkle Rumpfunterseiten unter Booten | Spiegelkamera unter Wasser sieht auch alles unterhalb der Wasserlinie | schräge Nahebene (Lengyel) auf der Wasseroberfläche, an Bevys umgekehrte Tiefe angepasst (`reflection.rs`) | 35 |
| 49 | 26.11. | Spielstart: „System dependencies contain cycle(s)“ | neues System `after(camera_follow).before(update_ocean_mesh)`, in der großen Kette steht `update_ocean_mesh` aber *vor* `camera_follow` | Abhängigkeit über das Material statt Reihenfolge lösen; neue `before/after` immer gegen die bestehende `.chain()` in main.rs prüfen | 35 |
| 48 | 26.11. | Neues FFT-Wasser leuchtete grell türkis | Streulicht im Shader mit `light.color` addiert – das ist schon Lux × Belichtung (≈ 100-fach) | Streulicht als Albedo-Anteil, der normal beleuchtet wird | 34 |
| 47 | 26.11. | (durch Test gefunden) FFT-Wellen 2,7 m statt Hs 1,9 m | Amplitude des Anfangsspektrums: zwei Gauß-Anteile *und* Gegenkomponente −k nicht berücksichtigt (Faktor √2) | `amp = sqrt(P/4)`; Test `wellenhoehe_stimmt` | 34 |
| 46 | 26.11. | Spielstart hing > 100 s (1 Kern voll), Autotest „hängt“ | `generate_tangents()` (mikktspace) auf großen Schiffs-/Ufer-Meshes ist extrem langsam | eigene Tangenten aus UV-Ableitungen (`textures::fast_tangents`), Start wieder 4 s | 32 |
| 45 | 26.11. | Gebäude und Stege bei Friedrichsort stehen im Wasser | die Mole ist ~15 m breit, Abstandsfeld 25 m / Geländenetz 30 m → Land verschwindet | Uferstreifen entlang der echten OSM-Küstenlinie bis zur Gegenküste, mit Kaimauer, begehbar, Hindernis für Boote (`shore.rs`) | 33 |
| 44 | 26.11. | Nico: „Steg steht mitten im Wasser ohne Verbindung zum Land“ | (a) Flächen-Stege (geschlossene OSM-Wege) wurden nur als Rand gezeichnet → Rahmen im Wasser; (b) Stege, deren Landende im groben Raster im Wasser liegt | Flächen füllen (Ohrenschneiden); Steggruppen ohne Landkontakt bekommen einen Zugangssteg zum nächsten Ufer (bis 250 m), sonst ausgeblendet | 33 |
| 1 | 24.11. | Build bricht ab, „Pfad zu lang“ | Projektordner sehr tief, Windows-Grenze 260 Zeichen | `target-dir` außerhalb des Projekts | 1 |
| 2 | 24.11. | Build-Dateien plötzlich weg | Build-Ordner lag im Temp-Ordner, der automatisch geleert wird | dauerhafter Ordner unter AppData\Local | 1 |
| 3 | 24.11. | Umlaute in `seamarks.rs` zerstört | Datei mit PowerShell gelesen/geschrieben (falsche Kodierung) | Umlaute als `\u{..}`-Escapes, nur noch Edit-Werkzeug | 3 |
| 4 | 24.11. | Spiel hängt beim Zoomen | Strichel-Schleife rückte bei großem Maßstab um 0 vor | Mindestschritt in `lines.rs` | 5 |
| 5 | 24.11. | Bevy-Absturz „Query conflict“ | zwei Abfragen auf dieselbe Komponente ohne Trennung | `Without<…>`-Filter | 6 |
| 6 | 25.11. | EMODnet-Abfrage abgelehnt | Server liest höchstens ~98 MB je Anfrage | 3°×3°-Kacheln | 7 |
| 7 | 25.11. | `fetch_depth.py` lädt beim Import neu herunter | Code lief auf Modulebene | `main()`-Schutz | 9 |
| 8 | 25.11. | Zeichenumsetzung verschoben | Tabelle EXT_A hatte 130 statt 128 Zeichen (von Hand gezählt) | mit Python geprüfte Tabelle | 10 |
| 9 | 25.11. | Build: „Auslagerungsdatei zu klein (1455)“, danach „can't find crate for std“ | 12/6 parallele Compiler bei 16 GB RAM + laufendes Spiel | `jobs = 3` | 2 |
| 10 | 25.11. | Speicherabfrage hängt minutenlang | `Get-CimInstance` bei voll ausgelastetem PC | nicht mehr darauf warten | 12 |
| 11 | 25.11. | Satellitenbild „kein PNG“ | EOX liefert immer JPEG, egal welches Format verlangt wird | JPEG annehmen, per Windows-Bordmittel in PNG umwandeln | 8 |
| 12 | 25.11. | Schrift ohne Umlaute | „latin-ext“-Teilmenge enthält ä/ö/ü nicht (die sind in „latin“) | komplette Noto Sans von Google Fonts | 11 |
| 13 | 25.11. | OSM-Abfrage: 502 Bad Gateway auf beiden Servern | eine einzige riesige Abfrage (alle Gebäude Kiels) | 16 Kacheln, Wiederholung mit Wartezeit | 7 |
| 14 | 25.11. | PowerShell-Ersetzung tat nichts („Invoke-History“) | Hilfsfunktion hieß `R` = eingebauter Alias | Edit-Werkzeug verwenden | 4 |
| 15 | 25.11. | `fetch_sectors.py`: KeyError 'lat' | Overpass `out tags` gibt keine Koordinaten aus | `out body` | 15 |
| 16 | 25.11. | Sitzung brach ab: Build und Download liefen weiter, ihre Ausgabe war verloren | Ausgabe ging nur an die Sitzung, nicht in eine Datei | Wartejob übernimmt den alten Build; Download neu mit `-u` | 16 |
| 43 | 26.11. | Rhein: Boot fährt durch die Weinberge, „Tiefe 18 m“ | (a) Startpunkt am Rand des Ausschnitts, das Uferraster ist 0,01° eingerückt; (b) außerhalb des Rasters galt immer „offenes Meer“ | Startsuche nur im eingerückten Bereich; außerhalb ist bei See/Fluss Land (`art` in region.txt) | 23 |
| 42 | 26.11. | Aufträge am Zürichsee mit Anlegern in Uster/Hinwil (weit im Landesinneren) | `snap_to_water` liefert ohne Fund den Originalpunkt; Abstandsfilter „< 800 m“ war dann 0 m | zusätzlich prüfen, dass der Punkt im Wasser liegt; Hilfsfunktionen mit „kein Ergebnis“ immer auf diesen Fall prüfen | 31 |
| 41 | 26.11. | Sterne unsichtbar | (a) Quadrate kleiner als 1 Pixel (5–21 m in 45 km); (b) `unlit`-Material: emissive zählt nicht, Grundfarbe war schwarz | Größe 1,5–3 Pixel, Helligkeit über die Grundfarbe; neue Himmels-/Fern-Objekte immer auf Pixelgröße nachrechnen | 13 |
| 40 | 26.11. | (Test) Boot per `goto` auf Land gesetzt → stellt sich senkrecht auf (Bug nach oben) | Grundberührungs-Kräfte sind für „knapp auf Grund“ gebaut, nicht für ein Boot mitten im Gelände | Behoben 26.11.: Eindringtiefe in der Bodenfeder auf 0,6 m begrenzt; steckt der Rumpfmittelpunkt > 1 m im Boden, wird das Boot ruhig auf den Boden gesetzt. Testpositionen weiter vorher prüfen (Regel 23) | 23 |
| 39 | 26.11. | Zu Fuß in Küsnacht: vom Steg nicht ans Ufer gekommen (12 s „gelaufen“, gleicher Fleck) | Stufenlimit 1,3 m; Gelände am Ufer (30-m-Raster) liegt mehrere Meter über dem Steg | Eigentliche Ursache (per `MARITIM_WALK_DEBUG=1` gemessen): Uferlinie sagt noch 8 m Wasser, das 30-m-Geländenetz zeigt dort schon Land → begehbar ist jetzt, was gezeichnet ist (`rendered_height`), Waten bis 0,5 m (OSM-Stege enden oft vor dem Ufer); Stufe 3 m. Regel: erst messen, dann ändern | 13 |
| 38 | 26.11. | `fetch_buildings.py` Zürichsee: `TypeError: 'NoneType' object is not subscriptable` nach 64 Kacheln | Overpass `out geom` liefert für Wege über den Abfragerand fehlende Punkte als `null` | `null`-Punkte überspringen; Kacheln lagen im Zwischenspeicher, nichts verloren (Regel 20 hat sich bewährt) | 8 |
| 37 | 26.11. | `pkill -f "region_bauen.py zuerichsee"` beendete die eigene Shell (Exit 144) | `-f` vergleicht die ganze Befehlszeile – auch die der Shell, die pkill aufruft | Prozesse per `pgrep -af` auflisten und gezielt mit `kill <PID>` beenden | 30 |
| 36 | 26.11. | Gebäude für Türlersee nach 15 min abgebrochen; Hauptserver „502 at capacity“, private.coffee/kumi hängen 2 min ohne Antwort | Serverliste veraltet, Werkzeuge hatten eigene Listen | eine Liste in `region_env.py` (mail.ru, Hauptserver; Schweiz: overpass.osm.ch zuerst); Server vorher mit kleiner Abfrage testen | 7 |
| 35 | 26.11. | Regionsaufbau aus dem Spiel: „python3 nicht startbar: No such file or directory“ | Projektordner aus relativem Pfad `tools/region_bauen.py` abgeleitet → Großvater = leerer Pfad → `current_dir("")` scheitert (Meldung klingt nach fehlendem Programm) | Pfad erst `canonicalize`n | 29 |
| 33 | 26.11. | Overpass antwortet mit HTTP 406 „Not Acceptable“ | Anfragen ohne aussagekräftigen User-Agent werden inzwischen abgelehnt (curl/Python-Standard) | `tools/region_env.py`: gemeinsamer `USER_AGENT` + `overpass()` mit Wiederholung, Pause und Ersatz-Servern für alle Werkzeuge | 7 |
| 34 | 26.11. | Gebäude-Download (Türlersee) hing >10 min an einem Overpass-Server (Verbindung halb geschlossen, Zeitlimit 900 s je Server) | Zeitlimit pro Server viel zu lang für kleine Ausschnitte | Zeitlimit nach Ausschnittgröße; Werkzeug-Ausgabe immer zusätzlich in `assets/regions/<id>/bauen.log` (Regel 16) | 7, 16 |
| 32 | 26.11. | (beim Umzug vorab erkannt) Linux-PC: `alsa`, `libudev`, `wayland`, `x11` fehlen für den Build; Git zeigte 6 Dateien als geändert | Bazzite ist schreibgeschützt (keine `-devel`-Pakete); ZIP vom Laptop hatte CRLF-Zeilenenden | Bauen in Distrobox `devbox` (Fedora, Pakete dort installiert), Spiel läuft auf dem Host; `git checkout -- .` (nur Zeilenenden). Luftbilder auf 1024 px gestellt, gemessen ~1,5 GB von 8 GB | 28 |
| 31 | 25.11. | Gegen 20:30: Compiler und Spiel scheitern schon an 1–2 MB | ganzer PC: Zusage 62 von 63,5 GB belegt, `explorer.exe` allein 5,5 GB (vermutlich Speicherleck), dazu viele offene Programme | Arbeit an dieser Stelle sauber beendet, letzte ungetestete Änderung zurückgenommen; Neustart des PCs löst es. Künftig vor jedem Build freien Speicher prüfen (Regel 28) | 28 |
| 30 | 25.11. | `rustc-LLVM ERROR: out of memory` beim eigenen Spielcode | nur noch 1,1 GB RAM frei, volle Debug-Infos für den eigenen Code | `[profile.dev] debug = 1` (nur Zeilennummern) (Regel 18 erweitert) | 18 |
| 29 | 25.11. | Tanker dreht mit Bugstrahlruder in 20 s nur ~1° | feste Grunddämpfung 0,05 × Trägheitsmoment nicht mit der Schiffsgröße skaliert (gleiches Muster wie die Gierdämpfung) | auch die Grunddämpfung skaliert, Bugstrahl 20 %; bei Skalierungen immer **alle** Beiwerte einer Formel prüfen (Regel 27) | 27 |
| 28 | 25.11. | Erneut „Not enough memory left“ (create_bind_group), mal ja, mal nein | Budget ~500 MB rechnerisch ok, aber die Intel-Grafik teilt sich den RAM (nur 2,6 GB frei) | Luftbilder 512 px (46 statt 185 MB), Satellit halbiert; `MARITIM_LUFTBILD=1024` optional; Stabilität mit mehreren Läufen prüfen (Regel 25/26) | 25, 26 |
| 27 | 25.11. | Zürichsee-Tiefen: nur 1 von vielen Kacheln gelesen | angenommen, das ZIP enthält ein einziges Raster | alle Kacheln einlesen; Archive vorher auflisten (Regel 8 erweitert) | 8 |
| 26 | 25.11. | Absturz „wgpu Validation Error“ (create_buffer/write_buffer) mit Bäumen | 60 000 Bäume × 72 Eckpunkte ≈ 170 MB zusätzlich – über dem Budget der integrierten Grafik (2 GB geteilt) | 20 000 Bäume × 36 Eckpunkte ≈ 29 MB (Regel 25) | 25 |
| 25 | 25.11. | (durch Test gefunden) Segelyacht schwamm 0,9 m zu hoch; Tontest maß Rauschen statt Tonhöhe | Tiefgang inkl. Kielflosse als Rumpftiefe genommen; ungeeignetes Messverfahren | Rumpfboden in Verdrängungstiefe; Autokorrelation (Regel 24) | 24 |
| 24 | 25.11. | Kollisionstest wertlos: Boot fuhr auf den Strand | Testziel war eine Bake, die an Land steht | Testziele vorher in den Daten prüfen (Tonne in tiefem Wasser) (Regel 23) | 23 |
| 23 | 25.11. | Umlaut-Skript erkannte Zeichenketten in `overlay.rs`/`hud.rs` falsch (änderte einen Kommentar, ließ Texte aus) | Regex für Rust-Zeichenketten kennt keine mehrzeiligen `\`-Fortsetzungen und Apostrophe in Formatstrings | Rest von Hand; nach jeder automatischen Codeänderung `git diff` prüfen (Regel 22) | 22 |
| 22 | 25.11. | Absturz B0001 in `draw_nav` (Transform doppelt) – **Wiederholung von Nr. 5** | Regel 6 bekannt, aber beim Schreiben neuer Systeme nicht geprüft | `Without<Boat>`; neue Pflicht-Prüfung vor jedem Build (Regel 21) | 6, 21 |
| 21 | 25.11. | Gebäude-Download scheiterte bei Kachel 8/16, 7 fertige Kacheln verloren | Ergebnis wurde erst am Ende geschrieben | Zwischenspeicher je Kachel in `assets/raw/` | 20 |
| 20 | 25.11. | (vor dem Kompilieren gefunden) KI-Schiffe wären in der Karte gespiegelt erschienen | `to_chart(pos.x, -pos.y)`: Vorzeichen doppelt umgedreht | `to_chart(pos.x, pos.y)` | 19 |
| 19 | 25.11. | Wieder 0xc0000409 (`bevy_pbr`) trotz `-j 2`, dazu E0462 „found staticlib `windows`“ | Speicher reicht mit Debug-Infos nicht; Abstürze hinterließen kaputte Teile im Build-Ordner | `debug = false` für Abhängigkeiten, `jobs = 2`, Build-Ordner komplett geleert, Neubau | 18 |
| 18 | 25.11. | Build: `bevy_core_pipeline`, `bevy_picking` – rustc stürzt ab (0xc0000409) | nur 0,4 GB RAM frei, 3 Compiler parallel mit voller Optimierung + Debug-Infos | Wiederholung mit `-j 2` und größerem Stack | 18 |
| 17 | 25.11. | 3 Änderungen mit unbekanntem Ergebnis | Abbruch mitten im Bearbeiten | per Grep geprüft: 1 war drin, 2 nachgeholt, nichts doppelt | 17 |
