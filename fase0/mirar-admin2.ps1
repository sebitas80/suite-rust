# Busca en que ventana interna cuelgan los controles del Administrador de tareas. No pulsa nada.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class H {
    delegate bool Cb(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, Cb c, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
    public static List<IntPtr> Hijas(IntPtr p) { var l = new List<IntPtr>(); EnumChildWindows(p, (h, x) => { l.Add(h); return true; }, IntPtr.Zero); return l; }
    public static string Clase(IntPtr h) { var s = new StringBuilder(128); GetClassName(h, s, 128); return s.ToString(); }
}
'@
$A = [System.Windows.Automation.AutomationElement]
$todo = [System.Windows.Automation.Condition]::TrueCondition
$h = (Get-Process Taskmgr).MainWindowHandle
[H]::keybd_event(0x12, 0, 0, [IntPtr]::Zero); [H]::keybd_event(0x12, 0, 2, [IntPtr]::Zero)
[H]::SetForegroundWindow($h) | Out-Null
Start-Sleep 2
"principal: $($A::FromHandle($h).FindAll('Descendants', $todo).Count)"
foreach ($c in [H]::Hijas($h)) {
    try { $n = $A::FromHandle($c).FindAll('Descendants', $todo).Count } catch { $n = -1 }
    "  $c $([H]::Clase($c)) -> $n"
}
