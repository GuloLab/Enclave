# Phase 5 : Ctrl+Z marche encore après une fermeture, un arrêt forcé ou un renommage extérieur ; un historique illisible n'empêche rien.
. C:\guest\lib.ps1
$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg | Out-Null; $past = 'C:\cfg\annulations.br'
'un', 'deux', 'trois', 'quatre' | ForEach-Object { Set-Content "$Desk\$_.txt" $_ }; 1..60 | ForEach-Object { Set-Content "$Desk\lot $_.txt" $_ }; $d = $Desk -replace '\\', '\\'
$lot = (1..60 | ForEach-Object { "`"$d\\lot $_.txt`"" }) -join ','
@"
{"version":1,"welcomed":true,"settings":{"theme":"dark"},"zones":[
{"title":"À trier","isInbox":true,"monitorId":"","dx":40,"dy":40,"w":420,"h":300,"items":[]},
{"title":"Travail","monitorId":"","dx":500,"dy":40,"w":420,"h":300,"items":["$d\\un.txt","$d\\deux.txt"]},
{"title":"Perso","monitorId":"","dx":960,"dy":40,"w":420,"h":300,"items":["$d\\trois.txt"]},
{"title":"Jeux","monitorId":"","dx":1420,"dy":40,"w":420,"h":300,"items":["$d\\quatre.txt"]},
{"title":"Lot","monitorId":"","dx":40,"dy":420,"w":420,"h":300,"items":[$lot]}]}
"@ | Set-Content C:\cfg\config.json -Encoding UTF8
function Suivante { $w = Zone 'Travail'; [U]::Click($w.X + 120, $w.Y + 16, 1, $true); Start-Sleep -Milliseconds 700; $n = foreach ($v in [U]::Of($App.Id) | Where-Object Visible) { foreach ($m in 'Annuler : *', 'Rien à annuler') { if ($e = Like $v $m) { $e.Name } } }; if ($args) { Shot $args[0] }; [U]::Keys(0x1B); Start-Sleep -Milliseconds 400; "$($n | Select-Object -First 1)" -replace '[\u00A0\u202F]', ' ' }
function Annuler { $z = Zone 'Travail'; [U]::Click($z.X + 200, $z.Y + 280, 1, $false); [U]::Keys(0x11, 0x5A); Start-Sleep -Milliseconds 800 }
function Glisser($title, $dy) { $z = Zone $title; [U]::Drag($z.X + 120, $z.Y + 16, $z.X + 120, $z.Y + 16 + $dy, 15, 100); Start-Sleep 1; At (Zone $title) }
function Ranger($name, $from, $to) { $i = Item $from $name; $z = Zone $to; [U]::Drag($i.Cx, $i.Cy, $z.X + 300, $z.Y + 200, 15, 100); Start-Sleep 1 }
function Lancer { Start-Enclave; $ms = Wait-For { (Zone 'Travail') -and @(Items (Zone 'Lot')).Count -gt 3 } 15000; Start-Sleep 2; if ($ms -lt 0) { Say '       (pas prête)' } }
function Couper { Start-Sleep 2; Stop-Process -Id $App.Id -Force; Start-Sleep 2 }
Lancer; $n = Suivante; T 'départ : rien à annuler' ($n -eq 'Rien à annuler') $n; T 'aucun fichier d''historique tant qu''il n''y a rien' (-not (Test-Path $past)); $avant = Content

Say '# fermeture normale'
$p0 = At (Zone 'Perso'); $p1 = Glisser 'Perso' 420; Ranger 'un.txt' 'Travail' 'Jeux'; $x = Zone-Menu 'Jeux' 'Supprimer la zone'
T 'trois actions : déplacer, ranger, supprimer' ($p0 -ne $p1 -and -not (Zone 'Jeux') -and -not (Item 'Travail' 'un.txt')) "$p0 / $p1"; $x = Tray-Menu 'Quitter Enclave'; $ms = Wait-For { $App.HasExited } 8000; T 'Enclave se ferme' ($ms -ge 0) "$ms ms ; historique de $((Get-Item $past).Length) octets"; Start-Sleep 1
Lancer; $n = Suivante '1-menu-apres-relance.png'; T 'relancée : le menu nomme l''action de la session d''avant' (-not (Zone 'Jeux') -and $n -eq 'Annuler : Supprimer la zone « Jeux »') $n
Annuler; T 'Ctrl+Z : la zone revient avec ses deux fichiers' ((Item 'Jeux' 'un.txt') -and (Item 'Jeux' 'quatre.txt')) (Names 'Jeux')
Annuler; T 'encore : le fichier retourne dans sa zone' ((Item 'Travail' 'un.txt') -and -not (Item 'Jeux' 'un.txt')) (Names 'Travail')
Annuler; $n = Suivante; T 'encore : la zone déplacée reprend sa place, puis plus rien' ((At (Zone 'Perso')) -eq $p0 -and $n -eq 'Rien à annuler') "$(At (Zone 'Perso')) ; $n"
Couper; Lancer; $n = Suivante; T 'ce qui a été annulé ne revient pas dans l''historique' ($n -eq 'Rien à annuler' -and (Zone 'Jeux') -and (At (Zone 'Perso')) -eq $p0) $n; T 'aucun fichier du bureau n''a bougé' ((Content) -eq $avant)

Say '# arrêt forcé'
$x = Zone-Menu 'Jeux' 'Supprimer la zone'; Couper; Lancer; Annuler; T 'arrêt forcé, relance, Ctrl+Z : la zone revient' ($null -ne (Item 'Jeux' 'quatre.txt')) (Names 'Jeux')
$p1 = Glisser 'Perso' 420; Couper; Lancer; $p2 = Glisser 'Perso' -200; Annuler; $q1 = At (Zone 'Perso'); Annuler; T 'actions d''avant et d''après le redémarrage, dans l''ordre' ($p1 -ne $p2 -and $q1 -eq $p1 -and (At (Zone 'Perso')) -eq $p0) "$p2 / $q1 / $(At (Zone 'Perso'))"

Say '# fichiers'
$p1 = Glisser 'Perso' 420; $i = Item 'Travail' 'deux.txt'; [U]::Click($i.Cx, $i.Cy, 1, $false); Start-Sleep -Milliseconds 300; [U]::Keys(0x71); Start-Sleep -Milliseconds 600; [System.Windows.Forms.SendKeys]::SendWait('second{ENTER}'); $ms = Wait-For { Item 'Travail' 'second.txt' }; Start-Sleep 1; $n = Suivante; T 'renommer un fichier s''annule tant qu''Enclave tourne' ($ms -ge 0 -and $n -like 'Annuler : Renommer « deux*') $n
$j0 = At (Zone 'Jeux'); $j1 = Glisser 'Jeux' 420; Couper; Lancer; $n = Suivante; Annuler; T 'l''action faite après s''annule encore' ($j0 -ne $j1 -and $n -eq 'Annuler : Déplacer « Jeux »' -and (At (Zone 'Jeux')) -eq $j0) "$n ; $(At (Zone 'Jeux'))"
$n = Suivante; Annuler; T 'l''opération sur le fichier ne s''annule plus ; un Ctrl+Z de trop ne change rien' ($n -eq 'Rien à annuler' -and (Test-Path "$Desk\second.txt") -and (Item 'Travail' 'second.txt') -and (At (Zone 'Perso')) -eq $p1) $n
Ranger 'un.txt' 'Travail' 'Jeux'; Rename-Item "$Desk\un.txt" 'premier.txt'; $ms = Wait-For { Item 'Jeux' 'premier.txt' } 6000; Couper; Lancer; Annuler; T 'rangé, renommé dans l''Explorateur, relance, Ctrl+Z : il revient sous son nouveau nom' ($ms -ge 0 -and (Item 'Travail' 'premier.txt')) (Names 'Travail')
Ranger 'premier.txt' 'Travail' 'Jeux'; Couper; Rename-Item "$Desk\premier.txt" 'autre.txt'; Remove-Item "$Desk\trois.txt"; Lancer; Annuler; T 'renommé et effacé pendant l''arrêt : rien ne casse, rien ne disparaît' ((Item 'À trier' 'autre.txt') -and -not (Item 'Perso' 'trois.txt') -and (Zones).Count -eq 5) (Names 'À trier')

Say '# historique plein'
1..52 | ForEach-Object { $z = Zone 'Jeux'; [U]::Click($z.X + 120, $z.Y + 16, 2, $false); Start-Sleep -Milliseconds 500 }; Start-Sleep 1; $n = Suivante; T '52 actions de suite' ($n -like 'Annuler : *rouler « Jeux »') "$n ; $([math]::Round((Get-Item $past).Length / 1KB, 1)) Ko"
$x = Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("Start-Sleep 2; 1..60 | ForEach-Object { Rename-Item `"$Desk\lot `$_.txt`" `"nouveau `$_.txt`" }"))); $h = [U]::Hang((Zone 'Travail').H, 10000)
$ms = Wait-For { @((Config).zones | Where-Object title -eq 'Lot').items -contains "$Desk\nouveau 60.txt" } 8000; T '60 fichiers renommés d''un coup : jamais figée plus de 100 ms' ($h -lt 100 -and $ms -ge 0) ("{0:F0} ms" -f $h); T 'ils gardent leur zone' (@(@((Config).zones | Where-Object title -eq 'Lot').items -like '*nouveau*').Count -eq 60)
Couper; Copy-Item $past C:\plein.br; $avec = @(); $sans = @(); foreach ($k in 1..5) {
  Copy-Item C:\plein.br $past -Force; Start-Enclave; $avec += Wait-For { (Zones).Count -eq 5 } 15000; Start-Sleep 3; if ($k -eq 5) { $n = Suivante; $App.Refresh(); $mo = [math]::Round($App.PrivateMemorySize64 / 1MB) }; Couper
  Remove-Item $past; Start-Enclave; $sans += Wait-For { (Zones).Count -eq 5 } 15000; Start-Sleep 3; Couper }
$a = ($avec | Sort-Object)[2]; $b = ($sans | Sort-Object)[2]; T 'un historique plein ne ralentit pas le démarrage' ($a - $b -lt 150) "médianes $a ms avec, $b ms sans ; $($avec -join ' ') / $($sans -join ' ')"; T 'mémoire sous 120 Mo, historique plein' ($mo -lt 120 -and $n -like 'Annuler : *') "$mo Mo ; $n"

Say '# historique illisible'
[IO.File]::WriteAllBytes($past, [byte[]](1..200)); $c = (Config).zones | ConvertTo-Json -Depth 5; Lancer; $n = Suivante; T 'ignoré : Enclave démarre, les zones n''ont pas bougé' ($n -eq 'Rien à annuler' -and ((Config).zones | ConvertTo-Json -Depth 5) -eq $c -and (Zones).Count -eq 5) $n
$j0 = At (Zone 'Jeux'); $j1 = Glisser 'Jeux' 420; Couper; Lancer; Annuler; T 'il repart à la première action' ($j0 -ne $j1 -and (At (Zone 'Jeux')) -eq $j0) "$j1 / $(At (Zone 'Jeux'))"
T 'aucune erreur notée' (-not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Shot 'fin.png'; Say "$Good réussis, $Bad échec(s)"
