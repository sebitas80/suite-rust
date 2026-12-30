# Memoria privada (la columna "Memoria" del Administrador de tareas) de un proceso y sus hijos.
param([Parameter(Mandatory)][int[]]$Id, [switch]$SinHijos) # -SinHijos: para explorer.exe, padre de casi todo

$all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name
$perf = @{}
Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Property IDProcess, WorkingSetPrivate |
    ForEach-Object { $perf[[int]$_.IDProcess] = [double]$_.WorkingSetPrivate }

foreach ($root in $Id) {
    $tree = @($root)
    for ($i = 0; -not $SinHijos -and $i -lt $tree.Count; $i++) {
        $tree += $all | Where-Object { $_.ParentProcessId -eq $tree[$i] -and $tree -notcontains [int]$_.ProcessId } |
            ForEach-Object { [int]$_.ProcessId }
    }
    $mb = ($tree | ForEach-Object { $perf[$_] } | Measure-Object -Sum).Sum / 1MB
    [pscustomobject]@{
        Proceso  = ($all | Where-Object ProcessId -eq $root).Name
        Id       = $root
        Hijos    = $tree.Count - 1
        MB       = [math]::Round($mb, 1)
    }
}
