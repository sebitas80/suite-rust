# Pregunta que control hay en varios puntos de la ventana maximizada. No pulsa nada.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class V {
    [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int cx, int cy, uint f);
}
'@
[V]::SetProcessDPIAware() | Out-Null
$A = [System.Windows.Automation.AutomationElement]
$todo = [System.Windows.Automation.Condition]::TrueCondition
$h = (Get-Process Taskmgr).MainWindowHandle
[V]::ShowWindow($h, 3) | Out-Null
[V]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x43) | Out-Null
Start-Sleep 2
$r = New-Object V+R; [V]::GetWindowRect($h, [ref]$r) | Out-Null
"ventana: $($r.L),$($r.T) $($r.Ri - $r.L)x$($r.B - $r.T)"
$w = [System.Windows.Automation.TreeWalker]::ControlViewWalker
foreach ($punto in @(@(90, 158), @(1500, 78), @(650, 140), @(968, 30), @(30, 78))) {
    $e = $A::FromPoint((New-Object System.Windows.Point ($r.L + $punto[0]), ($r.T + $punto[1])))
    $cadena = @(); $n = $e
    for ($k = 0; $k -lt 6 -and $n; $k++) {
        $c = $n.Current
        $cadena += "$($c.ControlType.ProgrammaticName -replace 'ControlType\.')'$($c.Name)'[$($c.AutomationId)]"
        $n = $w.GetParent($n)
    }
    "($($punto[0]),$($punto[1])): " + ($cadena -join ' < ')
    $pa = $w.GetParent($e)
    if ($pa) { "   hermanos+hijos del padre: $($pa.FindAll('Descendants', $todo).Count)" }
}
[V]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x13) | Out-Null
