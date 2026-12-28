S=./bin/Release/net10.0-windows10.0.20348.0/Spike.exe; D="$1"
gpu(){ powershell.exe -NoProfile -Command "Start-Sleep 25; \$p=(Get-Process Spike|Select-Object -First 1).Id; Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory | Where-Object Name -like \"pid_\${p}_*\" | ForEach-Object { 'mémoire vidéo dédiée {0:F0} Mo, partagée {1:F0} Mo' -f (\$_.DedicatedUsage/1MB),(\$_.SharedUsage/1MB) }"; }
echo "== opaque"; gpu & $S perf "$D" 300 zone.png; wait
echo "== transparent (AllowsTransparency)"; gpu & $S perf "$D" 60 zone-t.png --layered; wait
