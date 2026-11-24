param([Parameter(Mandatory=$true)][int]$MoorlinePid, [int]$Saniye=60)
$ErrorActionPreference='Stop'
# Yalnız verilen PID okunur: uygulama başlatmaz, kullanıcı verisine yazmaz.
$ilk=Get-Process -Id $MoorlinePid
if($ilk.ProcessName -ne 'Moorline'){throw 'PID Moorline.exe olmalı'}
$cpu=$ilk.TotalProcessorTime.TotalMilliseconds
$baslangic=$ilk.StartTime
$saat=[Diagnostics.Stopwatch]::StartNew()
for($i=0;$i -lt $Saniye;$i++){Start-Sleep -Seconds 1}
$son=Get-Process -Id $MoorlinePid
if($son.StartTime -ne $baslangic){throw 'PID değişti'}
[ordered]@{
  pid=$MoorlinePid; saniye=$saat.Elapsed.TotalSeconds
  private_bytes=$son.PrivateMemorySize64; working_set=$son.WorkingSet64
  cpu_artis_ms=($son.TotalProcessorTime.TotalMilliseconds-$cpu)
  thread_sayisi=$son.Threads.Count
  hedef_private_30mb=($son.PrivateMemorySize64 -lt 30MB)
} | ConvertTo-Json
