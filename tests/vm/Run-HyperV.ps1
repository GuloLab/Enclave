# Execute Enclave VM validation scenarios on Hyper-V VM AxoLot-Test24H2.
# Reuses AxoLot's interactive guest HTTP agents (8765 user, 8766 admin).
param(
    [Parameter(Mandatory)]
    [ValidateSet('Prepare', 'Run', 'Teardown')]
    [string]$Mode,
    [string]$VMName = 'AxoLot-Test24H2',
    [string]$TokenPath = 'D:\AxoKit-VM\win24h2\invite\token.txt',
    [string]$App = '',
    [string]$Guest = '',
    [string]$Out = '',
    [int]$TimeoutS = 600,
    [switch]$KeepRunning,
    [switch]$NoRestore
)

$ErrorActionPreference = 'Stop'
$OrigSnap = 'enclave-vm-orig'
$CleanSnap = 'enclave-clean-running'
$UserPort = 8765
$AdminPort = 8766

function Get-Token {
    if (-not (Test-Path $TokenPath)) { throw "Token file not found: $TokenPath" }
    return (Get-Content -Path $TokenPath -Raw).Trim()
}

$script:Token = $null
if ($Mode -ne 'Teardown') {
    $script:Token = Get-Token
}

function Get-VmIp {
    param([string]$Name)
    $ips = @(Get-VMNetworkAdapter -VMName $Name | ForEach-Object { $_.IPAddresses })
    foreach ($ip in $ips) {
        if ($ip -match '^\d+\.\d+\.\d+\.\d+$' -and $ip -notmatch '^169\.254\.') {
            return $ip
        }
    }
    return $null
}

function Wait-VmIp {
    param([string]$Name, [int]$WaitS = 90)
    $deadline = (Get-Date).AddSeconds($WaitS)
    while ((Get-Date) -lt $deadline) {
        $ip = Get-VmIp -Name $Name
        if ($ip) { return $ip }
        Start-Sleep -Seconds 2
    }
    throw "No IPv4 address obtained from $Name within $WaitS s."
}

function Vm-Put {
    param([string]$Ip, [int]$Port, [string]$LocalFile, [string]$GuestPath)
    $enc = [Uri]::EscapeDataString($GuestPath)
    $url = "http://${Ip}:${Port}/put?path=$enc"
    $bytes = [IO.File]::ReadAllBytes($LocalFile)
    $wc = New-Object Net.WebClient
    $wc.Headers.Add('X-Token', $script:Token)
    try {
        [void]$wc.UploadData($url, 'POST', $bytes)
    } finally {
        $wc.Dispose()
    }
}

function Vm-Get {
    param([string]$Ip, [int]$Port, [string]$GuestPath, [string]$LocalFile)
    $enc = [Uri]::EscapeDataString($GuestPath)
    $url = "http://${Ip}:${Port}/get?path=$enc"
    $wc = New-Object Net.WebClient
    $wc.Headers.Add('X-Token', $script:Token)
    try {
        $bytes = $wc.DownloadData($url)
        if ($LocalFile) {
            $dir = Split-Path -Parent $LocalFile
            if ($dir) { [void](New-Item -ItemType Directory -Force -Path $dir) }
            [IO.File]::WriteAllBytes($LocalFile, $bytes)
        }
        return $true
    } catch [Net.WebException] {
        return $false
    } finally {
        $wc.Dispose()
    }
}

function Vm-Run {
    param([string]$Ip, [int]$Port, [string]$ScriptText, [int]$TimeoutMs = 120000)
    $url = "http://${Ip}:${Port}/run"
    $bytes = [Text.Encoding]::UTF8.GetBytes($ScriptText)
    $req = [Net.HttpWebRequest]::Create($url)
    $req.Method = 'POST'
    $req.Headers.Add('X-Token', $script:Token)
    $req.Timeout = $TimeoutMs
    $req.ReadWriteTimeout = $TimeoutMs
    $req.ContentLength = $bytes.Length
    $st = $req.GetRequestStream()
    try {
        $st.Write($bytes, 0, $bytes.Length)
    } finally {
        $st.Dispose()
    }
    $resp = $req.GetResponse()
    try {
        $sr = New-Object IO.StreamReader($resp.GetResponseStream(), [Text.Encoding]::UTF8)
        try {
            return $sr.ReadToEnd()
        } finally {
            $sr.Dispose()
        }
    } finally {
        $resp.Dispose()
    }
}

function Wait-Agent {
    param([string]$Ip, [int]$Port, [int]$WaitS = 90)
    $deadline = (Get-Date).AddSeconds($WaitS)
    while ((Get-Date) -lt $deadline) {
        try {
            $res = Vm-Run -Ip $Ip -Port $Port -ScriptText "'OK'" -TimeoutMs 5000
            if ($res -match 'OK') { return $true }
        } catch {
            # keep retrying
        }
        Start-Sleep -Seconds 2
    }
    throw "Agent on ${Ip}:${Port} did not respond within $WaitS s."
}

function Upload-Directory {
    param([string]$Ip, [int]$Port, [string]$LocalDir, [string]$GuestDir, [switch]$NoRecurse)
    $root = (Resolve-Path $LocalDir).Path.TrimEnd('\')
    if ($NoRecurse) {
        $files = Get-ChildItem -Path $root -File
    } else {
        $files = Get-ChildItem -Path $root -File -Recurse
    }
    foreach ($f in $files) {
        $rel = $f.FullName.Substring($root.Length).TrimStart('\')
        $dest = $GuestDir.TrimEnd('\') + '\' + $rel
        Vm-Put -Ip $Ip -Port $Port -LocalFile $f.FullName -GuestPath $dest
    }
}

if ($Mode -eq 'Prepare') {
    $vm = Get-VM -Name $VMName
    $snaps = @(Get-VMSnapshot -VMName $VMName)
    if (-not ($snaps | Where-Object { $_.Name -eq $OrigSnap })) {
        if ($vm.State -ne 'Off') {
            throw "VM $VMName must be Off before creating $OrigSnap (current state: $($vm.State))."
        }
        Write-Host "Creating snapshot $OrigSnap..."
        Checkpoint-VM -Name $VMName -SnapshotName $OrigSnap
    }

    if ((Get-VM -Name $VMName).State -ne 'Running') {
        Write-Host "Starting $VMName..."
        Start-VM -Name $VMName
    }

    $ip = Wait-VmIp -Name $VMName -WaitS 90
    Write-Host "VM IP: $ip"
    [void](Wait-Agent -Ip $ip -Port $UserPort -WaitS 90)
    [void](Wait-Agent -Ip $ip -Port $AdminPort -WaitS 90)
    Write-Host "Both agents (8765/8766) responding."

    $prepareCmd = Join-Path $PSScriptRoot 'guest\prepare.cmd'
    if (-not (Test-Path $prepareCmd)) { throw "Missing $prepareCmd" }
    Vm-Put -Ip $ip -Port $AdminPort -LocalFile $prepareCmd -GuestPath 'C:\guest\prepare.cmd'

    $adminScript = @'
cmd /c "C:\guest\prepare.cmd > C:\AxoVM\enclave-prepare.txt 2>&1"
foreach ($d in 'C:\app', 'C:\guest', 'C:\out') {
    New-Item -ItemType Directory -Force -Path $d | Out-Null
    icacls $d /grant "test:(OI)(CI)F" /T /Q | Out-Null
    icacls $d /grant "*S-1-5-32-545:(OI)(CI)M" /T /Q | Out-Null
}
Write-Output "--- prepare.cmd output ---"
if (Test-Path C:\AxoVM\enclave-prepare.txt) { Get-Content C:\AxoVM\enclave-prepare.txt -Raw }
Write-Output "--- audio state ---"
(Get-Service Audiosrv -ErrorAction SilentlyContinue).Status
'@
    $adminOut = Vm-Run -Ip $ip -Port $AdminPort -ScriptText $adminScript -TimeoutMs 60000
    Write-Host $adminOut

    $userScript = @'
Add-Type -AssemblyName System.Windows.Forms
# Ensure 1920x1080 resolution on Hyper-V synthetic display adapter (default is 1024x768)
$dispCode = 'using System; using System.Runtime.InteropServices; public class EnclaveDisp { [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct DEVMODE { [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string dmDeviceName; public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra; public int dmFields, dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput; public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string dmFormName; public short dmLogPixels; public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency, dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2, dmPanningWidth, dmPanningHeight; } [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool EnumDisplaySettings(string d, int m, ref DEVMODE dm); [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int ChangeDisplaySettings(ref DEVMODE dm, int f); }'
Add-Type -TypeDefinition $dispCode
$dm = New-Object EnclaveDisp+DEVMODE
$dm.dmSize = [Runtime.InteropServices.Marshal]::SizeOf($dm)
if ([EnclaveDisp]::EnumDisplaySettings([NullString]::Value, -1, [ref]$dm)) {
    if ($dm.dmPelsWidth -lt 1920 -or $dm.dmPelsHeight -lt 1080) {
        $dm.dmPelsWidth = 1920; $dm.dmPelsHeight = 1080; $dm.dmFields = 0x180000
        $rc = [EnclaveDisp]::ChangeDisplaySettings([ref]$dm, 0)
        Write-Output "SetDisplay1920x1080 rc=$rc"
        Start-Sleep -Seconds 2
    }
}
$exp = @(Get-Process explorer -ErrorAction SilentlyContinue)
$b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
Write-Output "ExplorerCount=$($exp.Count)"
Write-Output "Screen=$($b.Width)x$($b.Height)"
Write-Output "User=$env:USERNAME"
Write-Output "UserDesktop=$([Environment]::GetFolderPath('Desktop'))"
Write-Output "DesktopItems:"
Get-ChildItem ([Environment]::GetFolderPath('Desktop')) -Force -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name
Write-Output "PublicDesktopItems:"
Get-ChildItem 'C:\Users\Public\Desktop' -Force -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name
Write-Output "LocalAppDataEnclaveExists=$(Test-Path "$env:LOCALAPPDATA\Enclave")"
# Match Windows Sandbox default: show file extensions so SIGDN_NORMALDISPLAY matches test expectations
Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -Name 'HideFileExt' -Value 0 -Type DWord -ErrorAction SilentlyContinue
Get-Process explorer -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 3
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Start-Sleep -Seconds 3
# Verify HideFileExt=0 via Shell.Application
$probeTxt = Join-Path ([Environment]::GetFolderPath('Desktop')) '__enclave_ext_probe.txt'
Set-Content -Path $probeTxt -Value 'x'
$sh = New-Object -ComObject Shell.Application
$shownName = ($sh.NameSpace([Environment]::GetFolderPath('Desktop')).ParseName('__enclave_ext_probe.txt')).Name
Remove-Item -Path $probeTxt -Force -ErrorAction SilentlyContinue
Write-Output "ShellDisplayNameProbe=$shownName"
# Clean any Enclave leftovers
Get-Process Enclave -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Remove-Item -Path "$env:LOCALAPPDATA\Enclave" -Recurse -Force -ErrorAction SilentlyContinue
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Enclave' -ErrorAction SilentlyContinue
# Minimize stray windows to keep desktop clean
try { (New-Object -ComObject Shell.Application).MinimizeAll() } catch {}
Start-Sleep -Seconds 5
Write-Output "PreparedOK"
'@
    $userOut = Vm-Run -Ip $ip -Port $UserPort -ScriptText $userScript -TimeoutMs 60000
    Write-Host $userOut

    $oldClean = @(Get-VMSnapshot -VMName $VMName | Where-Object { $_.Name -eq $CleanSnap })
    if ($oldClean.Count -gt 0) {
        Write-Host "Removing old snapshot $CleanSnap..."
        $oldClean | Remove-VMSnapshot -Confirm:$false
    }
    Write-Host "Creating snapshot $CleanSnap..."
    Checkpoint-VM -Name $VMName -SnapshotName $CleanSnap
    Write-Host "Prepare complete."
    exit 0
}

if ($Mode -eq 'Run') {
    if (-not $App -or -not $Guest -or -not $Out) {
        throw "Run mode requires -App, -Guest, and -Out."
    }
    $App = (Resolve-Path $App).Path
    $Guest = (Resolve-Path $Guest).Path
    $GuestDir = Split-Path -Parent $Guest
    $GuestLeaf = Split-Path -Leaf $Guest
    New-Item -ItemType Directory -Force -Path $Out | Out-Null
    $Out = (Resolve-Path $Out).Path
    Get-ChildItem -Path $Out -Force | Remove-Item -Recurse -Force

    if (-not $NoRestore) {
        $clean = Get-VMSnapshot -VMName $VMName -Name $CleanSnap -ErrorAction SilentlyContinue
        if (-not $clean) { throw "Snapshot $CleanSnap not found. Run -Mode Prepare first." }
        if ((Get-VM -Name $VMName).State -eq 'Running') {
            Stop-VM -Name $VMName -TurnOff -Force
        }
        Restore-VMSnapshot -VMName $VMName -Name $CleanSnap -Confirm:$false
    }
    if ((Get-VM -Name $VMName).State -ne 'Running') {
        Start-VM -Name $VMName
    }

    $ip = Wait-VmIp -Name $VMName -WaitS 90
    [void](Wait-Agent -Ip $ip -Port $UserPort -WaitS 90)

    # Clear staging folders and stop any stray Enclave processes
    $prepRun = @'
Get-Process Enclave -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
foreach ($d in 'C:\app', 'C:\guest', 'C:\out') {
    New-Item -ItemType Directory -Force -Path $d | Out-Null
    Get-ChildItem -Path $d -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
}
try { (New-Object -ComObject Shell.Application).MinimizeAll() } catch {}
'CLEANED'
'@
    [void](Vm-Run -Ip $ip -Port $UserPort -ScriptText $prepRun -TimeoutMs 30000)

    # Upload app (non-recursive for paquet/installer when pointing at publish root)
    $noRecurse = ($GuestLeaf -in @('paquet.ps1', 'installer.ps1')) -and ((Split-Path -Leaf $App) -eq 'publish')
    Upload-Directory -Ip $ip -Port $UserPort -LocalDir $App -GuestDir 'C:\app' -NoRecurse:$noRecurse
    Upload-Directory -Ip $ip -Port $UserPort -LocalDir $GuestDir -GuestDir 'C:\guest'

    $launchScript = "Start-Process -FilePath cmd.exe -ArgumentList '/c C:\guest\go.cmd $GuestLeaf' -WindowStyle Hidden; 'LAUNCHED'"
    $t0 = Get-Date
    [void](Vm-Run -Ip $ip -Port $UserPort -ScriptText $launchScript -TimeoutMs 30000)

    $done = $false
    $stop = ''
    while (-not $done) {
        Start-Sleep -Seconds 2
        if (Vm-Get -Ip $ip -Port $UserPort -GuestPath 'C:\out\fin.txt' -LocalFile '') {
            $done = $true
            break
        }
        if (((Get-Date) - $t0).TotalSeconds -gt $TimeoutS) {
            $stop = "TIMEOUT after $TimeoutS s"
            break
        }
    }

    Start-Sleep -Milliseconds 500
    $gotRes = Vm-Get -Ip $ip -Port $UserPort -GuestPath 'C:\out\resultat.txt' -LocalFile (Join-Path $Out 'resultat.txt')
    $gotCon = Vm-Get -Ip $ip -Port $UserPort -GuestPath 'C:\out\console.txt' -LocalFile (Join-Path $Out 'console.txt')
    $panicLog = Vm-Run -Ip $ip -Port $UserPort -ScriptText 'if (Test-Path "$env:TEMP\enclave-panic.log") { Get-Content "$env:TEMP\enclave-panic.log" -Raw }' -TimeoutMs 15000
    if ($panicLog -and $panicLog.Trim()) {
        Write-Host "--- enclave-panic.log ---"
        Write-Host $panicLog.Trim()
    }

    # Fetch any PNG screenshots from C:\out
    $pngList = Vm-Run -Ip $ip -Port $UserPort -ScriptText "Get-ChildItem -Path C:\out -Filter *.png -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name" -TimeoutMs 30000
    foreach ($line in ($pngList -split "`r?`n")) {
        $name = $line.Trim()
        if ($name -and $name -like '*.png') {
            [void](Vm-Get -Ip $ip -Port $UserPort -GuestPath "C:\out\$name" -LocalFile (Join-Path $Out $name))
        }
    }

    if ($gotRes) {
        Get-Content -Path (Join-Path $Out 'resultat.txt') -Encoding UTF8
    } else {
        Write-Host "(No resultat.txt produced)"
    }
    if ($gotCon) {
        $conText = (Get-Content -Path (Join-Path $Out 'console.txt') -Raw -Encoding UTF8)
        if ($conText -and $conText.Trim()) {
            Write-Host "--- console.txt ---"
            Write-Host $conText.Trim()
        }
    }
    if ($stop) { Write-Host $stop }
    $elapsed = ((Get-Date) - $t0).TotalSeconds
    Write-Host ("--- {0} completed in {1:F1} s (done={2}) ---" -f $GuestLeaf, $elapsed, $done)
    exit 0
}

if ($Mode -eq 'Teardown') {
    $snaps = @(Get-VMSnapshot -VMName $VMName)
    $orig = $snaps | Where-Object { $_.Name -eq $OrigSnap }
    if ($orig) {
        Write-Host "Restoring $OrigSnap..."
        Restore-VMSnapshot -VMName $VMName -Name $OrigSnap -Confirm:$false
    } else {
        Write-Warning "Snapshot $OrigSnap not found; ensuring VM is stopped."
        if ((Get-VM -Name $VMName).State -ne 'Off') {
            Stop-VM -Name $VMName -Force -TurnOff
        }
    }

    $snaps = @(Get-VMSnapshot -VMName $VMName)
    $clean = $snaps | Where-Object { $_.Name -eq $CleanSnap }
    if ($clean) {
        Write-Host "Removing snapshot $CleanSnap..."
        $clean | Remove-VMSnapshot -Confirm:$false
    }
    $orig = $snaps | Where-Object { $_.Name -eq $OrigSnap }
    if ($orig) {
        Write-Host "Removing snapshot $OrigSnap..."
        $orig | Remove-VMSnapshot -Confirm:$false
    }

    $vm = Get-VM -Name $VMName
    Write-Host "Final VM state: $($vm.State)"
    Write-Host "Remaining snapshots:"
    Get-VMSnapshot -VMName $VMName | Format-Table Name, CreationTime, ParentSnapshotName -AutoSize
    exit 0
}
