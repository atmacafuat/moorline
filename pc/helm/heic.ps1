# Wake önizlemesi: HEIC/HEIF -> JPEG (Windows WIC; HEIF + HEVC uzantıları gerekir). Pencere açmaz. Argüman: kaynak, hedef, en uzun kenar (0 = özgün).
param($g, $c, $en)
Add-Type -AssemblyName PresentationCore
$f = [IO.File]::OpenRead($g)
try {
  $d = [Windows.Media.Imaging.BitmapDecoder]::Create($f, [Windows.Media.Imaging.BitmapCreateOptions]::PreservePixelFormat, [Windows.Media.Imaging.BitmapCacheOption]::OnLoad)
  $kare = $d.Frames[0]
  $o = [Windows.Media.Imaging.BitmapSource]$kare
  if ($en -gt 0) { $k = [Math]::Min(1.0, $en / [Math]::Max($kare.PixelWidth, $kare.PixelHeight)); if ($k -lt 1) { $o = New-Object Windows.Media.Imaging.TransformedBitmap($kare, (New-Object Windows.Media.ScaleTransform($k, $k))) } }
  $e = New-Object Windows.Media.Imaging.JpegBitmapEncoder; $e.QualityLevel = 88
  $e.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($o))
  $y = [IO.File]::Create($c); try { $e.Save($y) } finally { $y.Close() }
  "$($kare.PixelWidth)x$($kare.PixelHeight)"
} finally { $f.Close() }
