# Automatischer Gesamttest mit Bildschirmfotos.
# Aufruf:  .\tools\autotest.ps1            (alle Szenarien)
#          .\tools\autotest.ps1 europa     (nur ein Szenario)
# Fotos landen in fotos\<szenario>\, die Konsolenausgabe in fotos\<szenario>\log.txt
param([string]$Nur = "")

$ErrorActionPreference = "Continue"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$exe = "C:\Users\niram\AppData\Local\maritim-build\debug\maritim.exe"
if (-not (Test-Path $exe)) { Write-Host "maritim.exe fehlt - erst bauen (cargo build)"; exit 1 }

# Szenario -> Skript (Zeit:Befehl). Siehe src/autotest.rs
$szenarien = [ordered]@{
    # Start, 3D-Ansicht mit Satellitenbild, Gelaende, Gebaeuden
    "welt"    = "4:shot:start;5:W+6;12:shot:fahrt;13:V;15:shot:steuerstand;16:P;18:shot:plotter;19:quit"
    # Vollbild-Karte, herauszoomen bis Europa, verschieben, wieder hinein
    "europa"  = "3:K;4:shot:k1_detail;4.5:cursor:0.5,0.5;5:wheel:-10;8:shot:k2_mittel;8.5:wheel:-14;12:shot:k3_europa;13:drag:0.5,0.5,0.35,0.6,1;15:shot:k4_verschoben;16:wheel:8;19:shot:k5_hinein;20:quit"
    # Route setzen, Peillinie, Kurs oben
    "route"   = "3:K;4:cursor:0.5,0.5;4.5:wheel:-3;6:rclick:0.6,0.35;7:rclick:0.75,0.3;8:rclick:0.8,0.55;9:cursor:0.4,0.7;10:shot:r1_route;11:K;11.5:W+8;12:A+1.5;19:K;20:shot:r2_unterwegs;21:U;24:shot:r3_kursoben;25:quit"
    # Nacht: Leuchtfeuer, Sektorenfeuer, Kartennacht
    # (N: Mittag -> nach Sonnenuntergang -> Nacht -> vor Sonnenaufgang)
    "nacht"   = "2:N;4:shot:n1_daemmerung;4.5:N;7:shot:n2_nacht;8:K;10:shot:n3_karte_nacht;10.5:K;11:V;13:shot:n4_plotter_nacht;14:quit"
    # Flachwasser-Alarm: Richtung Ufer fahren
    "alarm"   = "2:W+30;3:D+2;20:shot:a1;30:shot:a2;31:K;33:shot:a3_karte;34:quit"
    # Nah an Land (Laboe / Friedrichsort): Satellitenbild, Gelaende, Gebaeude, KI-Schiffe
    "kueste"  = "2:goto:54.4005,10.2150,120;4:shot:l1_laboe;5:goto:54.3870,10.1830,300;7:shot:l2_friedrichsort;8:goto:54.3330,10.1560,200;10:shot:l3_kiel;11:quit"
    # Auftraege: Brett oeffnen, ersten annehmen, Zielanzeige
    "auftrag" = "2:J;3:shot:j1_brett;4:F1;5:shot:j2_angenommen;6:K;7:shot:j3_karte;8:quit"
    # Schiffswechsel: Lotse, Schlepper, SAR, ..., Tanker fahren und Steuerstand
    "schiffe" = "2:B;4:shot:t1_lotse;4.5:B;6:shot:t2_schlepper;6.5:B;8:shot:t3_sar;8.5:B;10:shot:t4_zoll;10.5:B;12:shot:t5_feuer;12.5:B;14.5:shot:t6_container;15:B;17:shot:t7_tanker;18:W+25;19:D+4;44:shot:t8_tanker_fahrt;45:V;47:shot:t9_bruecke;48:quit"
    # Einsaetze vor Ort: Brand, Person im Wasser, verdaechtiges Boot
    "einsatz" = "2:J;3:F4;4:goto_target;7:shot:e1_feuer;8:X;9:J;10:F6;11:goto_target;14:shot:e2_sar;15:X;16:J;17:F3;18:goto_target;21:shot:e3_zoll;22:quit"
    # Kollision: mit Vollgas auf Tonne "8" zu (54.39961 N, 10.20602 E, tiefes Wasser), Boot muss abprallen
    "kollision" = "2:goto:54.39898,10.20602,0;3:W+14;8:shot:c1;10:shot:c2;14:shot:c3;15:K;15.5:wheel:8;17:shot:c4_karte;18:quit"
    # Radar: 1,5 sm nahe Friedrichsort (Kueste, Tonnen, Schiffe), dann 3 und 6 sm
    "radar"   = "2:goto:54.3950,10.2045,0;3:O;7:shot:r1_15sm;7.5:O;11:shot:r2_3sm;11.5:O;15:shot:r3_6sm;16:quit"
    # Bugstrahlruder: Tanker (7x B) im Stillstand 20 s nach Steuerbord drehen
    "bugstrahl" = "2:B;2.3:B;2.6:B;2.9:B;3.2:B;3.5:B;3.8:B;5:shot:b1_vorher;6:E+45;52:shot:b2_nachher;53:quit"
    # Spielstand: speichern, wegfahren, laden
    "spielstand" = "2:B;2.5:B;3:W+4;8:F5;9:shot:s1_gespeichert;10:B;10.5:W+6;17:shot:s2_weg;18:F9;19.5:shot:s3_geladen;20:quit"
}

foreach ($name in $szenarien.Keys) {
    if ($Nur -and $name -ne $Nur) { continue }
    $dir = Join-Path $root "fotos\$name"
    New-Item -ItemType Directory -Force $dir | Out-Null
    $env:MARITIM_SHOT_DIR = $dir
    $env:MARITIM_SCRIPT = $szenarien[$name]
    $env:MARITIM_UHRZEIT = "12.5"
    $env:MARITIM_DATUM = "21.06."
    Write-Host "== $name =="
    $p = Start-Process -FilePath $exe -WorkingDirectory $root -NoNewWindow -PassThru `
        -RedirectStandardOutput "$dir\log.txt" -RedirectStandardError "$dir\fehler.txt"
    if (-not $p.WaitForExit(180000)) { Write-Host "  haengt -> beendet"; $p.Kill() }
    Write-Host ("  Fotos: " + ((Get-ChildItem $dir -Filter *.png).Count))
    Get-Content "$dir\fehler.txt" -ErrorAction SilentlyContinue | Select-String -Pattern "panic|ERROR|error" | Select-Object -First 5
}
Remove-Item Env:MARITIM_SCRIPT, Env:MARITIM_SHOT_DIR, Env:MARITIM_UHRZEIT, Env:MARITIM_DATUM -ErrorAction SilentlyContinue
