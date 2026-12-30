# Captura solo la ventana de un proceso, sin tocarla. Uso: capturar.ps1 -Proceso Taskmgr -Salida x.png
param([string]$Proceso, [Parameter(Mandatory)][string]$Salida, [IntPtr]$Ventana = [IntPtr]::Zero)
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class V {
    [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
}
'@
[V]::SetProcessDPIAware() | Out-Null
$h = $Ventana
if ($h -eq [IntPtr]::Zero) { $h = (Get-Process $Proceso -ErrorAction Stop | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1).MainWindowHandle }
if (-not $h -or $h -eq [IntPtr]::Zero) { throw "Sin ventana: $Proceso" }
if ([V]::IsIconic($h)) { throw "La ventana de $Proceso está minimizada" }
$r = New-Object V+R
[V]::GetWindowRect($h, [ref]$r) | Out-Null
$img = New-Object System.Drawing.Bitmap ($r.Ri - $r.L), ($r.B - $r.T)
$g = [System.Drawing.Graphics]::FromImage($img)
$dc = $g.GetHdc()
$ok = [V]::PrintWindow($h, $dc, 2)
$g.ReleaseHdc($dc); $g.Dispose()
$img.Save($Salida); $img.Dispose()
"capturada=$ok $($r.Ri - $r.L)x$($r.B - $r.T)"
