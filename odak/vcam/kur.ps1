# TelKam sanal kamera DLL'ini kaydeder. Bir kez, YONETICI PowerShell'de:
#   powershell -ExecutionPolicy Bypass -File C:\AI\Projeler\telefon-kamera\vcam\kur.ps1
# Kayit DLL'in bin\ icindeki yerini gosterir; build.bat sonrasi tekrar gerekmez.
#Requires -RunAsAdministrator
$ErrorActionPreference = 'Stop'
$bin = Join-Path $PSScriptRoot 'bin'
$dll = Join-Path $bin 'TelKamVCam.dll'
if (-not (Test-Path $dll)) { throw "Once build.bat calistirin: $dll yok" }
# Frame Server (LocalService) DLL'i okuyabilsin
icacls $bin /grant '*S-1-5-19:(OI)(CI)RX' | Out-Null
$p = Start-Process regsvr32.exe -ArgumentList '/s', "`"$dll`"" -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "regsvr32 hata kodu $($p.ExitCode)" }
"TelKam kaydedildi: $dll"
