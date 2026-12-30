# Abre el Administrador de tareas SIN elevacion, para poder leer sus controles. Se niega si ya hay uno abierto.
if (Get-Process Taskmgr -ErrorAction SilentlyContinue) { "ya hay un Taskmgr abierto"; exit 1 }
$env:__COMPAT_LAYER = 'RunAsInvoker'
Start-Process "$env:windir\System32\Taskmgr.exe"
Remove-Item env:__COMPAT_LAYER
Start-Sleep -Seconds 7
"pid: $((Get-Process Taskmgr -ErrorAction SilentlyContinue).Id)"
