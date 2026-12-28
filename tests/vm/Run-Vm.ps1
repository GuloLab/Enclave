<# Exécute un script de test dans Windows Sandbox : invisible, muet, plafonné. Voir PROMPT-TESTS.md.
   Exemple : .\Run-Vm.ps1 -App ..\..\spike\bin\Release\net10.0-windows10.0.20348.0 -Guest guest\phase0.ps1 -Out C:\resultats #>
param([Parameter(Mandatory)]$App, [Parameter(Mandatory)]$Guest, [Parameter(Mandatory)]$Out, [int]$TimeoutS = 600, [int]$MaxCpu = 30, [int]$MemoryMB = 8192)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot\HiddenDesktop.ps1
$wsb = "$env:LOCALAPPDATA\Microsoft\WindowsApps\wsb.exe"; $App = (Resolve-Path $App).Path; $Guest = (Resolve-Path $Guest).Path
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path; Get-ChildItem $Out | Remove-Item -Recurse -Force
if ((& $wsb list | Out-String) -match '[0-9a-f]{8}-[0-9a-f-]{27}') { throw "Une Sandbox tourne déjà : je n'y touche pas." }
$ram = (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1MB; if ($MemoryMB -gt $ram * 0.3) { throw "Mémoire demandée au-dessus de 30 %." }
$logical = [Environment]::ProcessorCount; $before = @(Get-Process | Where-Object MainWindowHandle -ne 0 | ForEach-Object Id); $rdp = @(); $id = $null
function VmExec($as, $cmd) { $ErrorActionPreference = 'Continue'; & $wsb exec --id $id -r $as -c $cmd 2>&1 | Out-Null; $LASTEXITCODE }
try {
  $cfg = "<Configuration><Networking>Disable</Networking><VGpu>Disable</VGpu><AudioInput>Disable</AudioInput><VideoInput>Disable</VideoInput><PrinterRedirection>Disable</PrinterRedirection><ClipboardRedirection>Disable</ClipboardRedirection><MemoryInMB>$MemoryMB</MemoryInMB></Configuration>"
  $id = (& $wsb start --raw -c $cfg | Out-String | ConvertFrom-Json).Id
  & $wsb share --id $id -f $Out -s C:\out -w | Out-Null
  & $wsb share --id $id -f $App -s C:\app | Out-Null
  & $wsb share --id $id -f (Split-Path $Guest) -s C:\guest | Out-Null
  & $wsb share --id $id -f 'C:\Program Files\dotnet' -s 'C:\dotnet' | Out-Null
  VmExec System 'cmd /c C:\guest\prepare.cmd > C:\out\son.txt 2>&1' | Out-Null
  if (-not (Select-String -Path $Out\son.txt -Pattern 'STATE\s+: 1\s' -Quiet)) { throw "Son non coupé dans la VM : passage annulé." }
  $old = @(Get-Process WindowsSandboxRemoteSession -ErrorAction SilentlyContinue | ForEach-Object Id)
  [void][HiddenDesktop]::Start(('"{0}" connect --id {1}' -f $wsb, $id))
  $ok = $false; for ($i = 0; $i -lt 60 -and -not $ok; $i++) { Start-Sleep 1; $ok = (VmExec ExistingLogin 'cmd /c exit 0') -eq 0 }
  if (-not $ok) { throw "Pas de session dans la VM après 60 s." }
  $rdp = @(Get-Process WindowsSandboxRemoteSession -ErrorAction SilentlyContinue | Where-Object Id -notin $old | ForEach-Object Id)
  Start-Sleep 5   # laisse l'Explorateur de la VM finir de s'ouvrir
  $p = Start-Process $wsb -ArgumentList "exec --id $id -r ExistingLogin -c `"cmd /c C:\guest\go.cmd $(Split-Path $Guest -Leaf)`"" -WindowStyle Hidden -PassThru
  $t0 = Get-Date; $s = @(); $stop = ''
  while (-not (Test-Path $Out\fin.txt)) {
    Start-Sleep 1
    $c = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "Name LIKE 'vmmemWindowsSandbox%'" | Measure-Object PercentProcessorTime -Sum
    $s += [double]$c.Sum / $logical
    if ($s.Count -ge 10 -and ($s[-10..-1] | Measure-Object -Average).Average -gt $MaxCpu) { $stop = "ARRÊT : plus de $MaxCpu % du processeur pendant 10 s"; break }
    if (((Get-Date) - $t0).TotalSeconds -gt $TimeoutS) { $stop = "ARRÊT : délai de $TimeoutS s dépassé"; break }
  }
  Start-Sleep 1
  $new = @(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Id -notin $before -and $_.ProcessName -match 'sandbox|wsb|spike|enclave|dotnet' } | ForEach-Object ProcessName)
  if (Test-Path $Out\resultat.txt) { Get-Content $Out\resultat.txt -Encoding UTF8 }
  if ($stop) { $stop }
  $m = $s | Measure-Object -Average -Maximum
  $w = 0; for ($i = 9; $i -lt $s.Count; $i++) { $a = ($s[($i - 9)..$i] | Measure-Object -Average).Average; if ($a -gt $w) { $w = $a } }
  "--- durée {0:F0} s ; processeur de l'hôte pris par la VM : moyenne {1:F1} %, pire moyenne sur 10 s {7:F1} %, pointe sur 1 s {2:F1} % ({3} relevés) ; mémoire {4} Mo ({5:F0} %) ; son coupé : oui ; fenêtres de test visibles : {6}" -f ((Get-Date) - $t0).TotalSeconds, $m.Average, $m.Maximum, $s.Count, $MemoryMB, ($MemoryMB / $ram * 100), $new.Count, $w
}
finally {
  if ($id) { & $wsb stop --id $id | Out-Null }
  $rdp | ForEach-Object { Stop-Process -Id $_ -Force -Confirm:$false -ErrorAction SilentlyContinue }
}
