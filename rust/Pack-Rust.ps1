# Fabrique les artefacts Rust d'Enclave :
#   publish\Enclave-<version>-win-x64-portable.zip
#   publish\Enclave-<version>-win-x64-setup.exe (Inno Setup 6)
#   publish\SHA256SUMS.txt
# Exemple : .\Pack-Rust.ps1
$ErrorActionPreference = 'Stop'

$rustRoot = $PSScriptRoot
$repoRoot = Split-Path -Parent $rustRoot
$out = Join-Path $rustRoot 'publish'
$stage = Join-Path $out 'Enclave'
$limit = Join-Path $repoRoot 'tests\Limit.ps1'

$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if ((Test-Path $cargoBin) -and ($env:PATH -notlike "*$cargoBin*")) {
    $env:PATH = "$cargoBin;$env:PATH"
}

if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null

Push-Location $rustRoot
try {
    if (Test-Path $limit) {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $limit cargo build -p enclave --release
    } else {
        cargo build -p enclave --release
    }
    if ($LASTEXITCODE -ne 0) { throw 'La compilation Rust release a échoué.' }
} finally {
    Pop-Location
}

$builtExe = Join-Path $rustRoot 'target\release\enclave.exe'
if (-not (Test-Path $builtExe)) { throw "Exécutable introuvable : $builtExe" }

$exeBytes = (Get-Item $builtExe).Length
if ($exeBytes -ge 6MB) {
    throw ("Enclave.exe dépasse 6 Mio : {0:N2} Mio" -f ($exeBytes / 1MB))
}

$dumpbin = Get-Command dumpbin.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $dumpbin) {
    $dumpbin = Get-ChildItem "C:\Program Files (x86)\Microsoft Visual Studio\*\BuildTools\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe",
                             "C:\Program Files\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe" `
                             -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
}
if ($dumpbin) {
    $deps = & $dumpbin /dependents $builtExe
    if ($deps -match 'VCRUNTIME140|MSVCP140|ucrtbase\.dll') {
        $bad = ($deps | Select-String 'VCRUNTIME140|MSVCP140|ucrtbase\.dll' | ForEach-Object { $_.Line.Trim() }) -join ', '
        throw "Dépendance C/C++ dynamique détectée (+crt-static requis) : $bad"
    }
}

$toml = Get-Content (Join-Path $rustRoot 'Cargo.toml') -Raw -Encoding UTF8
if ($toml -match 'version\s*=\s*"([^"]+)"') {
    $version = $Matches[1]
} else {
    $version = '0.2.0'
}

Copy-Item $builtExe (Join-Path $stage 'Enclave.exe') -Force
Copy-Item (Join-Path $repoRoot 'LICENSE') (Join-Path $stage 'LICENSE.txt') -Force

$notices = @"
Enclave $version — Third-Party Rust Crate Notices
================================================

Enclave itself is licensed under the GNU General Public License v3.0 (GPL-3.0).
See LICENSE.txt for the full text.

Direct runtime crate dependencies (statically linked):
- windows / windows-core (0.62.x) — MIT OR Apache-2.0 — Microsoft Corporation
- serde / serde_json (1.x) — MIT OR Apache-2.0 — Erick Tryzelaar & David Tolnay
- uuid (1.x) — Apache-2.0 OR MIT — Ashley Mannix et al.
- chrono (0.4.x) — MIT OR Apache-2.0 — Kang Seonghoon & Brandon W. Maister
- sha2 (0.11.x) — MIT OR Apache-2.0 — RustCrypto Developers
- brotli (7.x) — BSD-3-Clause AND MIT — Dropbox / Daniel Reiter Horn

Windows system DLLs are provided by the operating system (0 external runtime).
"@
Set-Content -Path (Join-Path $stage 'THIRD-PARTY-NOTICES.txt') -Value $notices -Encoding UTF8

$zip = Join-Path $out "Enclave-$version-win-x64-portable.zip"
Compress-Archive -Path $stage -DestinationPath $zip -Force
$zipBytes = (Get-Item $zip).Length
if ($zipBytes -ge 3MB) {
    throw ("L'archive portable dépasse 3 Mio : {0:N2} Mio" -f ($zipBytes / 1MB))
}

$iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $iscc) {
    foreach ($cand in @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
        'C:\Program Files\Inno Setup 6\ISCC.exe'
    )) {
        if (Test-Path $cand) { $iscc = $cand; break }
    }
}
if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) introuvable.' }

$iss = Join-Path $rustRoot 'installer\Enclave.iss'
& $iscc "/DMyAppVersion=$version" $iss
if ($LASTEXITCODE -ne 0) { throw 'La compilation Inno Setup a échoué.' }

$setup = Join-Path $out "Enclave-$version-win-x64-setup.exe"
if (-not (Test-Path $setup)) { throw "Installeur attendu introuvable : $setup" }
$setupBytes = (Get-Item $setup).Length
if ($setupBytes -ge 4MB) {
    throw ("L'installeur dépasse 4 Mio : {0:N2} Mio" -f ($setupBytes / 1MB))
}

$sums = @(
    "{0}  {1}" -f (Get-FileHash (Join-Path $stage 'Enclave.exe') -Algorithm SHA256).Hash, 'Enclave.exe'
    "{0}  {1}" -f (Get-FileHash $zip -Algorithm SHA256).Hash, (Split-Path -Leaf $zip)
    "{0}  {1}" -f (Get-FileHash $setup -Algorithm SHA256).Hash, (Split-Path -Leaf $setup)
)
$sumsPath = Join-Path $out 'SHA256SUMS.txt'
Set-Content -Path $sumsPath -Value $sums -Encoding UTF8

"Enclave.exe : $exeBytes octets ({0:N2} Mio)" -f ($exeBytes / 1MB)
"Portable    : $zipBytes octets ({0:N2} Mio) - $zip" -f ($zipBytes / 1MB)
"Installeur  : $setupBytes octets ({0:N2} Mio) - $setup" -f ($setupBytes / 1MB)
"SHA256SUMS  : $sumsPath"
$sums
