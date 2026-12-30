# Abre tareas.exe y le manda eventos SOLO a su ventana (no mueve el ratón del usuario).
# Uso (desde PowerShell): herramientas\manejar.ps1 -Pasos 'clic 100 148','espera 3','foto rendimiento'
# Pasos: 'clic x y' | 'derecho x y' | 'doble x y' | 'mover x y' | 'tecla vk' | 'texto abc' |
#        'rueda x y n' | 'espera s' | 'foto nombre' | 'medir'
# Las coordenadas son del área cliente (las de la captura menos 8 con la ventana maximizada).
# Las fotos quedan en fase0\capturas\pruebas (no se suben a git).
param([string[]]$Pasos, [string]$Argumentos = '--max')
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class U {
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
}
'@
$raiz = Split-Path $PSScriptRoot
$fotos = Join-Path $raiz 'fase0\capturas\pruebas'
New-Item -ItemType Directory -Force $fotos | Out-Null
# La app pide administrador, y así Windows no dejaría mandarle eventos: se abre sin elevar.
# Para probarla como administrador, correr este script desde un PowerShell de administrador.
$env:__COMPAT_LAYER = 'RunAsInvoker'
$p = Start-Process (Join-Path $raiz 'target\release\tareas.exe') -ArgumentList $Argumentos -PassThru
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
            'tecla'   { Enviar 0x100 ([int]$a[1]) 1 }
            'texto'   { foreach ($c in $a[1].ToCharArray()) { Enviar 0x102 ([int]$c) 1 } }
            'rueda'   { Enviar 0x20A ([int]$a[3] * 120 * 65536) (Punto $a[1] $a[2]) }
            'espera'  { Start-Sleep -Seconds ([double]$a[1]) }
            'foto'    { Start-Sleep -Milliseconds 400; & (Join-Path $raiz 'fase0\capturar.ps1') -Proceso tareas -Salida (Join-Path $fotos "$($a[1]).png") | Out-Null; "foto $($a[1])" }
            'medir'   { $priv = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate; "memoria privada {0:N1} MB" -f ($priv / 1MB) }
        }
    }
    if (-not $p.HasExited) { "sigue en pie" }
} finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id }
}
