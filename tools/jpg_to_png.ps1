# Wandelt assets/coast/kiel_sat.jpg in kiel_sat.png um (Windows-Bordmittel).
# Zusaetzlich eine kleine Vorschau kiel_sat_preview.png zum Anschauen.
param([string]$Src = "$PSScriptRoot\..\assets\coast\kiel_sat.jpg")
Add-Type -AssemblyName System.Drawing
$src = (Resolve-Path $Src).Path
$img = [System.Drawing.Image]::FromFile($src)
$png = [IO.Path]::ChangeExtension($src, '.png')
$img.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
"PNG: $png  ($($img.Width) x $($img.Height))"
$w = 650; $h = [int]($img.Height * $w / $img.Width)
$small = New-Object System.Drawing.Bitmap $img, $w, $h
$prev = [IO.Path]::Combine([IO.Path]::GetDirectoryName($src), 'kiel_sat_preview.png')
$small.Save($prev, [System.Drawing.Imaging.ImageFormat]::Png)
$small.Dispose(); $img.Dispose()
"Vorschau: $prev"
