# Lista las ventanas de las apps y sus controles navegables (UI Automation). No pulsa nada.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$todo = [System.Windows.Automation.Condition]::TrueCondition
foreach ($w in $A::RootElement.FindAll('Children', $todo)) {
    $n = $w.Current.Name
    if ($n -notmatch 'muestras|Fotos|Photos|Reproductor|foto\.jpg|Administrador de tareas') { continue }
    $proc = (Get-Process -Id $w.Current.ProcessId).Name
    "=== '$n'  proceso=$proc  hwnd=$($w.Current.NativeWindowHandle)  clase=$($w.Current.ClassName)"
    $w.FindAll('Descendants', $todo) | ForEach-Object {
        $c = $_.Current
        $tipo = $c.ControlType.ProgrammaticName -replace 'ControlType\.'
        if ($tipo -in 'Button', 'SplitButton', 'MenuItem', 'TabItem', 'ListItem', 'TreeItem', 'ComboBox' -and $c.Name -and -not $c.IsOffscreen) {
            $pat = ($_.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName -replace 'PatternIdentifiers\.Pattern' }) -join ','
            "  $tipo | $($c.Name) | $($c.AutomationId) | $pat"
        }
    } | Select-Object -First 60
}
