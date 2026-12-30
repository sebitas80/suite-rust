# Recorre menus y paginas (UI Automation) y captura cada estado. Nunca pulsa acciones que modifiquen archivos.
param([Parameter(Mandatory)][ValidateSet('explorador', 'explorador-extra', 'explorador-menu', 'fotos', 'editor', 'reproductor', 'reproductor-extra', 'administrador')][string]$App)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class V {
    [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int cx, int cy, uint f);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, int d, IntPtr e);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
    [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
}
'@
[V]::SetProcessDPIAware() | Out-Null
$A = [System.Windows.Automation.AutomationElement]
$todo = [System.Windows.Automation.Condition]::TrueCondition
$titulo = @{ explorador = '^muestras - Explorador'; fotos = '^foto\.jpg$'; editor = 'foto\.jpg|^Fotos|^Editar'; reproductor = '^Reproductor multimedia$'; administrador = '^Administrador de tareas$' }[($App -replace '-extra|-menu')]
$win = $A::RootElement.FindAll('Children', $todo) | Where-Object { $_.Current.Name -match $titulo } | Select-Object -First 1
if (-not $win) { throw "No encuentro la ventana de $App" }
$h = [IntPtr]$win.Current.NativeWindowHandle
$dir = Join-Path $PSScriptRoot "capturas\originales\$($App -replace 'editor', 'fotos' -replace '-extra|-menu')"
New-Item -ItemType Directory -Force $dir | Out-Null

function Frente {
    if ([V]::GetForegroundWindow() -eq $h) { return $true }
    [V]::keybd_event(0x12, 0, 0, [IntPtr]::Zero); [V]::keybd_event(0x12, 0, 2, [IntPtr]::Zero)
    [V]::SetForegroundWindow($h) | Out-Null
    Start-Sleep -Milliseconds 300
    [V]::GetForegroundWindow() -eq $h
}
function Pulsar($e) {
    $x = Patron $e ([System.Windows.Automation.InvokePattern]); if ($x) { $x.Invoke(); return }
    $x = Patron $e ([System.Windows.Automation.SelectionItemPattern]); if ($x) { $x.Select(); return }
    $x = Patron $e ([System.Windows.Automation.ExpandCollapsePattern]); if ($x) { $x.Expand(); return }
    $x = Patron $e ([System.Windows.Automation.TogglePattern]); if ($x) { $x.Toggle() }
}
# Posicion y tamano de cada control, relativos a la ventana: con esto se calca el diseno
function Medidas([IntPtr]$v, $r, [string]$archivo) {
    $lista = foreach ($el in $A::FromHandle($v).FindAll('Descendants', $todo)) {
        $c = $el.Current
        $b = $c.BoundingRectangle
        if ($c.IsOffscreen -or $b.IsEmpty) { continue }
        [pscustomobject]@{ tipo = $c.ControlType.ProgrammaticName -replace 'ControlType\.'; nombre = $c.Name; id = $c.AutomationId
            x = [int]($b.X - $r.L); y = [int]($b.Y - $r.T); an = [int]$b.Width; al = [int]$b.Height }
    }
    $lista | ConvertTo-Json -Compress | Set-Content $archivo -Encoding utf8
}
# Captura un dialogo propio de la app (solo si es suyo) y lo cancela con Esc
function Dialogo([string]$nombre) {
    Start-Sleep 2
    $f = [V]::GetForegroundWindow(); $p = [uint32]0
    [V]::GetWindowThreadProcessId($f, [ref]$p) | Out-Null
    if ($f -eq $h -or $p -ne $win.Current.ProcessId) { "  -- $nombre : no se abrio"; return }
    Foto $nombre $f
    [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1
}
function Foto([string]$nombre, [IntPtr]$v = $h) {
    Start-Sleep -Milliseconds 900
    $r = New-Object V+R
    [V]::GetWindowRect($v, [ref]$r) | Out-Null
    $img = New-Object System.Drawing.Bitmap ($r.Ri - $r.L), ($r.B - $r.T)
    $g = [System.Drawing.Graphics]::FromImage($img)
    $g.CopyFromScreen($r.L, $r.T, 0, 0, $img.Size)
    $g.Dispose()
    $script:n++
    $archivo = Join-Path $dir ('{0:D2}-{1}' -f $script:n, $nombre)
    $img.Save("$archivo.png"); $img.Dispose()
    try { Medidas $v $r "$archivo.json" } catch { "  (sin medidas en $nombre)" }
    "  ok $nombre"
}
function Buscar([string]$id, [string]$nombre) {
    $win.FindAll('Descendants', $todo) | Where-Object {
        ($id -and $_.Current.AutomationId -eq $id) -or ($nombre -and $_.Current.Name -match $nombre)
    } | Select-Object -First 1
}
function Patron($e, $tipo) { $p = $null; if ($e.TryGetCurrentPattern($tipo::Pattern, [ref]$p)) { $p } }
function Tecla([string]$t) { if (Frente) { [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds 400 } }

# Accion: menu = abre y cierra con Esc; pagina = selecciona; alternar = pulsa, captura y vuelve a pulsar
function Paso([string]$nombre, [string]$accion, [string]$id, [string]$texto) {
    $e = Buscar $id $texto
    if (-not $e) { "  -- $nombre : no encontrado"; return }
    try {
        switch ($accion) {
            'pagina' { (Patron $e ([System.Windows.Automation.SelectionItemPattern])).Select(); Foto $nombre }
            'menu' {
                $x = Patron $e ([System.Windows.Automation.ExpandCollapsePattern])
                if ($x) { $x.Expand() } else { (Patron $e ([System.Windows.Automation.InvokePattern])).Invoke() }
                Foto $nombre; Tecla '{ESC}'
            }
            'alternar' {
                (Patron $e ([System.Windows.Automation.InvokePattern])).Invoke(); Foto $nombre
                $e2 = Buscar $id $texto; if ($e2) { (Patron $e2 ([System.Windows.Automation.InvokePattern])).Invoke() }
            }
        }
    } catch { "  -- $nombre : $($_.Exception.Message)" }
}

function Sub([string]$nombre, [string]$id, [string]$texto, [string]$hijo) {
    $e = Buscar $id $texto
    if (-not $e) { "  -- $nombre : no encontrado"; return }
    try {
        $x = Patron $e ([System.Windows.Automation.ExpandCollapsePattern]); $x.Expand(); Start-Sleep -Milliseconds 800
        $m = Buscar '' $hijo
        if (-not $m) { "  -- $nombre : sin submenu"; Tecla '{ESC}'; return }
        $y = Patron $m ([System.Windows.Automation.ExpandCollapsePattern])
        if ($y) { $y.Expand() } else { (Patron $m ([System.Windows.Automation.InvokePattern])).Invoke() }
        Foto $nombre; Tecla '{ESC}'; Tecla '{ESC}'
    } catch { "  -- $nombre : $($_.Exception.Message)" }
}

$script:n = if ($App -match '-menu') { 60 } elseif ($App -match 'editor|extra') { 50 } else { 0 }
# El Administrador se lleva al monitor principal antes de maximizar (quien lo llama restaura su sitio)
if ($App -eq 'administrador') { [V]::ShowWindow($h, 9) | Out-Null; [V]::SetWindowPos($h, [IntPtr]::Zero, 100, 60, 1400, 900, 0x40) | Out-Null }
[V]::ShowWindow($h, 3) | Out-Null
[V]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x43) | Out-Null   # siempre encima mientras captura
Start-Sleep 1
if (-not (Frente)) { "aviso: la ventana no tomo el foco" }
try {
    if ($App -notmatch 'editor|extra|-menu') { Foto 'inicial' }
    switch ($App) {
        'explorador' {
            Paso 'menu-nuevo' menu '' '^Nuevo$'
            Paso 'menu-ordenar' menu 'SortAndGroupButton' ''
            Paso 'menu-ver' menu '' '^Ver$'
            Paso 'menu-mas' menu 'MoreButton' ''
            Paso 'columna-nombre' menu 'System.ItemNameDisplay' ''
            Paso 'panel-detalles' alternar 'DetailsPaneToggleButton' ''
            $i = Buscar '' '^foto(\.jpg)?$'
            if ($i) {
                (Patron $i ([System.Windows.Automation.SelectionItemPattern])).Select(); $i.SetFocus(); Foto 'archivo-seleccionado'
                Tecla '+{F10}'; Foto 'menu-contextual-archivo'; Tecla '{ESC}'
            }
            $c = Buscar '' '^carpeta$'
            if ($c) { (Patron $c ([System.Windows.Automation.SelectionItemPattern])).Select(); $c.SetFocus(); Tecla '+{F10}'; Foto 'menu-contextual-carpeta'; Tecla '{ESC}' }
            Sub 'sub-ordenar-mas' 'SortAndGroupButton' '' '^M.s$'
            Sub 'sub-agrupar' 'SortAndGroupButton' '' '^Agrupar por'
            Sub 'sub-ver-mostrar' '' '^Ver$' '^Mostrar$'
            $v = (New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.HWND -eq $h.ToInt64() } | Select-Object -First 1
            if ($v) {
                foreach ($s in @(@('pagina-inicio', '::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}'), @('pagina-galeria', '::{e88865ea-0e1c-4e20-9aa6-edcd0212c87c}'), @('pagina-este-equipo', '::{20D04FE0-3AEA-1069-A2D8-08002B30309D}'))) {
                    $v.Navigate("shell:$($s[1])"); Start-Sleep 3; Foto $s[0]
                }
                $v.Navigate((Join-Path $PSScriptRoot 'muestras')); Start-Sleep 2
            }
        }
        'fotos' {
            Paso 'informacion' alternar 'InfoPaneButton' ''
            Paso 'tira-pelicula' alternar 'ToggleFilmstripButton' ''
            Paso 'menu-zoom' menu 'ZoomComboBox' ''
            Paso 'menu-mas' menu 'MoreButton' ''
            Paso 'menu-abrir-con' menu 'OpenInButton' ''
            $m = Buscar 'MoreButton' ''
            if ($m) {
                (Patron $m ([System.Windows.Automation.InvokePattern])).Invoke(); Start-Sleep 1
                $aj = Buscar '' '^Configuraci.n$'
                if ($aj) { (Patron $aj ([System.Windows.Automation.InvokePattern])).Invoke(); Start-Sleep 2; Foto 'configuracion'; $b = Buscar '' '^(Atr.s|Volver|Back)'; if ($b) { (Patron $b ([System.Windows.Automation.InvokePattern])).Invoke() }; Start-Sleep 2 }
            }
            $e = Buscar 'EditButton' ''
            if (-not $e) { '  -- editar : no encontrado' } else {
                (Patron $e ([System.Windows.Automation.InvokePattern])).Invoke(); Start-Sleep 4; Foto 'editar'
                '  controles del editor: ' + (($win.FindAll('Descendants', $todo) | Where-Object { $_.Current.ControlType.ProgrammaticName -match 'Button|TabItem|ListItem' -and -not $_.Current.IsOffscreen } | ForEach-Object { "$($_.Current.Name) [$($_.Current.AutomationId)]" }) -join '; ')
            }
        }
        'editor' {
            foreach ($t in 'Enhance', 'Repair', 'Stylize') { $b = Buscar "EditorTool$t" ''; if ($b) { Pulsar $b; Start-Sleep 3; Foto "editar-$t" } else { "  -- $t : no encontrado" } }
        }
        'administrador' {
            # Solo navega, abre menus (clic derecho + Esc) y fotografia. Nunca Enter, Supr ni botones de accion.
            function Todos { $win.FindAll('Descendants', $todo) }
            function EsTipo($e, [string]$t) { $e.Current.ControlType.ProgrammaticName -eq "ControlType.$t" }
            function EsMio([int]$x, [int]$y) {
                $pt = New-Object V+P; $pt.X = $x; $pt.Y = $y; $id = [uint32]0
                [V]::GetWindowThreadProcessId([V]::GetAncestor([V]::WindowFromPoint($pt), 2), [ref]$id) | Out-Null
                $id -eq $win.Current.ProcessId
            }
            function Raton([int]$dx, [int]$dy, [bool]$derecho) {
                $r = New-Object V+R; [V]::GetWindowRect($h, [ref]$r) | Out-Null
                $x = $r.L + $dx; $y = $r.T + $dy
                if (-not (Frente) -or -not (EsMio $x $y)) { return $false }
                [V]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300
                $baja, $sube = if ($derecho) { 8, 16 } else { 2, 4 }
                [V]::mouse_event($baja, 0, 0, 0, [IntPtr]::Zero); [V]::mouse_event($sube, 0, 0, 0, [IntPtr]::Zero)
                Start-Sleep 1
                $true
            }
            function MenuEn([int]$dx, [int]$dy, [string]$nombre) {
                if (Raton $dx $dy $true) { Foto $nombre; Tecla '{ESC}' } else { "  -- $nombre : la ventana no esta delante" }
            }
            function Nav([string]$rx) {
                $c = @(Todos | Where-Object { $_.Current.Name -match $rx })
                $e = $c | Where-Object { EsTipo $_ 'ListItem' } | Select-Object -First 1
                if (-not $e) { $e = $c | Where-Object { (Patron $_ ([System.Windows.Automation.SelectionItemPattern])) -or (Patron $_ ([System.Windows.Automation.InvokePattern])) } | Select-Object -First 1 }
                $e
            }
            function Boton([string]$rx) { Todos | Where-Object { (EsTipo $_ 'Button') -and ($_.Current.Name -match $rx -or $_.Current.AutomationId -match $rx) } | Select-Object -First 1 }

            $lado = Boton 'TogglePaneButton|navegaci.n'
            if ($lado) { Pulsar $lado; Start-Sleep 1; Foto 'barra-lateral-alternada'; $lado = Boton 'TogglePaneButton|navegaci.n'; if ($lado) { Pulsar $lado; Start-Sleep 1 } }

            # archivo, texto en la barra lateral, altura de la primera fila (clic derecho)
            $paginas = @(
                @('procesos', '^Procesos$', 204), @('rendimiento', '^Rendimiento$', 0), @('historial', '^Historial de aplicaciones$', 206),
                @('arranque', '^Aplicaciones de arranque$', 197), @('usuarios', '^Usuarios$', 166), @('detalles', '^Detalles$', 141),
                @('servicios', '^Servicios$', 141), @('configuracion', '^Configuraci.n$', 0))
            foreach ($pg in $paginas) {
                $nom = $pg[0]
                try {
                    $e = Nav $pg[1]
                    if (-not $e) { "  -- $nom : no encontrado"; continue }
                    Pulsar $e; Start-Sleep 2; Foto $nom
                    $mas = Boton '(?i)^(ver m.s|m.s opciones|m.s|more.*)$|MoreButton'
                    if ($mas) { Pulsar $mas; Start-Sleep 1; Foto "$nom-mas"; Tecla '{ESC}' } else { "  -- $nom-mas : no encontrado" }
                    if ($pg[2] -gt 0) { MenuEn 308 $pg[2] "$nom-clic-derecho" }

                    if ($nom -eq 'procesos') {
                        MenuEn 308 140 'procesos-columnas'
                        $g = Todos | Where-Object { $_.Current.Name -match 'Chrome|Terminal|WhatsApp' -and (Patron $_ ([System.Windows.Automation.ExpandCollapsePattern])) } | Select-Object -First 1
                        if ($g) { $x = Patron $g ([System.Windows.Automation.ExpandCollapsePattern]); $x.Expand(); Start-Sleep 1; Foto 'procesos-grupo-abierto'; $x.Collapse() } else { '  -- grupo : no encontrado' }
                        $ej = Boton '^Ejecutar nueva tarea$'
                        if ($ej) { Pulsar $ej; Dialogo 'ejecutar-nueva-tarea' } else { '  -- ejecutar : no encontrado' }
                    }
                    if ($nom -eq 'rendimiento') {
                        $rx = '^(CPU|Memoria|Disco \d|Wi-?Fi|Ethernet|Bluetooth|GPU \d|NPU \d)'
                        $items = @(Todos | Where-Object { (EsTipo $_ 'ListItem') -and $_.Current.Name -match $rx } | ForEach-Object { [regex]::Match($_.Current.Name, $rx).Value } | Select-Object -Unique)
                        "  graficos: $($items -join ', ')"
                        foreach ($it in $items) {
                            $el = Todos | Where-Object { (EsTipo $_ 'ListItem') -and $_.Current.Name.StartsWith($it) } | Select-Object -First 1
                            if ($el) { Pulsar $el; Start-Sleep 2; Foto ('rendimiento-' + ($it -replace '\W').ToLower()) }
                        }
                        # Si la lista no se deja leer, se elige cada grafico con el raton (solo cambia la vista)
                        if (-not $items) { $k = 0; foreach ($y in 140, 200, 263, 329, 395, 461, 527, 593, 659) { $k++; if (Raton 290 $y $false) { Foto "rendimiento-grafico$k" } } }
                        if (Raton 290 140 $false) { MenuEn 1100 450 'rendimiento-cpu-clic-derecho' }
                    }
                    if ($nom -eq 'configuracion') {
                        $s = Todos | Where-Object { $p = Patron $_ ([System.Windows.Automation.ScrollPattern]); $p -and $p.Current.VerticallyScrollable } | Select-Object -First 1
                        if ($s) { $p = Patron $s ([System.Windows.Automation.ScrollPattern]); $p.SetScrollPercent(-1, 100); Start-Sleep 1; Foto 'configuracion-abajo'; $p.SetScrollPercent(-1, 0); Start-Sleep 1 }
                        $k = 0
                        foreach ($cb in @(Todos | Where-Object { (EsTipo $_ 'ComboBox') -and -not $_.Current.IsOffscreen })) {
                            $x = Patron $cb ([System.Windows.Automation.ExpandCollapsePattern])
                            if ($x) { $k++; $x.Expand(); Start-Sleep 1; Foto "configuracion-lista$k"; $x.Collapse(); Start-Sleep 1 }
                        }
                    }
                } catch { "  -- $nom : $($_.Exception.Message)" }
            }
        }
        'explorador-menu' {
            # Ventana limpia: menu de archivo ya cargado y su version clasica
            function Clasico {
                $nodo = $A::FocusedElement
                for ($k = 0; $k -lt 4 -and $nodo -and -not [System.Windows.Automation.Automation]::Compare($nodo, $A::RootElement); $k++) {
                    $op = $nodo.FindAll('Descendants', $todo) | Where-Object { $_.Current.Name -match '^Mostrar .*opciones' } | Select-Object -First 1
                    if ($op) { return $op }
                    $nodo = [System.Windows.Automation.TreeWalker]::ControlViewWalker.GetParent($nodo)
                }
            }
            $i = Buscar '' '^foto(\.jpg)?$'
            (Patron $i ([System.Windows.Automation.SelectionItemPattern])).Select(); $i.SetFocus()
            Tecla '+{F10}'; Start-Sleep 6
            Foto 'menu-contextual-completo'
            $op = Clasico
            if ($op) { Pulsar $op; Start-Sleep 3; Foto 'menu-clasico'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}') }
            else { "  -- menu clasico : no encontrado (foco: $($A::FocusedElement.Current.Name))"; Tecla '{ESC}' }
        }
        'explorador-extra' {
            # Menu del fondo: nada seleccionado
            foreach ($el in $win.FindAll('Descendants', $todo)) {
                $s = Patron $el ([System.Windows.Automation.SelectionItemPattern])
                if ($s -and $el.Current.ControlType -eq [System.Windows.Automation.ControlType]::ListItem -and $s.Current.IsSelected) { $s.RemoveFromSelection() }
            }
            # La lista no admite foco: se enfoca un archivo y se le quita la seleccion
            $n1 = Buscar '' '^nota(\.txt)?$'
            if ($n1) {
                try {
                    $n1.SetFocus(); (Patron $n1 ([System.Windows.Automation.SelectionItemPattern])).RemoveFromSelection()
                    Tecla '+{F10}'; Start-Sleep 3; Foto 'menu-contextual-fondo'; Tecla '{ESC}'
                } catch { "  -- fondo : $($_.Exception.Message)" }
            }
            $i = Buscar '' '^foto(\.jpg)?$'
            if ($i) {
                (Patron $i ([System.Windows.Automation.SelectionItemPattern])).Select(); $i.SetFocus()
                Tecla '+{F10}'; Start-Sleep 4; Foto 'menu-contextual-completo'
                # "Mostrar mas opciones" se busca subiendo desde el elemento con foco (el menu abierto)
                $nodo = $A::FocusedElement; $op = $null
                for ($k = 0; $k -lt 4 -and $nodo -and -not $op -and -not [System.Windows.Automation.Automation]::Compare($nodo, $A::RootElement); $k++) {
                    $op = $nodo.FindAll('Descendants', $todo) | Where-Object { $_.Current.Name -match '^Mostrar .*opciones' } | Select-Object -First 1
                    $nodo = [System.Windows.Automation.TreeWalker]::ControlViewWalker.GetParent($nodo)
                }
                if ($op) { Pulsar $op; Start-Sleep 2; Foto 'menu-clasico' } else { '  -- menu clasico : no encontrado' }
                Tecla '{ESC}'
                $i.SetFocus(); Tecla '%{ENTER}'; Dialogo 'propiedades'
            }
            $m = Buscar 'MoreButton' ''
            if ($m) { Pulsar $m; Start-Sleep 1; $o = Buscar '' '^Opciones$'; if ($o) { Pulsar $o; Dialogo 'opciones-de-carpeta' } else { '  -- opciones : no encontrado'; Tecla '{ESC}' } }
        }
        'reproductor-extra' {
            # Un minuto de silencio para ver la pantalla de reproduccion sin hacer ruido
            $wav = Join-Path $PSScriptRoot 'muestras\silencio.wav'
            $w = New-Object IO.BinaryWriter ([IO.File]::Create($wav))
            $bytes = 960000
            $w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $bytes)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt '))
            $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]8000); $w.Write([int]16000); $w.Write([int16]2); $w.Write([int16]16)
            $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$bytes); $w.Write((New-Object byte[] $bytes)); $w.Close()
            Start-Process -FilePath $wav; Start-Sleep 6; Foto 'reproduciendo'
            $m = Buscar 'OverFlowButton' ''
            if ($m) { Pulsar $m; Start-Sleep 1; $q = Buscar '' '^Ecualizador'; if ($q) { Pulsar $q; Start-Sleep 2; Foto 'ecualizador'; Tecla '{ESC}' } else { '  -- ecualizador : no encontrado'; Tecla '{ESC}' } }
            $mini = Buscar 'MTCMiniPlayerButton.EnterMiniPlayer' ''
            if ($mini) { Pulsar $mini; Start-Sleep 3; Foto 'minirreproductor'; $s = Buscar 'MTCMiniPlayerButton.ExitMiniPlayer' '^(Salir|Volver|Exit|Leave)'; if ($s) { Pulsar $s } else { '  -- aviso: sigue en modo mini, cerrar a mano' } }
        }
        'reproductor' {
            foreach ($p in @(@('inicio', 'homeNavigationViewItem'), @('musica', 'musicLibraryNavigationViewItem'),
                    @('videos', 'videoLibraryNavigationViewItem'), @('cola', 'openPlayQueueNavigationViewItem'),
                    @('listas', 'playlistsNavigationViewItem'), @('configuracion', 'SettingsItem'))) {
                Paso $p[0] pagina $p[1] ''
            }
            Paso 'inicio-de-nuevo' pagina 'homeNavigationViewItem' ''
            Paso 'menu-abrir' menu 'SecondaryButton' ''
            Paso 'menu-volumen' menu 'VolumeMuteButton' ''
            Paso 'menu-mas' menu 'OverFlowButton' ''
        }
    }
} finally {
    [V]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x13) | Out-Null
}
