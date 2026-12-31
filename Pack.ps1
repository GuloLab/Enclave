# Fabrique la version à télécharger : publish\Enclave-<version>-win-x64-portable.zip, un seul exécutable, .NET compris. Exemple : .\Pack.ps1
$ErrorActionPreference = 'Stop'; $out = "$PSScriptRoot\publish"; $proj = "$PSScriptRoot\src\Enclave\Enclave.csproj"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
# Le SDK embarque la version de .NET qu'il connaît, parfois en retard d'un correctif de sécurité : la plus récente installée ici la remplace.
$net = dotnet --list-runtimes | Where-Object { $_ -match '^Microsoft\.WindowsDesktop\.App (10\.0\.\d+) ' } | ForEach-Object { [version]$Matches[1] } | Sort-Object | Select-Object -Last 1
if (-not $net) { throw 'Il faut .NET 10 pour le bureau.' }
# Pas de compression dans l'exécutable : l'archive ne serait pas plus petite, et chaque démarrage la paierait.
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\tests\Limit.ps1" dotnet publish $proj -c Release -r win-x64 --self-contained -o "$out\Enclave" -v q --nologo `
  -p:RuntimeFrameworkVersion=$net -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:PublishReadyToRun=true -p:DebugType=none
if ($LASTEXITCODE) { throw 'La compilation a échoué.' }
$packs = (dotnet nuget locals global-packages --list) -replace '^[^:]+: ', ''; $runtime = Join-Path $packs "microsoft.netcore.app.runtime.win-x64\$net"
Copy-Item "$PSScriptRoot\LICENSE" "$out\Enclave\LICENSE.txt"
Get-Content "$runtime\LICENSE.TXT", "$runtime\THIRD-PARTY-NOTICES.TXT" -Encoding UTF8 | Set-Content "$out\Enclave\LICENSE-dotnet.txt" -Encoding UTF8
$zip = "$out\Enclave-$((Get-Item "$out\Enclave\Enclave.exe").VersionInfo.FileVersion -replace '\.0$')-win-x64-portable.zip"
Compress-Archive "$out\Enclave" $zip
"$zip`n.NET $net ; $([math]::Round((Get-Item $zip).Length / 1MB)) Mo ; SHA256 $((Get-FileHash $zip).Hash)"
