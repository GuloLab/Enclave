@echo off
set DOTNET_ROOT=C:\dotnet
powershell -NoProfile -ExecutionPolicy Bypass -File C:\guest\limite.ps1 %1 > C:\out\console.txt 2>&1
echo fin > C:\out\fin.txt
