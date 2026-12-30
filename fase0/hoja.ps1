# Hoja de miniaturas de una carpeta de capturas, para revisarlas de un vistazo.
param([Parameter(Mandatory)][string]$Carpeta, [Parameter(Mandatory)][string]$Salida)
Add-Type -AssemblyName System.Drawing
$f = @(Get-ChildItem $Carpeta -Filter *.png | Sort-Object Name)
$an = 600; $al = 400; $col = 3
$img = New-Object System.Drawing.Bitmap ($an * $col), ([int][math]::Ceiling($f.Count / $col) * $al)
$g = [System.Drawing.Graphics]::FromImage($img)
$g.Clear([System.Drawing.Color]::DimGray)
$g.InterpolationMode = 'HighQualityBicubic'
$letra = New-Object System.Drawing.Font 'Segoe UI', 13
for ($i = 0; $i -lt $f.Count; $i++) {
    $x = ($i % $col) * $an; $y = [math]::Floor($i / $col) * $al
    $s = [System.Drawing.Image]::FromFile($f[$i].FullName)
    $k = [math]::Min(($an - 8) / $s.Width, ($al - 30) / $s.Height)
    $g.DrawImage($s, [int]($x + 4), [int]($y + 26), [int]($s.Width * $k), [int]($s.Height * $k))
    $g.DrawString($f[$i].BaseName, $letra, [System.Drawing.Brushes]::White, [float]($x + 4), [float]($y + 2))
    $s.Dispose()
}
$g.Dispose(); $img.Save($Salida); $img.Dispose()
