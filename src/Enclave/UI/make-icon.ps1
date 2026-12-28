# Fabrique enclave.ico à partir de assets\logo.svg (16, 24) et assets\app-icon.svg (32, 48, 256). À relancer si le logo change.
# ponytail: la tuile est redessinée sans sa grille ni ses reflets, invisibles à ces tailles.
Add-Type -AssemblyName PresentationCore, WindowsBase
$mark = [Windows.Media.Geometry]::Parse(([regex]::Match((Get-Content "$PSScriptRoot\..\..\..\assets\logo.svg" -Raw), '<path d="([^"]+)"')).Groups[1].Value)
function C($h) { [Windows.Media.ColorConverter]::ConvertFromString($h) }
function G($a, $b, $angle) { New-Object Windows.Media.LinearGradientBrush (C $a), (C $b), $angle }
function New-Rect($x, $y, $w, $h) { New-Object Windows.Rect $x, $y, $w, $h }
$images = foreach ($s in 16, 24, 32, 48, 256) {
  $v = New-Object Windows.Media.DrawingVisual; $d = $v.RenderOpen(); $k = $s / 256
  if ($s -ge 32) {
    $d.PushTransform((New-Object Windows.Media.ScaleTransform $k, $k)); $d.DrawRoundedRectangle((G '#1B2030' '#0E1118' 90), $null, (New-Rect 12 12 232 232), 52, 52); $d.Pop()
    $d.PushTransform((New-Object Windows.Media.MatrixTransform (2.625 * $k), 0, 0, (2.625 * $k), (44 * $k), (44 * $k))); $c = '#4F46E5', '#6366F1', '#818CF8', '#A5B4FC', '#C7D2FE', '#EEF2FF'
  } else { $d.PushTransform((New-Object Windows.Media.ScaleTransform ($s / 64), ($s / 64))); $c = '#4338CA', '#5B52F0', '#6366F1', '#818CF8', '#A5B4FC', '#C7D2FE' }
  $d.DrawGeometry((G $c[0] $c[1] 45), $null, $mark); $d.DrawRoundedRectangle((G $c[2] $c[3] 45), $null, (New-Rect 25 27 16 10), 3, 3); $d.DrawRoundedRectangle((G $c[4] $c[5] 45), $null, (New-Rect 46 27 10 10), 3, 3); $d.Pop(); $d.Close()
  $t = New-Object Windows.Media.Imaging.RenderTargetBitmap $s, $s, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32); $t.Render($v)
  $e = New-Object Windows.Media.Imaging.PngBitmapEncoder; $e.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($t)); $m = New-Object IO.MemoryStream; $e.Save($m); , @($s, $m.ToArray())
}
$w = New-Object IO.BinaryWriter ([IO.File]::Create("$PSScriptRoot\enclave.ico")); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$images.Count); $at = 6 + 16 * $images.Count
foreach ($i in $images) { $b = [byte]($i[0] % 256); $w.Write($b); $w.Write($b); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$i[1].Length); $w.Write([uint32]$at); $at += $i[1].Length }
foreach ($i in $images) { $w.Write([byte[]]$i[1]) }; $w.Close()
