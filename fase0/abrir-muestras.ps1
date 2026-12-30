# Guarda las capturas del usuario y abre cada app con archivos de muestra de Windows (no personales).
$base = $PSScriptRoot
$orig = Join-Path $base 'capturas\originales\administrador'
$muestras = Join-Path $base 'muestras'
New-Item -ItemType Directory -Force $orig, $muestras | Out-Null

$nombres = 'procesos', 'procesos-menu-abierto', 'rendimiento-gpu', 'historial', 'arranque', 'usuarios', 'detalles', 'servicios'
$caps = @(Get-ChildItem "$env:USERPROFILE\Pictures\Screenshots" -Filter '*2026-12-29 22[45]*.png' | Sort-Object Name)
if ($caps.Count -eq $nombres.Count) {
    for ($i = 0; $i -lt $caps.Count; $i++) { Copy-Item $caps[$i].FullName (Join-Path $orig "$($nombres[$i]).png") }
}
"copiadas: $(@(Get-ChildItem $orig).Count)"

Copy-Item 'C:\Windows\Web\Wallpaper\Windows\img0.jpg' (Join-Path $muestras 'foto.jpg') -Force
Copy-Item 'C:\Windows\Media\Alarm01.wav' (Join-Path $muestras 'audio.wav') -Force
Set-Content (Join-Path $muestras 'nota.txt') 'muestra' -Encoding utf8
New-Item -ItemType Directory -Force (Join-Path $muestras 'carpeta') | Out-Null

Start-Process explorer.exe $muestras
Start-Process "ms-photos:viewer?fileName=$(Join-Path $muestras 'foto.jpg')"
Start-Process 'shell:AppsFolder\Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic'
Start-Sleep -Seconds 12
