# Se ejecuta como administrador (con permiso del usuario). Solo maneja el Administrador de tareas:
# lo captura, lo devuelve a su sitio y lo cierra si lo abrio este proyecto.
param([int]$AbiertoPorMi = 0)
$base = $PSScriptRoot
& {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Sitio {
    [StructLayout(LayoutKind.Sequential)] public struct WP { public int len, flags, show, minX, minY, maxX, maxY, L, T, R, B; }
    [DllImport("user32.dll")] public static extern bool GetWindowPlacement(IntPtr h, ref WP p);
    [DllImport("user32.dll")] public static extern bool SetWindowPlacement(IntPtr h, ref WP p);
}
'@
    $mio = $false
    $p = Get-Process Taskmgr -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $p) { Start-Process taskmgr.exe; Start-Sleep 6; $p = Get-Process Taskmgr | Select-Object -First 1; $mio = $true }
    elseif ($p.Id -eq $AbiertoPorMi) { $mio = $true }
    $h = $p.MainWindowHandle
    $wp = New-Object Sitio+WP; $wp.len = 44
    [Sitio]::GetWindowPlacement($h, [ref]$wp) | Out-Null
    try { & (Join-Path $base 'capturar-menus.ps1') -App administrador }
    catch { "fallo: $($_.Exception.Message)" }
    [Sitio]::SetWindowPlacement($h, [ref]$wp) | Out-Null
    if ($mio) { $p.CloseMainWindow() | Out-Null; "administrador de tareas cerrado" }
} *>&1 | Out-File (Join-Path $base 'capturas\admin-log.txt') -Encoding utf8
