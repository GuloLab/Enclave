# Version à télécharger, prise comme un visiteur : archive venue d'Internet, extraite par l'Explorateur, sans .NET sur la machine, réglages à leur place normale. -App : le dossier publish.
. C:\guest\lib.ps1
$env:DOTNET_ROOT = ''; $script:Cfg = "$env:LOCALAPPDATA\Enclave"; $dl = "$env:USERPROFILE\Downloads"; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
1..12 | ForEach-Object { Set-Content "$Desk\fichier $_.txt" $_ }; $avant = Content
$zip = Get-ChildItem C:\app\*.zip; T 'une seule archive' (@($zip).Count -eq 1) $zip.Name; Copy-Item $zip $dl; $zip = Get-Item "$dl\$($zip.Name)"; Set-Content $zip -Stream Zone.Identifier "[ZoneTransfer]`r`nZoneId=3"
$sh = New-Object -ComObject Shell.Application; $sh.NameSpace($dl).CopyHere($sh.NameSpace($zip.FullName).Items(), 0x14); $script:Exe = "$dl\Enclave\Enclave.exe"; $x = Wait-For { (Test-Path $Exe) -and (Get-Item $Exe).Length -gt 1MB } 60000; Start-Sleep 3
$f = @(Get-ChildItem "$dl\Enclave" | ForEach-Object Name); $okRust = ($f.Count -eq 3 -and -not (Compare-Object $f 'Enclave.exe', 'LICENSE.txt', 'THIRD-PARTY-NOTICES.txt')); $okNet = ($f.Count -eq 3 -and -not (Compare-Object $f 'Enclave.exe', 'LICENSE.txt', 'LICENSE-dotnet.txt')); T 'extraite : le programme et les licences' ($okRust -or $okNet) "$($f -join ', ') ; version $((Get-Item $Exe).VersionInfo.FileVersion)"
T 'aucun .NET sur la machine' (-not (Test-Path 'C:\Program Files\dotnet') -and -not (Get-Command dotnet -ErrorAction SilentlyContinue))

function Trouver { $ms = Wait-For { Get-Process Enclave -ErrorAction SilentlyContinue } 10000; $id = (Get-CimInstance Win32_Process -Filter "Name='Enclave.exe'" | Where-Object CommandLine -notmatch '--(watchdog|shell-host)' | Select-Object -First 1).ProcessId; if ($id) { $script:App = Get-Process -Id $id; $script:App.Handle | Out-Null }; $ms }
function Ouvrir { Start-Process explorer.exe "`"$Exe`""; Trouver }
function Places { (Zones | Where-Object { $_.Title -and $_.W -gt 200 -and $_.Title -notlike 'Réglages*' } | Sort-Object Title | ForEach-Object { "$($_.Title) $(At $_)" }) -join ' ; ' }   # sans les infobulles
$marque = [bool](Get-Item $Exe -Stream Zone.Identifier -ErrorAction SilentlyContinue); $ms = Ouvrir; Start-Sleep 2; Shot '1-double-clic.png'; Say "marqué comme venant d'Internet : $marque ; double-clic : $(if ($ms -ge 0) { "lancé en $ms ms" } else { 'retenu par Windows' })"
# Sans réseau, SmartScreen propose d'emblée d'exécuter, bouton déjà choisi : Entrée. Avec le réseau, il faut d'abord « Informations complémentaires ».
if ($ms -lt 0) {
  $clicked = $false
  for ($try = 0; $try -lt 4 -and -not $clicked; $try++) {
    $ss = [Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), "Windows a prot$([char]0xE9)g$([char]0xE9) votre ordinateur"))
    if (-not $ss) { $ss = [Windows.Automation.AutomationElement]::FromHandle([U]::GetForegroundWindow()) }
    $more = if ($ss) { $ss.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), "Informations compl$([char]0xE9)mentaires")) } else { $null }
    if ($more) {
      try { $more.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() } catch {}
      Start-Sleep -Milliseconds 700
      $runAnyway = $ss.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), "Ex$([char]0xE9)cuter quand m$([char]0xEA)me"))
      if (-not $runAnyway -and -not $more.Current.BoundingRectangle.IsEmpty) {
        $mr = $more.Current.BoundingRectangle
        [U]::Click([int]($mr.X + $mr.Width / 2), [int]($mr.Y + $mr.Height / 2), 1, $false)
        Start-Sleep -Milliseconds 700
        $runAnyway = $ss.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), "Ex$([char]0xE9)cuter quand m$([char]0xEA)me"))
      }
      if ($runAnyway) {
        try { $runAnyway.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() } catch {}
        Start-Sleep -Milliseconds 300
        if (-not $runAnyway.Current.BoundingRectangle.IsEmpty) {
          $rr = $runAnyway.Current.BoundingRectangle
          [U]::Click([int]($rr.X + $rr.Width / 2), [int]($rr.Y + $rr.Height / 2), 1, $false)
        }
        $clicked = $true
      }
    } else {
      Start-Sleep -Milliseconds 500
    }
  }
  if (-not $clicked) { [U]::Keys(0x0D) }
  Start-Sleep 3; Shot '1b-apres-avertissement.png'; $ms = Trouver
}; T 'lancée après l''avertissement de Windows' ($ms -ge 0) "marque ensuite : $((Get-Content $Exe -Stream Zone.Identifier -ErrorAction SilentlyContinue) -join ' ')"
$x = Wait-For { Zones } 20000; $w = Zones | Select-Object -First 1; T 'fenêtre de premier lancement' ($w.Title -eq 'Ranger votre bureau') $w.Title
Press $w 'Accepter'; $x = Wait-For { (Zones).Count -ge 2 }; Start-Sleep 3; Shot '2-zones.png'; T 'zones affichées, icônes masquées' ((Zones).Count -ge 2 -and -not [U]::NativeIcons()) ((Zones | ForEach-Object Title) -join ', '); T 'réglages dans %LOCALAPPDATA%\Enclave' (Test-Path "$Cfg\config.json")
T 'gardien et hôte des menus en marche' ((@(Get-CimInstance Win32_Process -Filter "Name='Enclave.exe'").CommandLine -match '--watchdog').Count -eq 1)
$z = Zones | Where-Object { Items $_ | Where-Object Name -eq 'fichier 1.txt' } | Select-Object -First 1; $i = Item $z.Title 'fichier 1.txt'; [U]::Click($i.Cx, $i.Cy, 1, $true); $ms = Wait-For { @([U]::Class('#32768') | Where-Object Visible).Count } 10000; T 'menu de Windows sur un fichier' ($ms -ge 0) "$ms ms"; [U]::Keys(0x1B); Start-Sleep 1
$x = Settings 'Options'; $x = Hit 'Démarrer avec Windows'; Start-Sleep 1; T 'démarrer avec Windows vise le programme extrait' ((Get-ItemProperty $run).Enclave -eq "`"$Exe`"") (Get-ItemProperty $run).Enclave; Shot '3-reglages.png'; $x = Hit 'Démarrer avec Windows'; Start-Sleep 1; T 'décoché : plus rien au démarrage' (-not (Get-ItemProperty $run).Enclave)

$place = Places; Stop-Process -Id $App.Id -Force; $ms = Wait-For { [U]::NativeIcons() }; T 'arrêt forcé : les icônes reviennent' ($ms -ge 0) "$ms ms"; Start-Sleep 1
$ms = Ouvrir; T 'pas de second avertissement' ($ms -ge 0) "$ms ms"; $ms = Wait-For { (Places) -eq $place } 10000; T 'relancé : même disposition' ($ms -ge 0) $place
$x = Tray-Menu 'Quitter Enclave'; $x = Wait-For { $App.HasExited } 8000; Start-Sleep 2; T 'quitter : icônes rendues, aucun processus oublié' ([U]::NativeIcons() -and -not (Get-Process Enclave -ErrorAction SilentlyContinue))
Remove-Item "$dl\Enclave" -Recurse -Force -ErrorAction SilentlyContinue; T 'le dossier se supprime aussitôt, le bureau est intact' (-not (Test-Path "$dl\Enclave") -and (Content) -eq $avant); T 'aucune erreur notée' (-not (Test-Path "$Cfg\erreurs.log")) $(if (Test-Path "$Cfg\erreurs.log") { Get-Content "$Cfg\erreurs.log" -Raw })
Say "$Good réussis, $Bad échec(s)"
