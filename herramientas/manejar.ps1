# Abre una app de la suite y le manda eventos SOLO a su ventana (no mueve el ratón del usuario).
# -App elige cuál (tareas, fotos, reproductor, explorador); -Argumentos se le pasan tal cual.
# Uso (desde PowerShell): herramientas\manejar.ps1 -Pasos 'clic 100 148','espera 3','foto rendimiento'
# Pasos: 'clic x y' | 'derecho x y' | 'doble x y' | 'mover x y' | 'tecla vk' | 'ctrl vk' | 'mayus vk' | 'alt vk' | 'texto abc' |
#        'rueda x y n' | 'espera s' | 'foto nombre' | 'medir' | 'arrastrar x y x2 y2'
#        'menu' (textos del menú clásico abierto) | 'dialogo nombre' (foto del cuadro de diálogo abierto) | 'boton id' (lo pulsa; 2 = Cancelar, 1 = Aceptar)
#        'minimizar' | 'bandeja' (clic en el icono junto al reloj) | 'estado' (visible, minimizada, en primer plano)
#        'tamano ancho alto' (restaura la ventana y la deja de ese tamaño, sin traerla al frente)
#        'cpu s' (procesador usado durante s segundos) | 'preguntar id' (botón de un cuadro de confirmación) | 'casilla n' (marca o desmarca la casilla n de la lista del cuadro)
# Las coordenadas son del área cliente (las de la captura menos 8 con la ventana maximizada).
# Las fotos quedan en fase0\capturas\pruebas (no se suben a git).
param([string[]]$Pasos, [string]$Argumentos = '--max', [string]$App = 'tareas')
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class U {
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int como);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr despues, int x, int y, int ancho, int alto, uint como);
    delegate bool Ver(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Ver v, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
    public static string Estado(IntPtr h) {
        return "visible=" + IsWindowVisible(h) + " minimizada=" + IsIconic(h) + " primer_plano=" + ((GetWindowLongPtrW(h, -20).ToInt64() & 8) != 0);
    }
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint que);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr padre, IntPtr despues, string clase, string titulo);
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool unir);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern bool GetKeyboardState(byte[] estado);
    [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] estado);
    // Tecla con Ctrl (17) o Mayús (16): la ventana la ve apretada sin tocar el teclado del usuario.
    public static void Atajo(IntPtr h, int modificador, int tecla) {
        uint mensaje = tecla == 121 ? 0x104u : 0x100u; // F10 llega como tecla de sistema
        uint pid; uint destino = GetWindowThreadProcessId(h, out pid); uint yo = GetCurrentThreadId();
        AttachThreadInput(yo, destino, true);
        byte[] antes = new byte[256]; GetKeyboardState(antes);
        byte[] con = (byte[])antes.Clone(); con[modificador] |= 0x80;
        SetKeyboardState(con);
        PostMessageW(h, mensaje, (IntPtr)tecla, (IntPtr)1);
        System.Threading.Thread.Sleep(200);
        SetKeyboardState(antes);
        AttachThreadInput(yo, destino, false);
    }
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuStringW(IntPtr m, uint i, System.Text.StringBuilder s, int max, uint como);
    // Los textos de un menú clásico abierto (las separaciones y los dibujados por otros salen como "-").
    public static string Textos(IntPtr ventana) {
        IntPtr m = SendMessageW(ventana, 0x1E1, IntPtr.Zero, IntPtr.Zero);
        var t = new System.Text.StringBuilder();
        for (int i = 0; i < GetMenuItemCount(m); i++) {
            var s = new System.Text.StringBuilder(256);
            GetMenuStringW(m, (uint)i, s, 256, 0x400);
            t.Append(s.Length == 0 ? "-" : s.ToString()).Append(" | ");
        }
        return t.ToString();
    }
    // El cuadro de diálogo del proceso: una ventana visible que tiene dueña.
    public static IntPtr Dialogo(int proceso) {
        IntPtr hallado = IntPtr.Zero;
        EnumWindows((h, l) => {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (pid == proceso && IsWindowVisible(h) && GetWindow(h, 4) != IntPtr.Zero) { hallado = h; return false; }
            return true;
        }, IntPtr.Zero);
        if (hallado != IntPtr.Zero) return hallado;
        // Los menús clásicos son ventanas #32768, sin dueña visible para EnumWindows.
        IntPtr m = IntPtr.Zero;
        while ((m = FindWindowExW(IntPtr.Zero, m, "#32768", null)) != IntPtr.Zero) {
            uint pid; GetWindowThreadProcessId(m, out pid);
            if (pid == proceso && IsWindowVisible(m)) return m;
        }
        return IntPtr.Zero;
    }
}
'@
$raiz = Split-Path $PSScriptRoot
$fotos = Join-Path $raiz 'fase0\capturas\pruebas'
New-Item -ItemType Directory -Force $fotos | Out-Null
# La app pide administrador, y así Windows no dejaría mandarle eventos: se abre sin elevar.
# Para probarla como administrador, correr este script desde un PowerShell de administrador.
$env:__COMPAT_LAYER = 'RunAsInvoker'
# La ventana se abre detrás, sin interrumpir lo que se esté haciendo.
$env:SUITE_DISCRETO = '1'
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
            # Con más pares de coordenadas, el arrastre pasa por todos los puntos.
            'arrastrar' { $l = Punto $a[1] $a[2]; Enviar 0x200 0 $l; Enviar 0x201 1 $l; for ($i = 3; $i + 1 -lt $a.Count; $i += 2) { $l = Punto $a[$i] $a[$i + 1]; Enviar 0x200 1 $l }; Enviar 0x202 0 $l }
            'tecla'   { Enviar 0x100 ([int]$a[1]) 1 }
            'texto'   { foreach ($c in $a[1].ToCharArray()) { Enviar 0x102 ([int]$c) 1 } }
            'ctrl'    { [U]::Atajo($h, 17, [int]$a[1]) }
            'alt'     { Enviar 0x104 ([int]$a[1]) 1 }
            'mayus'   { [U]::Atajo($h, 16, [int]$a[1]) }
            'rueda'   { Enviar 0x20A ([int]$a[3] * 120 * 65536) (Punto $a[1] $a[2]) }
            'espera'  { Start-Sleep -Seconds ([double]$a[1]) }
            'tamano'  { [U]::ShowWindow($h, 4) | Out-Null; [U]::SetWindowPos($h, [IntPtr]::Zero, 60, 40, [int]$a[1], [int]$a[2], 0x14) | Out-Null; Start-Sleep -Milliseconds 500 }
            'minimizar' { Enviar 0x112 0xF020 0; Start-Sleep -Milliseconds 400 }
            'bandeja' { Enviar 0x8001 0 0x202; Start-Sleep -Milliseconds 400 }
            'estado'  { [U]::Estado($h) }
            # Si quedó minimizada (por ejemplo, con Win+D), se restaura sin traerla al frente.
            'foto'    { if ([U]::Estado($h) -like '*minimizada=True*') { [U]::ShowWindow($h, 4) | Out-Null; "se restauro antes de la foto" }; Start-Sleep -Milliseconds 400; &(Join-Path $PSScriptRoot 'capturar.ps1') -Ventana $h -Salida (Join-Path $fotos "$($a[1]).png") | Out-Null; "foto $($a[1])" }
            'menu'    { [U]::Textos([U]::Dialogo($p.Id)) }
            'dialogo' {
                Start-Sleep -Milliseconds 400
                $d = [U]::Dialogo($p.Id)
                if ($d -eq [IntPtr]::Zero) { "sin cuadro de dialogo en '$paso'" }
                else { & (Join-Path $PSScriptRoot 'capturar.ps1') -Ventana $d -Salida (Join-Path $fotos "$($a[1]).png") | Out-Null; "foto $($a[1])" }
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
    # Primero un cierre normal, para que quite su icono de junto al reloj.
    if (-not $p.HasExited) { Enviar 0x10 0 0; $p.WaitForExit(2000) | Out-Null }
    $p.Refresh()
    if (-not $p.HasExited) { Stop-Process -Id $p.Id }
}
