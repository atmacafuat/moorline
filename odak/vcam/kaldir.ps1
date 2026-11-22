# TelKam sanal kamera kaydini siler. YONETICI PowerShell'de:
#   powershell -ExecutionPolicy Bypass -File C:\AI\Projeler\telefon-kamera\vcam\kaldir.ps1
#Requires -RunAsAdministrator
$ErrorActionPreference = 'Stop'
$bin = Join-Path $PSScriptRoot 'bin'
Get-Process telkam-host -ErrorAction SilentlyContinue | Stop-Process
$p = Start-Process regsvr32.exe -ArgumentList '/u', '/s', "`"$(Join-Path $bin 'TelKamVCam.dll')`"" -Wait -PassThru
icacls $bin /remove '*S-1-5-19' | Out-Null
"TelKam kaydi silindi (regsvr32 $($p.ExitCode))"
