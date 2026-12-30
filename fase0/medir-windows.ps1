# Abre las apps de Windows, las deja reposar, las mide y cierra SOLO lo que abrió este script.
$medir = Join-Path $PSScriptRoot 'medir.ps1'
$res = @()

# Administrador de tareas: si ya está abierto se mide sin tocarlo.
$tm = Get-Process Taskmgr -ErrorAction SilentlyContinue | Select-Object -First 1
if ($tm) { $res += & $medir -Id $tm.Id }

foreach ($app in @(
        @{ Proc = 'Photos'; Uri = 'ms-photos:viewer?fileName=C:\Windows\Web\Wallpaper\Windows\img0.jpg' },
        @{ Proc = 'Microsoft.Media.Player'; Uri = 'shell:AppsFolder\Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic' })) {
    $antes = @(Get-Process $app.Proc -ErrorAction SilentlyContinue | ForEach-Object Id)
    if ($antes) { $res += & $medir -Id $antes[0]; continue }
    Start-Process $app.Uri
    Start-Sleep -Seconds 15
    $nuevo = Get-Process $app.Proc -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($nuevo) { $res += & $medir -Id $nuevo.Id; Stop-Process -Id $nuevo.Id }
    else { Write-Warning "No arrancó $($app.Proc)" }
}

# Explorador: lo que crece explorer.exe al abrir una ventana.
$ex = (Get-Process explorer | Sort-Object StartTime | Select-Object -First 1).Id
$shell = New-Object -ComObject Shell.Application
$previas = @($shell.Windows() | ForEach-Object { $_.HWND })
$base = (& $medir -Id $ex -SinHijos).MB
Start-Process explorer.exe 'C:\Windows\Web'
Start-Sleep -Seconds 10
$con = (& $medir -Id $ex -SinHijos).MB
$shell.Windows() | Where-Object { $previas -notcontains $_.HWND } | ForEach-Object { $_.Quit() }
$res += [pscustomobject]@{ Proceso = 'explorer.exe (con 1 ventana abierta por la prueba)'; Id = $ex; Hijos = 0; MB = $con }
$res += [pscustomobject]@{ Proceso = 'ventana del explorador (diferencia)'; Id = $ex; Hijos = 0; MB = [math]::Round($con - $base, 1) }

$res | Format-Table Proceso, Hijos, MB -AutoSize | Out-String -Width 160
