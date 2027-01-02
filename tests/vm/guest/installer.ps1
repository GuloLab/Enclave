# Installeur Inno Setup 6 : installation silencieuse sans droit admin, lancement, mise à niveau à chaud et désinstallation en conservant %LOCALAPPDATA%\Enclave.
. C:\guest\lib.ps1
$script:Cfg = "$env:LOCALAPPDATA\Enclave"
$instDir = "$env:LOCALAPPDATA\Programs\Enclave"
$script:Exe = "$instDir\Enclave.exe"
$uninst = "$instDir\unins000.exe"
$shortcut = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Enclave.lnk"
1..8 | ForEach-Object { Set-Content "$Desk\doc $_.txt" $_ }
$avant = Content

$setup = Get-ChildItem C:\app\*-setup.exe | Select-Object -First 1
T 'installeur présent' ($null -ne $setup) $(if ($setup) { "$($setup.Name) ({0:N2} Mio)" -f ($setup.Length / 1MB) } else { 'absent' })
if (-not $setup) { Say "$Good réussis, $Bad échec(s)"; exit 1 }

# 1. Installation silencieuse non-admin
$p = Start-Process $setup.FullName -ArgumentList '/VERYSILENT /NORESTART' -Wait -PassThru
T 'installation silencieuse réussie' ($p.ExitCode -eq 0) "exit=$($p.ExitCode)"

# 2. Vérifications des fichiers, raccourci et désinstalleur
T 'binaire installé dans %LOCALAPPDATA%\Programs\Enclave' (Test-Path $script:Exe) $script:Exe
T 'raccourci Menu Démarrer créé' (Test-Path $shortcut) $shortcut
T 'unins000.exe présent' (Test-Path $uninst) $uninst
$uninstKey = Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
    Where-Object { (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq 'Enclave' }
T 'clé de désinstallation HKCU présente' ($null -ne $uninstKey)

# 3. Lancement, premier lancement Accepter, zones et icônes masquées
function Trouver {
    $ms = Wait-For { Get-Process Enclave -ErrorAction SilentlyContinue } 10000
    $id = (Get-CimInstance Win32_Process -Filter "Name='Enclave.exe'" | Where-Object CommandLine -notmatch '--(watchdog|shell-host)' | Select-Object -First 1).ProcessId
    if ($id) { $script:App = Get-Process -Id $id; $script:App.Handle | Out-Null }
    $ms
}
Start-Process $script:Exe
$ms = Trouver
T 'lancé après installation' ($ms -ge 0) "$ms ms"
$x = Wait-For { Zones } 20000
$w = Zones | Select-Object -First 1
T 'fenêtre de premier lancement' ($w -and $w.Title -eq 'Ranger votre bureau') $(if ($w) { $w.Title } else { 'aucune' })
Press $w 'Accepter'
$x = Wait-For { (Zones).Count -ge 2 } 15000
Start-Sleep 3
T 'zones affichées, icônes natives masquées' ((Zones).Count -ge 2 -and -not [U]::NativeIcons()) ((Zones | ForEach-Object Title) -join ', ')
T 'config.json créé dans %LOCALAPPDATA%\Enclave' (Test-Path "$script:Cfg\config.json")
$cfgBefore = Get-Content "$script:Cfg\config.json" -Raw -Encoding UTF8

# 4. Mise à niveau à chaud (relance de l'installeur pendant que Enclave tourne)
$p2 = Start-Process $setup.FullName -ArgumentList '/VERYSILENT /NORESTART' -Wait -PassThru
Start-Sleep 2
T 'mise à niveau à chaud réussie' ($p2.ExitCode -eq 0) "exit=$($p2.ExitCode)"
T 'icônes natives revenues après fermeture propre' ([U]::NativeIcons())
T 'config.json conservé intégralement' ((Get-Content "$script:Cfg\config.json" -Raw -Encoding UTF8) -eq $cfgBefore)

# Relance rapide pour vérifier le comportement de désinstallation depuis un état actif
Start-Process $script:Exe
$x = Trouver
$x = Wait-For { (Zones).Count -ge 2 } 15000
Start-Sleep 2

# 5. Désinstallation silencieuse : retour icônes, 0 processus, programme retiré, config conservée
$p3 = Start-Process $uninst -ArgumentList '/VERYSILENT /NORESTART' -Wait -PassThru
$ms = Wait-For { [U]::NativeIcons() -and -not (Get-Process Enclave -ErrorAction SilentlyContinue) } 15000
Start-Sleep 2
T 'désinstallation silencieuse réussie' ($p3.ExitCode -eq 0 -and $ms -ge 0) "exit=$($p3.ExitCode) ; $ms ms"
T 'dossier programme retiré' (-not (Test-Path $script:Exe)) $instDir
T '%LOCALAPPDATA%\Enclave conservé par défaut' (Test-Path "$script:Cfg\config.json")
T 'bureau intact' ((Content) -eq $avant)
T 'aucune erreur notée' (-not (Test-Path "$script:Cfg\erreurs.log")) $(if (Test-Path "$script:Cfg\erreurs.log") { Get-Content "$script:Cfg\erreurs.log" -Raw })
Shot 'fin.png'; Say "$Good réussis, $Bad échec(s)"
