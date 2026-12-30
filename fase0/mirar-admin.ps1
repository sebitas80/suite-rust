# Comprueba si el Administrador de tareas abierto es manejable y lista sus controles. No pulsa nada.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$todo = [System.Windows.Automation.Condition]::TrueCondition
$p = Get-Process Taskmgr
try { $null = $p.Handle; "acceso al proceso: si (sin elevar)" } catch { "acceso al proceso: no (elevado)" }
$els = $A::FromHandle($p.MainWindowHandle).FindAll('Descendants', $todo)
"controles: $($els.Count)"
$els | ForEach-Object {
    $c = $_.Current
    $tipo = $c.ControlType.ProgrammaticName -replace 'ControlType\.'
    if ($tipo -in 'Button', 'SplitButton', 'MenuItem', 'TabItem', 'ListItem', 'TreeItem', 'DataItem', 'HeaderItem', 'Edit', 'Pane', 'List', 'Table', 'DataGrid', 'Tree' -and ($c.Name -or $c.AutomationId)) {
        "  $tipo | $($c.Name) | $($c.AutomationId) | $($c.ClassName) | off=$($c.IsOffscreen)"
    }
} | Select-Object -First 70
