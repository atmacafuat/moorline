@echo off
rem x64 Release build -> bin\TelKamVCam.dll, bin\telkam-host.exe, bin\vcam-test.exe
setlocal
call "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
cd /d "%~dp0"
if not exist bin mkdir bin
if not exist obj mkdir obj
rem the Frame Server may still hold the old DLL: a loaded DLL can be renamed, not overwritten
del /q bin\TelKamVCam.old*.dll 2>nul
if exist bin\TelKamVCam.dll move /y bin\TelKamVCam.dll bin\TelKamVCam.old%RANDOM%.dll >nul
set CF=/nologo /O2 /MT /EHsc /W3 /std:c++17 /DUNICODE /D_UNICODE /Foobj\
cl %CF% /LD vcam.cpp /Febin\TelKamVCam.dll /link mfplat.lib mfuuid.lib advapi32.lib ole32.lib wtsapi32.lib || exit /b 1
cl %CF% host.cpp /Febin\telkam-host.exe /link mfplat.lib mfsensorgroup.lib ole32.lib || exit /b 1
cl %CF% vcam-test.cpp /Febin\vcam-test.exe /link mfplat.lib mf.lib mfreadwrite.lib mfuuid.lib ole32.lib || exit /b 1
del /q bin\*.exp bin\*.lib 2>nul
echo OK
