# Startet Maritim (baut vorher neu, falls Code geaendert wurde).
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location $PSScriptRoot
cargo run
