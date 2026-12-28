# Phase 1, première partie : premier lancement, affichage, retour des icônes natives, Win+D, Explorateur.
. C:\guest\lib.ps1
$script:Cfg = 'C:\cfg'
'Rapport annuel', 'Facture mars', 'Notes de réunion', 'Devis toiture 2026 version finale corrigée' | ForEach-Object { Set-Content "$Desk\$_.txt" $_ }
'Projets', 'Photos de vacances' | ForEach-Object { New-Item -ItemType Directory "$Desk\$_" | Out-Null; Set-Content "$Desk\$_\a.txt" x }
$b = New-Object Drawing.Bitmap 64, 64; [Drawing.Graphics]::FromImage($b).Clear([Drawing.Color]::Teal); $b.Save("$Desk\Plage.png")
$sh = New-Object -ComObject WScript.Shell; foreach ($n in @{ N = 'Bloc-notes'; T = 'C:\Windows\System32\charmap.exe' }, @{ N = 'Calculatrice'; T = 'C:\Windows\System32\calc.exe' }, @{ N = 'Serveur absent'; T = '\\serveur-absent\partage\outil.exe' }) { $l = $sh.CreateShortcut("$Desk\$($n.N).lnk"); $l.TargetPath = $n.T; $l.Save() }
Start-Sleep 2; $avant = Content; $nb = (Get-ChildItem $Desk, 'C:\Users\Public\Desktop' -Force | Where-Object Name -ne 'desktop.ini').Count
T 'icônes natives visibles au départ' ([U]::NativeIcons())

Start-Enclave; $ms = Wait-For { Zones } 20000; $w = Zones | Select-Object -First 1; T 'fenêtre de premier lancement' ($w.Title -eq 'Ranger votre bureau') "$($w.Title) en $ms ms"
Start-Sleep 2; Shot '1-premier.png'; T 'rien ne change avant la réponse' ([U]::NativeIcons())
Press $w 'Ajuster'; Start-Sleep 1; Shot '1b-ajuster.png'
Press $w 'Accepter'; $ms = Wait-For { (Zones).Count -ge 4 }; Start-Sleep 3; Shot '2-zones.png'
$z = Zones; T 'zones affichées' ($z.Count -ge 4) (($z | ForEach-Object { "$($_.Title) [$(At $_)] $((Items $_).Count)" }) -join ' ; ')
$noms = $z | ForEach-Object { Items $_ } | ForEach-Object Name; T 'chaque élément une seule fois' ($noms.Count -eq $nb + 2) "$($noms.Count) affichés, $nb fichiers et 2 éléments de Windows : $($noms -join ', ')"
T 'icônes natives masquées' (-not [U]::NativeIcons()); T 'configuration enregistrée' (Test-Path C:\cfg\config.json)

Say '# montrer le bureau'; $n = Cover; $c = ([U]::Of($n.Id) | Where-Object Title -eq 'Couverture' | Select-Object -First 1).H; $z = Zones; $coque = New-Object -ComObject Shell.Application
$au = { @($z | Where-Object { [U]::At($_.X + $_.W / 2, $_.Y + 12) -eq $_.H }).Count -eq $z.Count }
foreach ($moyen in 'Win+D', 'commande du Shell') {
  $vu = 0; $bon = 0; $rate = @()
  1..20 | ForEach-Object { $av = [U]::IsIconic($c); if ($moyen -eq 'Win+D') { [U]::Keys(0x5B, 0x44) } else { $coque.ToggleDesktop() }; Start-Sleep -Milliseconds 900; $ap = [U]::IsIconic($c); if ($ap -ne $av) { $vu++; if ((& $au) -eq $ap) { $bon++ } else { $rate += "$_ (bureau montré=$ap)"; if ($rate.Count -eq 1) { Shot 'bascule-ratee.png'; Say "       ordre $([U]::Order($App.Id))"; Say ("       zones relevées : " + (($z | ForEach-Object { $o = [U]::At($_.X + $_.W / 2, $_.Y + 12); "$($_.Title) $(At $_) sous le point : $([U]::Name($o))" }) -join ' ; ')) } } } }
  if ($vu -lt 5) { Say "non testé  ${moyen} : Windows n'a basculé que $vu fois sur 20" } else { T "zones visibles si et seulement si le bureau est montré, $moyen" ($bon -eq $vu) "$bon/$vu bascules réelles sur 20 demandées $($rate -join ', ')" }
}
Stop-Process -Id $n.Id -Force; Start-Sleep 1

Say '# bureau virtuel'; $z = Zones; [U]::Keys(0x11, 0x5B, 0x44); Start-Sleep 2; Shot '4-bureau-virtuel.png'; T 'zones présentes sur un nouveau bureau virtuel' (@($z | Where-Object { [U]::At($_.X + $_.W / 2, $_.Y + 12) -eq $_.H }).Count -eq $z.Count); [U]::Keys(0x11, 0x5B, 0x73); Start-Sleep 2

Say '# arrêt forcé'; $place = (Zones | Sort-Object Title | ForEach-Object { "$($_.Title) $(At $_)" }) -join ' ; '
for ($i = 1; $i -le 3; $i++) {
  Stop-Process -Id $App.Id -Force; $ms = Wait-For { [U]::NativeIcons() }; T "icônes natives de retour après arrêt forcé $i" ($ms -ge 0 -and $ms -lt 3000) "$ms ms"
  Start-Enclave; $t = Wait-For { (Zones).Count -ge 4 } 15000; Start-Sleep 2; $p = (Zones | Sort-Object Title | ForEach-Object { "$($_.Title) $(At $_)" }) -join ' ; '; T "disposition identique au retour $i" ($p -eq $place) "affichées en $t ms ; $p"; T "icônes natives remasquées $i" (-not [U]::NativeIcons())
}
Say '# redémarrage de l''Explorateur'
for ($i = 1; $i -le 3; $i++) {
  Get-Process explorer | Stop-Process -Force; Start-Sleep 1; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer }
  $ms = Wait-For { [U]::Class('Progman').Count -gt 0 } 10000; $ms2 = Wait-For { $q = Zones; $q.Count -eq $z.Count -and @($q | Where-Object { [U]::At($_.X + $_.W / 2, $_.Y + 12) -eq $_.H }).Count -eq $q.Count -and -not [U]::NativeIcons() } 8000
  T "zones et masquage de retour après l'Explorateur $i" ($ms2 -ge 0 -and $ms2 -lt 5000) "$ms2 ms"; Start-Sleep 3
}
T 'Enclave a survécu' (-not $App.HasExited); T 'contenu du bureau intact' ((Content) -eq $avant)
T 'aucune erreur notée' (-not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Shot 'fin.png'; Say "$Good réussis, $Bad échec(s)"
