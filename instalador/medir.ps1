# Mide las apps de Windows y las de la suite con los mismos archivos, y escribe comparativa.json.
# Abre y cierra SOLO lo que abre él; si una original ya está abierta, no la toca y queda "sin medir".
# Uso: powershell -File instalador\medir.ps1 (con las apps ya compiladas: cargo build --release).
# -Solo reproductor,explorador vuelve a medir solo esas y conserva el resto del archivo.
param([string[]]$Solo = @('tareas', 'fotos', 'reproductor', 'explorador', 'bloc', 'calculadora', 'recortes', 'paint', 'configuracion'))
# Con -File las listas llegan como un solo texto separado por comas.
$Solo = $Solo -split ','
$raiz = Split-Path $PSScriptRoot
$exes = Join-Path $raiz 'target\release'
$muestras = Join-Path $raiz 'fase0\muestras'
$foto = Join-Path $muestras 'foto.jpg'
$datos = Join-Path $env:TEMP 'suite-rust-medicion'
New-Item -ItemType Directory -Force $datos | Out-Null

function Arbol([int[]]$raices) {
    $todos = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
    $arbol = @($raices)
    for ($i = 0; $i -lt $arbol.Count; $i++) {
        $arbol += $todos | Where-Object { $_.ParentProcessId -eq $arbol[$i] -and $arbol -notcontains [int]$_.ProcessId } | ForEach-Object { [int]$_.ProcessId }
    }
    $arbol
}
function Memoria([int[]]$ids) {
    $perf = @{}
    Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate | ForEach-Object { $perf[[int]$_.IDProcess] = [double]$_.WorkingSetPrivate }
    [math]::Round(($ids | ForEach-Object { $perf[$_] } | Measure-Object -Sum).Sum / 1MB, 1)
}
function Procesador([int[]]$ids) {
    $ms = { ($ids | ForEach-Object { (Get-Process -Id $_ -ErrorAction SilentlyContinue).TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum }
    $antes = & $ms; Start-Sleep -Seconds 10
    [math]::Round(((& $ms) - $antes) / 10, 1)
}
function Mediana($v) { $o = @($v | Sort-Object); $o[[int][math]::Floor($o.Count / 2)] }

# Tres vueltas: abre, deja reposar 12 s, mide 10 s de procesador y la memoria, y cierra lo abierto.
function Medir([scriptblock]$abrir, [string]$nombre) {
    if (Get-Process $nombre -ErrorAction SilentlyContinue) { Write-Warning "$nombre ya está abierto: no se mide"; return $null }
    $mb = @(); $cpu = @()
    foreach ($vuelta in 1..3) {
        & $abrir
        Start-Sleep -Seconds 12
        $ids = @(Get-Process $nombre -ErrorAction SilentlyContinue | ForEach-Object Id)
        if (-not $ids) { Write-Warning "no arrancó $nombre"; return $null }
        $arbol = @(Arbol $ids)
        $cpu += Procesador $arbol
        $mb += Memoria $arbol
        $arbol | ForEach-Object { Stop-Process -Id $_ -ErrorAction SilentlyContinue }
        Start-Sleep -Seconds 3
    }
    @{ memoria = (Mediana $mb); cpu = (Mediana $cpu) }
}
function Suite([string]$app, [string]$argumentos) {
    $como = @{ FilePath = (Join-Path $exes "$app.exe") }
    if ($argumentos) { $como.ArgumentList = $argumentos }
    Medir { $env:SUITE_DATOS = $datos; $env:__COMPAT_LAYER = 'RunAsInvoker'; Start-Process @como; Remove-Item Env:SUITE_DATOS, Env:__COMPAT_LAYER }.GetNewClosure() $app
}
function CarpetaMB([string]$ruta) {
    if ($ruta) { [math]::Round((Get-ChildItem $ruta -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum / 1MB, 1) }
}
function Paquete([string]$nombre) { CarpetaMB (Get-AppxPackage $nombre | Select-Object -First 1).InstallLocation }
function Ejecutable([string]$app) { [math]::Round((Get-Item (Join-Path $exes "$app.exe")).Length / 1MB, 2) }

$archivo = Join-Path $PSScriptRoot 'comparativa.json'
$r = [ordered]@{}
if (Test-Path $archivo) {
    $previo = [IO.File]::ReadAllText($archivo) | ConvertFrom-Json
    $previo.piezas.PSObject.Properties | ForEach-Object { $r[$_.Name] = $_.Value }
}

# Administrador de tareas: el de Windows solo si ya está abierto (abrirlo pide permisos).
if ($Solo -contains 'tareas') {
$tm = Get-Process Taskmgr -ErrorAction SilentlyContinue | Select-Object -First 1
$original = if ($tm) { @{ memoria = (Memoria @(Arbol $tm.Id)); cpu = $null } }
$r.tareas = @{ original = $original; rust = (Suite 'tareas' '--max'); disco_original = $null; disco_rust = (Ejecutable 'tareas')
    como = 'La de Windows ya estaba abierta (con permisos); la de Rust sin elevar, en Procesos.' }
}

if ($Solo -contains 'fotos') {
$r.fotos = @{ original = (Medir { Start-Process "ms-photos:viewer?fileName=$foto" }.GetNewClosure() 'Photos'); rust = (Suite 'fotos' "`"$foto`"")
    disco_original = (Paquete 'Microsoft.Windows.Photos'); disco_rust = (Ejecutable 'fotos'); como = 'Las dos abriendo la misma foto de 3840x2400.' }
}

if ($Solo -contains 'reproductor') {
$r.reproductor = @{ original = (Medir { Start-Process 'shell:AppsFolder\Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic' } 'Microsoft.Media.Player')
    rust = (Suite 'reproductor' ''); disco_original = (Paquete 'Microsoft.ZuneMusic'); disco_rust = (Ejecutable 'reproductor'); como = 'Las dos recién abiertas, sin reproducir.' }
}

# Explorador: en Windows la ventana vive en explorer.exe (a veces en otro proceso), así que se mide
# cuánto crecen todos juntos.
if ($Solo -contains 'explorador') {
function TodoExplorer { Memoria @(Get-Process explorer | ForEach-Object Id) }
$shell = New-Object -ComObject Shell.Application
$crece = @()
foreach ($vuelta in 1..3) {
    $previas = @($shell.Windows() | ForEach-Object { $_.HWND })
    $base = TodoExplorer
    Start-Process explorer.exe "$env:windir\Web"
    Start-Sleep -Seconds 10
    $crece += [math]::Round((TodoExplorer) - $base, 1)
    $shell.Windows() | Where-Object { $previas -notcontains $_.HWND } | ForEach-Object { $_.Quit() }
    Start-Sleep -Seconds 5
}
$m = Mediana $crece
Write-Host "explorer.exe crece: $($crece -join ' / ') MB"
$original = $null
if ($m -gt 0) { $original = @{ memoria = $m; cpu = $null } }
$r.explorador = @{ original = $original; rust = (Suite 'explorador' "`"$env:windir\Web`"")
    disco_original = $null; disco_rust = (Ejecutable 'explorador'); como = 'Una ventana en C:\Windows\Web. En Windows es lo que crece explorer.exe al abrirla.' }
}

# El Bloc de notas de Windows no se abre: volvería a mostrar las pestañas que tenga guardadas.
if ($Solo -contains 'bloc') {
$r.bloc = @{ original = $null; rust = (Suite 'bloc' ''); disco_original = (Paquete 'Microsoft.WindowsNotepad'); disco_rust = (Ejecutable 'bloc')
    como = 'La de Rust recién abierta. La de Windows no se midió: al abrirla vuelve a mostrar tus pestañas.' }
}

# El resto: cada par recién abierto. Si la de Windows ya está abierta, queda sin medir.
function Par([string]$id, [string]$abrir, [string]$proceso, [string]$paquete) {
    $original = Medir { Start-Process $abrir }.GetNewClosure() $proceso
    $disco = $null
    if ($paquete) { $disco = Paquete $paquete }
    @{ original = $original; rust = (Suite $id ''); disco_original = $disco; disco_rust = (Ejecutable $id)
        como = $(if ($original) { 'Las dos recién abiertas.' } else { 'La de Rust recién abierta; la de Windows ya estaba abierta y no se tocó.' }) }
}
if ($Solo -contains 'calculadora') { $r.calculadora = Par 'calculadora' 'shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App' 'CalculatorApp' 'Microsoft.WindowsCalculator' }
if ($Solo -contains 'recortes') { $r.recortes = Par 'recortes' 'shell:AppsFolder\Microsoft.ScreenSketch_8wekyb3d8bbwe!App' 'SnippingTool' 'Microsoft.ScreenSketch' }
if ($Solo -contains 'paint') { $r.paint = Par 'paint' 'shell:AppsFolder\Microsoft.Paint_8wekyb3d8bbwe!App' 'mspaint' 'Microsoft.Paint' }
# La Configuración de Windows es parte del sistema: no se compara el espacio en disco.
if ($Solo -contains 'configuracion') { $r.configuracion = Par 'configuracion' 'ms-settings:' 'SystemSettings' '' }

$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim() -replace ' \d+-Core Processor$', ''
$salida = [ordered]@{ fecha = (Get-Date -Format 'yyyy-MM-dd'); equipo = "$cpu, Windows 11"; piezas = $r }
$json = $salida | ConvertTo-Json -Depth 6
[IO.File]::WriteAllText($archivo, $json, [Text.UTF8Encoding]::new($false))
$json
