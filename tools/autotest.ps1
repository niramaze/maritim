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

# Szenarien stehen in tools/szenarien.txt (gemeinsam mit tools/autotest.sh fuer Linux)
$szenarien = [ordered]@{}
foreach ($zeile in Get-Content (Join-Path $PSScriptRoot "szenarien.txt") -Encoding UTF8) {
    if ($zeile -match '^\s*([a-z_]+)\s*=\s*(.+?)\s*$') { $szenarien[$Matches[1]] = $Matches[2] }
}
if ($env:MARITIM_NUR_LISTE) { $szenarien.Keys; exit 0 }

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
