# Compile Enclave à part (celui de src\Enclave\bin peut être en marche), puis joue un scénario dans la VM. Exemple : .\Test.ps1 phase1a -Out C:\resultats
param([Parameter(Mandatory)]$Scenario, [Parameter(Mandatory)]$Out, [int]$TimeoutS = 400)
$src = Resolve-Path "$PSScriptRoot\..\..\src\Enclave"
$log = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $PSScriptRoot\..\Limit.ps1 dotnet build "$src\Enclave.csproj" -c Release -o "$PSScriptRoot\bin" -v q --nologo
if ($log -match ': error ') { $log | Select-String ': error ' | Sort-Object -Unique | ForEach-Object Line; exit 1 }
& "$PSScriptRoot\Run-Vm.ps1" -App "$PSScriptRoot\bin" -Guest "$PSScriptRoot\guest\$Scenario.ps1" -Out $Out -TimeoutS $TimeoutS
