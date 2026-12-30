# Mide cada prototipo 3 veces (mediana), guarda una captura solo de su ventana y cierra lo que abre.
$medir = Join-Path $PSScriptRoot 'medir.ps1'
$bin = Join-Path $PSScriptRoot 'prototipos\target\release'
$capturas = Join-Path $PSScriptRoot 'capturas'
New-Item -ItemType Directory -Force $capturas | Out-Null

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class V {
    [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
}
'@
[V]::SetProcessDPIAware() | Out-Null

$variantes = @(
    @{ Nombre = 'winui';          Exe = 'p-reactor.exe'; Env = @{} },
    @{ Nombre = 'slint-gpu';      Exe = 'p-slint.exe';   Env = @{} },
    @{ Nombre = 'slint-software'; Exe = 'p-slint.exe';   Env = @{ SLINT_BACKEND = 'winit-software' } },
    @{ Nombre = 'd2d-gpu';        Exe = 'p-d2d.exe';     Env = @{} },
    @{ Nombre = 'd2d-software';   Exe = 'p-d2d.exe';     Env = @{ PROTO_WARP = '1' } })

$res = foreach ($v in $variantes) {
    foreach ($k in $v.Env.Keys) { Set-Item "env:$k" $v.Env[$k] }
    $muestras = @()
    foreach ($n in 1..3) {
        $p = Start-Process (Join-Path $bin $v.Exe) -PassThru
        Start-Sleep -Seconds 12
        $p.Refresh()
        if ($p.HasExited) { Write-Warning "$($v.Nombre) se cerró solo (código $($p.ExitCode))"; break }
        $muestras += (& $medir -Id $p.Id).MB
        if ($n -eq 1 -and $p.MainWindowHandle -ne 0) {
            $r = New-Object V+R
            [V]::GetWindowRect($p.MainWindowHandle, [ref]$r) | Out-Null
            $img = New-Object System.Drawing.Bitmap ($r.Ri - $r.L), ($r.B - $r.T)
            $g = [System.Drawing.Graphics]::FromImage($img)
            $dc = $g.GetHdc()
            [V]::PrintWindow($p.MainWindowHandle, $dc, 2) | Out-Null
            $g.ReleaseHdc($dc); $g.Dispose()
            $img.Save((Join-Path $capturas "$($v.Nombre).png")); $img.Dispose()
        }
        Stop-Process -Id $p.Id
        Start-Sleep -Seconds 1
    }
    foreach ($k in $v.Env.Keys) { Remove-Item "env:$k" }
    [pscustomobject]@{ Variante = $v.Nombre; MB = ($muestras | Sort-Object)[[int][math]::Floor($muestras.Count / 2)]; Muestras = $muestras -join ' / ' }
}

$tm = Get-Process Taskmgr -ErrorAction SilentlyContinue | Select-Object -First 1
if ($tm) { $res += [pscustomobject]@{ Variante = 'Administrador de Windows'; MB = (& $medir -Id $tm.Id).MB; Muestras = 'ya estaba abierto' } }
$res | Format-Table -AutoSize | Out-String -Width 160
$res | ConvertTo-Json | Set-Content (Join-Path $PSScriptRoot 'medidas.json') -Encoding utf8
