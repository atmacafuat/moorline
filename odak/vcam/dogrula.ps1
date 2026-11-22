# Kayittan sonra (yonetici gerekmez): gercek "TelKam" kamerasindan kare alip piksellerini kontrol eder.
#   powershell -ExecutionPolicy Bypass -File C:\AI\Projeler\telefon-kamera\vcam\dogrula.ps1
# Beklenen: MF ve ffmpeg yolunda "desen ... uyum=100%" + "kareler farkli", yazici durunca "kart".
$bin = Join-Path $PSScriptRoot 'bin'
$out = Join-Path $env:TEMP 'telkam-dogrula'
$ffmpeg = 'C:\Users\ufuat\AppData\Local\Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0-full_build\bin\ffmpeg.exe'
$analiz = Join-Path $PSScriptRoot 'analiz.py'
New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item "$out\*" -ErrorAction SilentlyContinue

$cam = Start-Process "$bin\telkam-host.exe" -PassThru -WindowStyle Hidden
Start-Sleep 2
$writer = Start-Process "$bin\telkam-host.exe" -ArgumentList '--test', '--no-cam' -PassThru -WindowStyle Hidden
try {
    "== Media Foundation (vcam-test) =="
    & "$bin\vcam-test.exe" "$out\mf" 5
    python $analiz "$out\mf_1.y" "$out\mf_2.y"

    "== DirectShow (ffmpeg) =="
    & $ffmpeg -hide_banner -f dshow -list_devices true -i dummy 2>&1 | Select-String Odak
    & $ffmpeg -hide_banner -loglevel error -f dshow -video_size 1920x1080 -i 'video=Odak (Windows Virtual Camera)' -t 3 -pix_fmt gray -f rawvideo -y "$out\ff.y"
    python $analiz "$out\ff.y"

    "== Yazici durdu: kart beklenir =="
    Stop-Process $writer
    Start-Sleep 2
    & "$bin\vcam-test.exe" "$out\kart" 2
    python $analiz "$out\kart_1.y" "$out\kart_2.y"
}
finally {
    Stop-Process $writer, $cam -ErrorAction SilentlyContinue
}
