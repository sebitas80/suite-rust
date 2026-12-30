# Repite las capturas del explorador, fotos y reproductor. Guarda las anteriores hasta comprobar las nuevas.
$base = $PSScriptRoot
$orig = Join-Path $base 'capturas\originales'
if (Get-Process Photos, Microsoft.Media.Player -ErrorAction SilentlyContinue) { "Fotos o el Reproductor ya estan abiertos: no sigo"; exit 1 }
foreach ($a in 'explorador', 'fotos', 'reproductor') {
    $viejo = Join-Path $orig "${a}_previo"
    if (-not (Test-Path $viejo)) { Rename-Item -LiteralPath (Join-Path $orig $a) -NewName "${a}_previo" }
}
$inicio = Get-Date
& (Join-Path $base 'abrir-muestras.ps1') | Out-Null
foreach ($a in 'explorador', 'explorador-extra', 'fotos', 'editor', 'reproductor', 'reproductor-extra') {
    "== $a"
    powershell -NoProfile -STA -ExecutionPolicy Bypass -File (Join-Path $base 'capturar-menus.ps1') -App $a 2>&1 | ForEach-Object { "$_" }
}
& (Join-Path $base 'cerrar-muestras.ps1') | Out-Null
# Lo que quede de Fotos o del Reproductor lo arranco este script
Get-Process Photos, Microsoft.Media.Player -ErrorAction SilentlyContinue | Where-Object StartTime -gt $inicio | Stop-Process
"== resumen"
foreach ($a in 'explorador', 'fotos', 'reproductor') {
    '{0}: {1} capturas, {2} con medidas (antes {3})' -f $a, @(Get-ChildItem "$orig\$a" -Filter *.png).Count,
        @(Get-ChildItem "$orig\$a" -Filter *.json).Count, @(Get-ChildItem "$orig\${a}_previo" -Filter *.png).Count
}
