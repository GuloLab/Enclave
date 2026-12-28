# Phase 3, seconde partie : contextes et historique visuel.
. C:\guest\lib.ps1
$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg, C:\Outils | Out-Null; Copy-Item (Get-Command powershell).Source C:\Outils\atelier.exe
'un.txt', 'deux.txt', 'trois.txt' | ForEach-Object { Set-Content "$Desk\$_" $_ }; $d = $Desk -replace '\\', '\\'
@"
{"version":1,"welcomed":true,"settings":{"theme":"light"},"zones":[
{"title":"À trier","isInbox":true,"monitorId":"","dx":40,"dy":40,"w":420,"h":300,"items":[]},
{"title":"Travail","monitorId":"","dx":500,"dy":40,"w":420,"h":300,"items":["$d\\un.txt"]},
{"title":"Perso","monitorId":"","dx":960,"dy":40,"w":420,"h":300,"items":["$d\\deux.txt"]},
{"title":"Jeux","monitorId":"","dx":1420,"dy":40,"w":420,"h":300,"items":["$d\\trois.txt"]}]}
"@ | Set-Content C:\cfg\config.json -Encoding UTF8
Start-Enclave; $ms = Wait-For { (Zones).Count -eq 4 } 15000; Start-Sleep 3; T 'départ' ($ms -ge 0)
function State { $j = Zone 'Jeux'; "Travail $([bool](Zone 'Travail')), Perso $([bool](Zone 'Perso')), Jeux $(if ($j.Ht -lt 80) { 'enroulée' } else { 'ouverte' }), $((Zones | Where-Object Title -ne 'Réglages d''Enclave').Count) zones" }
$libre = 'Travail False, Perso True, Jeux ouverte, 3 zones'; $actif = 'Travail True, Perso False, Jeux enroulée, 3 zones'; $sans = 'Travail True, Perso True, Jeux ouverte, 4 zones'

Say '# contextes'
$r = Settings 'Contextes'; Shot '1-contextes-vide.png'; T 'page vide expliquée' (Shows $r 'Aucun contexte*'); T 'ajouter' (Hit 'Ajouter un contexte'); Start-Sleep 1; T 'contexte vide : la page le dit' (Shows $r 'Choisissez au moins une condition*')
Type-In $r 'Application utilisée' 'atelier'; T 'éteint tant qu''on ne coche pas' ((Shows $r 'Cochez*Actif*') -and -not (Config).contexts[0].on -and (State) -eq $sans) (State)
$x = Pick 'Travail' 'Visible seulement là'; $x = Pick 'Perso' 'La cacher'; $x = Pick 'Jeux' 'L''enrouler'; T 'rien ne bouge encore' ((State) -eq $sans) (State); Shot '2-contexte-rempli.png'
$place = At (Zone 'Travail'); $x = Hit 'Actif : Contexte 1'; Start-Sleep 1; T 'coché : en attente, « Travail » attend son moment' ((Shows $r 'En attente.') -and (State) -eq $libre) (State); Close-Win $r
$avant = (Config).zones | ConvertTo-Json -Depth 5; $c = Cover 'C:\Outils\atelier.exe'; $ms = Wait-For { (State) -eq $actif } 6000; Shot '3-contexte-actif.png'; T 'l''application au premier plan déclenche le contexte' ($ms -ge 0) "$ms ms ; $(State)"; T 'les zones gardent leur place' ((At (Zone 'Travail')) -eq $place) "$place / $(At (Zone 'Travail'))"
[U]::Keys(0x5B, 0x44); Start-Sleep 3; T 'aller sur le bureau ne termine pas le contexte' ((State) -eq $actif) (State); $j = Zone 'Jeux'; $x = El $j 'Dérouler'; [U]::Click($j.X + 120, $j.Y + 16, 1, $false); $ms = Wait-For { (Zone 'Jeux').Ht -gt 200 }; T 'une zone enroulée par le contexte s''ouvre un moment' ($ms -ge 0) "$ms ms"; [U]::Move(60, 900); $ms = Wait-For { (Zone 'Jeux').Ht -lt 80 }; T 'puis se referme' ($ms -ge 0) "$ms ms"
[U]::Keys(0x5B, 0x10, 0x45); $ms = Wait-For { (Zone 'Perso') -and (Zone 'Travail') -and (Zone 'Jeux').Ht -gt 200 }; Start-Sleep 1; Shot '4-peek.png'; T 'Peek montre tout' ($ms -ge 0) "$ms ms"; [U]::Keys(0x1B); $ms = Wait-For { (State) -eq $actif }; T 'fermer Peek rend le contexte' ($ms -ge 0) (State)
T 'rien d''écrit dans les zones' (((Config).zones | ConvertTo-Json -Depth 5) -eq $avant); $c | Stop-Process -Force; $ms = Wait-For { (State) -eq $libre } 6000; T 'l''application fermée, tout revient' ($ms -ge 0) "$ms ms ; $(State)"
$z = Zone 'À trier'; [U]::Click($z.X + 200, $z.Y + 280, 1, $false); [U]::Keys(0x11, 0x5A); $ms = Wait-For { (State) -eq $sans }; T 'Ctrl+Z éteint le contexte' ($ms -ge 0) (State)
[U]::Keys(0x5B, 0x11, 0x44); Start-Sleep 3; [U]::Keys(0x5B, 0x11, 0x25); Start-Sleep 2; $r = Settings 'Contextes'; Type-In $r 'Application utilisée' '{DEL}'; $x = Hit 'Bureau virtuel : Peu importe'; Start-Sleep 1; Shot '5-bureaux.png'; T 'les bureaux virtuels sont proposés' (Hit 'Bureau 2'); Start-Sleep 1; $x = Hit 'Actif : Contexte 1'; Start-Sleep 1; Close-Win $r; T 'bureau 1 : contexte en attente' ((State) -eq $libre) (State)
[U]::Keys(0x5B, 0x11, 0x27); $ms = Wait-For { (State) -eq $actif } 6000; Shot '6-bureau-2.png'; T 'bureau 2 : contexte en cours' ($ms -ge 0) "$ms ms ; $(State)"; [U]::Keys(0x5B, 0x11, 0x25); $ms = Wait-For { (State) -eq $libre } 6000; T 'retour au bureau 1 : tout revient' ($ms -ge 0) "$ms ms ; $(State)"
$r = Settings 'Contextes'; $x = Pick 'Bureau virtuel' 'Peu importe'; $x = Pick 'Écrans' 'Un seul écran'; Start-Sleep 1; T 'un seul écran : en cours' ((State) -eq $actif -and (Shows $r 'En cours.')) (State); Close-Win $r
Stop-Process -Id $App.Id -Force; Start-Sleep 2; Start-Enclave; $ms = Wait-For { (State) -eq $actif } 15000; T 'relu après un arrêt forcé' ($ms -ge 0) "$ms ms ; $(State)"; Start-Sleep 2; $r = Settings 'Contextes'; $x = Hit 'Supprimer le contexte Contexte 1'; Start-Sleep 1; T 'supprimé : tout revient' ((State) -eq $sans -and (Shows $r 'Aucun contexte*')) (State)

Say '# historique visuel'
$x = Hit 'Dispositions'; Start-Sleep 1; Type-In $r 'Nom de la disposition' 'Bureau rangé'; if (-not (Like $r 'Bureau rangé, *')) { $x = Hit 'Enregistrer'; Start-Sleep 1 }; T 'enregistrée, visible dans la frise' ($null -ne (Like $r 'Bureau rangé, *')) (Like $r 'Bureau rangé, *').Name; Close-Win $r
$w0 = Zone 'Perso'; [U]::Drag($w0.X + 120, $w0.Y + 16, $w0.X + 220, $w0.Y + 416, 15, 100); Start-Sleep 1; $x = Zone-Menu 'Jeux' 'Supprimer la zone'; $w1 = Zone 'Perso'; T 'la disposition change' ((At $w0) -ne (At $w1) -and -not (Zone 'Jeux')) "$(At $w0) / $(At $w1)"
$r = Settings 'Dispositions'; Shot '7-frise.png'; T 'l''enregistrement automatique d''avant la suppression y est' ($null -ne (Like $r 'Avant*Supprimer*'))
$c = Like $r 'Bureau rangé, *'; [U]::Click($c.Cx, $c.Cy, 1, $false); Start-Sleep 1; Shot '8-apercu.png'; T 'un clic : l''aperçu dit ce qui changerait' (Shows $r 'Zones : 4*Reviendrait : Jeux.*taille : 1*'); T 'et rien ne change' ((At (Zone 'Perso')) -eq (At $w1) -and -not (Zone 'Jeux'))
$c = Like $r 'Bureau rangé, *'; [U]::Click($c.Cx, $c.Cy, 1, $false); $ms = Wait-For { (Zone 'Jeux') -and (At (Zone 'Perso')) -eq (At $w0) }; T 'un second clic restaure' ($ms -ge 0) "$ms ms"; Start-Sleep 1; [U]::Click($r.X + 300, $r.Y + 12, 1, $false); [U]::Keys(0x11, 0x5A); $ms = Wait-For { -not (Zone 'Jeux') -and (At (Zone 'Perso')) -eq (At $w1) }; T 'Ctrl+Z revient en arrière' ($ms -ge 0) "$ms ms"
Start-Sleep 1; $c = Like $r 'Bureau rangé, *'; $c.E.SetFocus(); Start-Sleep -Milliseconds 300; [U]::Keys(0x20); Start-Sleep -Milliseconds 500; [U]::Keys(0x0D); $ms = Wait-For { (Zone 'Jeux') -and (At (Zone 'Perso')) -eq (At $w0) }; T 'au clavier : Espace montre, Entrée restaure' ($ms -ge 0) "$ms ms"
Set-Content (Get-ChildItem C:\cfg\instantanes -Filter '*Bureau rang*').FullName '{abime'; $x = Hit 'Options'; $x = Hit 'Dispositions'; Start-Sleep 1; $c = Like $r 'Bureau rangé, *'; [U]::Click($c.Cx, $c.Cy, 1, $false); Start-Sleep 1; T 'disposition illisible : la page le dit' (Shows $r 'Cette disposition est illisible*'); Shot '9-illisible.png'; Close-Win $r
T 'aucune erreur notée' (-not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Shot 'fin.png'; Say "$Good réussis, $Bad échec(s)"
