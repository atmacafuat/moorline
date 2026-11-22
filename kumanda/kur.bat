@echo off
rem Kumanda: oturum açılışında başlat + güvenlik duvarı kuralı (Evet'e bas), sonra çekirdeği şimdi başlat.
"%~dp0pc\target\release\kumanda.exe" --kur
start "" "%~dp0pc\target\release\kumanda.exe"
