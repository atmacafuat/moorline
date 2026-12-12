# Tepsi paneli (pc/helm/tepsi.html) başsız görüntü kabulü: sahte köprüyle 1x ve 2x ölçekte PNG, pencere açılmaz.
#   powershell -NoProfile -File pc/tests/tepsi_ekran_dene.ps1 [çıktı klasörü]
# Chromium/Edge --headless kullanılır (Playwright gerekmez); PNG boyutu ölçekle eşleşmeli.
param([string]$Cikti = (Join-Path $env:TEMP 'moorline-tepsi-ekran'))
$ErrorActionPreference = 'Stop'
$helm = (Resolve-Path (Join-Path $PSScriptRoot '..\helm')).Path
$tarayici = @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe",
  "$env:ProgramFiles\Google\Chrome\Application\chrome.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $tarayici) { Write-Output 'ATLANDI: Edge/Chrome yok'; exit 0 }
New-Item -ItemType Directory -Force $Cikti | Out-Null
$taban = ([Uri]"$helm\").AbsoluteUri
$sahte = @'
<style>html{width:320px;height:236px}</style>
<script>
window.pywebview = { api: {
  durum: async () => ({ var: true, ad: 'iPhone 17 Pro', pil: 82, sarj: true, cevrim: true, simdi: 1000,
    son: { yon: 'gelen', ad: 'IMG_4821.HEIC', boy: 3481000, durum: 'tamam', zaman: 820 } }),
  gonder: async () => 1, ekran: async () => 1, kilitle: async () => 1, ac: async () => true, kapat: async () => true } };
addEventListener('DOMContentLoaded', () => dispatchEvent(new Event('pywebviewready')));
</script>
'@
$html = [IO.File]::ReadAllText("$helm\tepsi.html") -replace '<head>', "<head><base href=`"$taban`">$sahte"
$sayfa = Join-Path $Cikti 'tepsi-sahte.html'
[IO.File]::WriteAllText($sayfa, $html, [Text.UTF8Encoding]::new($false))
$profil = Join-Path $Cikti 'profil'
$kalan = 0
foreach ($s in 1, 2) {
  $png = Join-Path $Cikti "tepsi-${s}x.png"
  Remove-Item $png -ErrorAction SilentlyContinue
  $p = Start-Process $tarayici -ArgumentList @('--headless=new', '--disable-gpu', '--hide-scrollbars', "--user-data-dir=$profil",
    '--allow-file-access-from-files', '--virtual-time-budget=1500', "--force-device-scale-factor=$s", '--window-size=320,236',
    "--screenshot=$png", ([Uri]$sayfa).AbsoluteUri) -PassThru -WindowStyle Hidden -Wait
  $b = if (Test-Path $png) { [IO.File]::ReadAllBytes($png) } else { @() }
  $g = if ($b.Length -gt 24) { ([int]$b[16] -shl 24) -bor ([int]$b[17] -shl 16) -bor ([int]$b[18] -shl 8) -bor $b[19] } else { 0 }
  $y = if ($b.Length -gt 24) { ([int]$b[20] -shl 24) -bor ([int]$b[21] -shl 16) -bor ([int]$b[22] -shl 8) -bor $b[23] } else { 0 }
  $ok = $g -eq 320 * $s -and $y -eq 236 * $s
  if (-not $ok) { $kalan++ }
  Write-Output ("{0} {1}x  {2}x{3}  {4}" -f ($(if ($ok) { 'GECTI' } else { 'KALDI' })), $s, $g, $y, $png)
}
exit $kalan
