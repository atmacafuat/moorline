@echo off
rem Moorline: Goz + Kumanda + Ikinci ekran + Kamera tek pencerede. Pencere kapaninca her sey durur (alt surecler tek iste).
rem Store Python 3.13: olcum 2026-11-12, alt sureclerin %%APPDATA%% yazimi gercek klasore gidiyor (HELM-PLAN B1 raporu).
start "" "%LOCALAPPDATA%\Microsoft\WindowsApps\PythonSoftwareFoundation.Python.3.13_qbz5n2kfra8p0\pythonw.exe" "%~dp0helm.py"
