# Wake küçük resim: WIC, EXIF yönü, merkezden 160 px kare JPEG. Yalnız istek sırasında.
param($g, $c, $en)
Add-Type -AssemblyName PresentationCore
$f = [IO.File]::OpenRead($g)
try {
  $d = [Windows.Media.Imaging.BitmapDecoder]::Create($f, [Windows.Media.Imaging.BitmapCreateOptions]::PreservePixelFormat, [Windows.Media.Imaging.BitmapCacheOption]::OnLoad)
  $o = [Windows.Media.Imaging.BitmapSource]$d.Frames[0]
  $orientation = 1
  if ($en -ne 144) { try { $orientation = $d.Frames[0].Metadata.GetQuery('/app1/ifd/{ushort=274}') } catch {} }
  $t = New-Object Windows.Media.TransformGroup
  if ($orientation -in 2,4,5,7) { $t.Children.Add((New-Object Windows.Media.ScaleTransform(-1,1))) }
  $angle = switch ($orientation) { 3 {180} 4 {180} 5 {90} 6 {90} 7 {270} 8 {270} default {0} }
  if ($angle) { $t.Children.Add((New-Object Windows.Media.RotateTransform($angle))) }
  if ($t.Children.Count) { $o = New-Object Windows.Media.Imaging.TransformedBitmap($o,$t) }
  $k = if ($en -eq 144) { [Math]::Min(1.0,144.0/[Math]::Max($o.PixelWidth,$o.PixelHeight)) } else { 160.0 / [Math]::Min($o.PixelWidth,$o.PixelHeight) }
  $o = New-Object Windows.Media.Imaging.TransformedBitmap($o,(New-Object Windows.Media.ScaleTransform($k,$k)))
  if ($en -ne 144) {
    $rect = New-Object Windows.Int32Rect([int](($o.PixelWidth-160)/2),[int](($o.PixelHeight-160)/2),160,160)
    $o = New-Object Windows.Media.Imaging.CroppedBitmap($o,$rect)
  }
  $e = New-Object Windows.Media.Imaging.JpegBitmapEncoder; $e.QualityLevel = if ($en -eq 144) {78} else {82}
  $e.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($o))
  $y = [IO.File]::Create($c); try { $e.Save($y) } finally { $y.Close() }
} finally { $f.Close() }
