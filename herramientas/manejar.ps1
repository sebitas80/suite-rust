# Abre una app de la suite y le manda eventos SOLO a su ventana (no mueve el ratón del usuario).
# -App elige cuál (tareas, fotos, reproductor, explorador); -Argumentos se le pasan tal cual.
# Uso (desde PowerShell): herramientas\manejar.ps1 -Pasos 'clic 100 148','espera 3','foto rendimiento'
# Pasos: 'clic x y' | 'derecho x y' | 'doble x y' | 'mover x y' | 'tecla vk' | 'texto abc' |
#        'rueda x y n' | 'espera s' | 'foto nombre' | 'medir' | 'arrastrar x y x2 y2'
#        'dialogo nombre' (foto del cuadro de diálogo abierto) | 'boton id' (lo pulsa; 2 = Cancelar, 1 = Aceptar)
#        'cpu s' (procesador usado durante s segundos) | 'preguntar id' (botón de un cuadro de confirmación) | 'casilla n' (marca o desmarca la casilla n de la lista del cuadro)
# Las coordenadas son del área cliente (las de la captura menos 8 con la ventana maximizada).
# Las fotos quedan en fase0\capturas\pruebas (no se suben a git).
param([string[]]$Pasos, [string]$Argumentos = '--max', [string]$App = 'tareas')
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class U {
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    delegate bool Ver(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Ver v, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint que);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr padre, IntPtr despues, string clase, string titulo);
    // El cuadro de diálogo del proceso: una ventana visible que tiene dueña.
    public static IntPtr Dialogo(int proceso) {
        IntPtr hallado = IntPtr.Zero;
        EnumWindows((h, l) => {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (pid == proceso && IsWindowVisible(h) && GetWindow(h, 4) != IntPtr.Zero) { hallado = h; return false; }
            return true;
        }, IntPtr.Zero);
        return hallado;
    }
}
'@
$raiz = Split-Path $PSScriptRoot
$fotos = Join-Path $raiz 'fase0\capturas\pruebas'
New-Item -ItemType Directory -Force $fotos | Out-Null
# La app pide administrador, y así Windows no dejaría mandarle eventos: se abre sin elevar.
# Para probarla como administrador, correr este script desde un PowerShell de administrador.
$env:__COMPAT_LAYER = 'RunAsInvoker'
$p = Start-Process (Join-Path $raiz "target\release\$App.exe") -ArgumentList $Argumentos -PassThru
Start-Sleep -Seconds 3
$p.Refresh()
$h = $p.MainWindowHandle
function Enviar($m, $w, $l) { [U]::PostMessageW($h, $m, [IntPtr]$w, [IntPtr]$l) | Out-Null; Start-Sleep -Milliseconds 60 }
function Punto($x, $y) { ([int]$y -shl 16) -bor ([int]$x -band 0xffff) }
try {
    foreach ($paso in $Pasos) {
        if ($p.HasExited) { "SE CERRO SOLO en el paso '$paso', codigo $($p.ExitCode)"; break }
        $a = $paso -split ' '
        switch ($a[0]) {
            'clic'    { $l = Punto $a[1] $a[2]; Enviar 0x200 0 $l; Enviar 0x201 1 $l; Enviar 0x202 0 $l }
            'doble'   { $l = Punto $a[1] $a[2]; Enviar 0x200 0 $l; Enviar 0x201 1 $l; Enviar 0x202 0 $l; Enviar 0x203 1 $l; Enviar 0x202 0 $l }
            'derecho' { $l = Punto $a[1] $a[2]; Enviar 0x200 0 $l; Enviar 0x204 2 $l; Enviar 0x205 0 $l }
            'mover'   { Enviar 0x200 0 (Punto $a[1] $a[2]) }
            'arrastrar' { $l = Punto $a[1] $a[2]; $f = Punto $a[3] $a[4]; Enviar 0x200 0 $l; Enviar 0x201 1 $l; Enviar 0x200 1 $f; Enviar 0x202 0 $f }
            'tecla'   { Enviar 0x100 ([int]$a[1]) 1 }
            'texto'   { foreach ($c in $a[1].ToCharArray()) { Enviar 0x102 ([int]$c) 1 } }
            'rueda'   { Enviar 0x20A ([int]$a[3] * 120 * 65536) (Punto $a[1] $a[2]) }
            'espera'  { Start-Sleep -Seconds ([double]$a[1]) }
            'foto'    { Start-Sleep -Milliseconds 400; & (Join-Path $raiz 'fase0\capturar.ps1') -Ventana $h -Salida (Join-Path $fotos "$($a[1]).png") | Out-Null; "foto $($a[1])" }
            'dialogo' {
                Start-Sleep -Milliseconds 400
                $d = [U]::Dialogo($p.Id)
                if ($d -eq [IntPtr]::Zero) { "sin cuadro de dialogo en '$paso'" }
                else { & (Join-Path $raiz 'fase0\capturar.ps1') -Ventana $d -Salida (Join-Path $fotos "$($a[1]).png") | Out-Null; "foto $($a[1])" }
            }
            'boton'   { $d = [U]::Dialogo($p.Id); if ($d -ne [IntPtr]::Zero) { [U]::PostMessageW($d, 0x111, [IntPtr][int]$a[1], [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 300 } }
            'preguntar' { $d = [U]::Dialogo($p.Id); if ($d -ne [IntPtr]::Zero) { [U]::PostMessageW($d, 0x466, [IntPtr][int]$a[1], [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 500 } }
            'casilla' {
                $lista = [U]::FindWindowExW([U]::Dialogo($p.Id), [IntPtr]::Zero, 'SysListView32', $null)
                foreach ($tecla in @(0x24) + @(0x28) * [int]$a[1] + 0x20) { [U]::PostMessageW($lista, 0x100, [IntPtr]$tecla, [IntPtr]1) | Out-Null; Start-Sleep -Milliseconds 80 }
            }
            'cpu'     { $p.Refresh(); $antes = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep -Seconds ([double]$a[1]); $p.Refresh(); "cpu {0:N1} ms/s" -f (($p.TotalProcessorTime.TotalMilliseconds - $antes) / [double]$a[1]) }
            'medir'   { $priv = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate; "memoria privada {0:N1} MB" -f ($priv / 1MB) }
        }
    }
    if (-not $p.HasExited) { "sigue en pie" }
} finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id }
}
