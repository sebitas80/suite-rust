# Nivel de permisos del Administrador de tareas y resultado real de maximizarlo.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class V {
    [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
    [DllImport("user32.dll", SetLastError = true)] public static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll", SetLastError = true)] public static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int cx, int cy, uint f);
    [DllImport("user32.dll", SetLastError = true)] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool i, int pid);
    [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t);
    [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr t, int c, out int v, int n, out int r);
    public static string Token(int pid) {
        IntPtr t; if (!OpenProcessToken(OpenProcess(0x1000, false, pid), 8, out t)) return "sin acceso";
        int el, ui, n; GetTokenInformation(t, 20, out el, 4, out n); GetTokenInformation(t, 26, out ui, 4, out n);
        return "elevado=" + el + " uiAccess=" + ui;
    }
}
'@
[V]::SetProcessDPIAware() | Out-Null
$p = Get-Process Taskmgr
"taskmgr $($p.Id): $([V]::Token($p.Id))"
"yo: $([V]::Token($PID))"
$h = $p.MainWindowHandle
function Rect { $r = New-Object V+R; [V]::GetWindowRect($h, [ref]$r) | Out-Null; "$($r.L),$($r.T) $($r.Ri - $r.L)x$($r.B - $r.T)" }
"antes: $(Rect)"
$a = [V]::ShowWindow($h, 3); $e = [Runtime.InteropServices.Marshal]::GetLastWin32Error(); "ShowWindow=$a error=$e"
$b = [V]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x43); $e = [Runtime.InteropServices.Marshal]::GetLastWin32Error(); "SetWindowPos=$b error=$e"
$c = [V]::PostMessage($h, 0x112, [IntPtr]0xF030, [IntPtr]::Zero); $e = [Runtime.InteropServices.Marshal]::GetLastWin32Error(); "maximizar por mensaje=$c error=$e"
Start-Sleep 2
"despues: $(Rect)"
