@echo off
rem Kumanda: oturum açılışında başlat + güvenlik duvarı kuralı (Evet'e bas), sonra çekirdeği şimdi başlat.
"%~dp0uygulama\kumanda.exe" --kur
start "" "%~dp0uygulama\kumanda.exe"
