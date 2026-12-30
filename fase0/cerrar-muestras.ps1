# Cierra solo las ventanas abiertas para las capturas (las que muestran los archivos de muestra).
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$todo = [System.Windows.Automation.Condition]::TrueCondition

(New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.LocationName -eq 'muestras' } | ForEach-Object { $_.Quit(); 'cerrado: explorador (muestras)' }

foreach ($w in $A::RootElement.FindAll('Children', $todo)) {
    $n = $w.Current.Name
    $proc = (Get-Process -Id $w.Current.ProcessId).Name
    $mia = ($proc -eq 'Photos' -and $n -eq 'foto.jpg') -or ($proc -eq 'ApplicationFrameHost' -and $n -eq 'Reproductor multimedia')
    if (-not $mia) { continue }
    $p = $null
    if ($w.TryGetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern, [ref]$p)) { $p.Close(); "cerrado: $n" }
}
Start-Sleep 3
Get-Process Photos, Microsoft.Media.Player -ErrorAction SilentlyContinue | Select-Object Name, Id, StartTime, MainWindowTitle | Format-Table -AutoSize | Out-String -Width 160
