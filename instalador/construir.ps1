# Arma el instalador: compila las apps, prepara su entorno de Python y lo empaqueta todo en un .exe.
# Uso: powershell -ExecutionPolicy Bypass -File instalador\construir.ps1  ->  instalador\dist\SuiteRust-Instalador.exe
$aqui = $PSScriptRoot
$raiz = Split-Path $aqui
$piezas = 'tareas', 'fotos', 'reproductor', 'explorador', 'bloc', 'calculadora', 'recortes', 'paint', 'configuracion'
$programas = $piezas + 'lanzador'

function Comprobar($paso) { if ($LASTEXITCODE) { throw "Falló: $paso" } }

# Sin esto, los mensajes de error de Rust guardan rutas con el nombre de usuario de quien compila.
$antes = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$raiz=suite-rust" -join [char]0x1f
Push-Location $raiz
cargo build --release
Pop-Location
$env:CARGO_ENCODED_RUSTFLAGS = $antes
Comprobar 'compilar las apps'

$python = Join-Path $aqui '.venv\Scripts\python.exe'
if (-not (Test-Path $python)) { python -m venv (Join-Path $aqui '.venv'); Comprobar 'crear el entorno de Python' }
& $python -m pip install --quiet --disable-pip-version-check pywebview==6.2.1 pyinstaller
Comprobar 'instalar las dependencias'

# Huellas de lo que va adentro: al copiar a Archivos de programa se comprueba que llegó lo mismo.
$release = Join-Path $raiz 'target\release'
$sumas = $programas | ForEach-Object { "    '$_.exe': '$((Get-FileHash (Join-Path $release "$_.exe") -ErrorAction Stop).Hash.ToLower())'," }
Set-Content (Join-Path $aqui 'sumas.py') -Encoding ascii -Value (@('# Generado por construir.ps1.', 'SUMAS = {') + $sumas + '}')

$datos = @()
foreach ($p in $programas) { $datos += '--add-data', "$(Join-Path $release "$p.exe");apps" }
foreach ($p in $piezas) { $datos += '--add-data', "$(Join-Path $raiz "$p\app.ico");iconos\$p" }
foreach ($f in 'ui.html', 'comparativa.json') { $datos += '--add-data', "$(Join-Path $aqui $f);." }

$trabajo = Join-Path $aqui 'build'
& $python -m PyInstaller --noconfirm --clean --log-level WARN --onefile --windowed --name SuiteRust-Instalador `
    --icon (Join-Path $aqui 'app.ico') --distpath (Join-Path $aqui 'dist') --workpath $trabajo --specpath $trabajo `
    @datos (Join-Path $aqui 'instalador.py')
Comprobar 'empaquetar'
$exe = Get-Item (Join-Path $aqui 'dist\SuiteRust-Instalador.exe')
"$($exe.FullName): $([math]::Round($exe.Length / 1MB, 1)) MB"
