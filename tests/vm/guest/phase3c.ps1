# Phase 3, troisième partie : sélection au rectangle, dépôt sur un dossier, ordre des onglets, dossier parent libre.
. C:\guest\lib.ps1
$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg, C:\Cible, C:\Grand, C:\Racine\Projets\Client, C:\Racine\Projets\Archives, "$Desk\Archives" | Out-Null
1..120 | ForEach-Object { Set-Content ('C:\Grand\f{0:D3}.txt' -f $_) $_ }; Set-Content C:\Racine\Projets\a.txt a; Set-Content C:\Racine\Projets\Client\contrat.txt c
1..6 | ForEach-Object { Set-Content "$Desk\n$_.txt" $_ }; $l = (New-Object -ComObject WScript.Shell).CreateShortcut("$Desk\Vers cible.lnk"); $l.TargetPath = 'C:\Cible'; $l.Save()
$k = @('Archives', 'n1.txt', 'n2.txt', 'n3.txt', 'n4.txt', 'n5.txt', 'n6.txt', 'Vers cible.lnk' | ForEach-Object { '"' + "$Desk\$_".Replace('\', '\\') + '"' }) -join ','
@"
{"version":1,"welcomed":true,"settings":{"theme":"dark"},"zones":[
{"title":"À trier","isInbox":true,"monitorId":"","dx":40,"dy":40,"w":420,"h":300,"items":[]},
{"title":"Bureau","monitorId":"","dx":600,"dy":40,"w":420,"h":400,"items":[$k]},
{"title":"Grand","monitorId":"","dx":1200,"dy":40,"w":420,"h":300,"folder":"C:\\Grand"},
{"title":"Projets","monitorId":"","dx":1200,"dy":400,"w":420,"h":300,"folder":"C:\\Racine\\Projets"},
{"title":"Un","monitorId":"","dx":40,"dy":500,"w":420,"h":260,"items":[],"group":"11111111-1111-1111-1111-111111111111","front":true},
{"title":"Deux","monitorId":"","dx":40,"dy":500,"w":420,"h":260,"items":[],"group":"11111111-1111-1111-1111-111111111111"},
{"title":"Trois","monitorId":"","dx":40,"dy":500,"w":420,"h":260,"items":[],"group":"11111111-1111-1111-1111-111111111111"}]}
"@ | Set-Content C:\cfg\config.json -Encoding UTF8
Start-Enclave; $ms = Wait-For { (Zones).Count -eq 5 -and (Items (Zone 'Bureau')).Count -eq 8 -and (Items (Zone 'Grand')).Count -ge 20 -and (Item 'Projets' 'Client') } 15000; Start-Sleep 3; Shot '1-depart.png'
function Glide($x, $y, $x2, $y2) { [U]::Move($x, $y); Start-Sleep -Milliseconds 120; [U]::Down($false); Start-Sleep -Milliseconds 80; 1..15 | ForEach-Object { [U]::Move($x + ($x2 - $x) * $_ / 15, $y + ($y2 - $y) * $_ / 15); Start-Sleep -Milliseconds 16 }; Start-Sleep -Milliseconds 250 }
function Undo-In($zone) { $z = Zone $zone; [U]::Click($z.X + $z.W - 14, $z.Y + $z.Ht - 16, 1, $false); [U]::Keys(0x11, 0x5A); Start-Sleep 1 }

Say '# sélection au rectangle'
$z = Zone 'Bureau'; $n1 = Item 'Bureau' 'n1.txt'; $n3 = Item 'Bureau' 'n3.txt'; $n4 = Item 'Bureau' 'n4.txt'; $n5 = Item 'Bureau' 'n5.txt'; $bas = $z.Y + $z.Ht - 20; $droite = $z.X + $z.W - 14
Glide $droite $bas ($n3.Cx) ($n3.Cy); Shot '2-rectangle.png'; [U]::Up($false); Start-Sleep -Milliseconds 400; $s = Chosen 'Bureau'
$attendu = Items (Zone 'Bureau') | Where-Object { $_.Cx -ge $n3.Cx -and $_.Cy -ge $n3.Cy } | ForEach-Object Name; T 'un rectangle sélectionne ce qu''il touche' ($s.Count -ge 2 -and ($s -join ',') -eq ($attendu -join ',')) "$($s -join ', ') / attendu $($attendu -join ', ')"
[U]::Hold(0x11, $true); Glide $droite $bas ($n1.Cx) ($n3.Cy + 60); [U]::Up($false); [U]::Hold(0x11, $false); Start-Sleep -Milliseconds 400; $s2 = Chosen 'Bureau'; $touche = Items (Zone 'Bureau') | Where-Object { $_.Cx -ge $n1.Cx -and $_.Cy -gt $n3.Cy } | ForEach-Object Name
$attendu = Items (Zone 'Bureau') | ForEach-Object Name | Where-Object { ($s -contains $_) -xor ($touche -contains $_) }; T 'avec Ctrl, le rectangle inverse la sélection' (($s2 -join ',') -eq ($attendu -join ',')) "$($s2 -join ', ') / attendu $($attendu -join ', ')"
Glide $droite $bas ($n1.Cx) ($n1.Cy); $pendant = (Chosen 'Bureau').Count; [U]::Keys(0x1B); Start-Sleep -Milliseconds 300; $apres = (Chosen 'Bureau').Count; [U]::Up($false); Start-Sleep -Milliseconds 300; T 'Échap abandonne le rectangle' ($pendant -gt 2 -and $apres -eq 0) "$pendant pendant, $apres après"
Glide $droite $bas ($n3.Cx) ($n3.Cy); [U]::Up($false); [U]::Click($droite, $bas, 1, $false); Start-Sleep -Milliseconds 300; T 'un clic dans le vide désélectionne' ((Chosen 'Bureau').Count -eq 0)
$z = Zone 'Grand'; $vus = @(Items $z | Where-Object { $_.Cy -lt $z.Y + $z.Ht }).Count; $x = $z.X + $z.W - 22; Glide $x ($z.Y + 60) ($z.X + 60) ($z.Y + $z.Ht + 50); Start-Sleep 4; Shot '3-defile.png'; $n = (Chosen 'Grand').Count; [U]::Up($false); T 'dépasser le bas fait défiler et continue la sélection' ($n -gt $vus + 10) "$n sélectionnés, $vus visibles au départ"
[U]::Keys(0x1B); $x = Zone-Menu 'Grand' 'Affichage' 'Liste'; Start-Sleep 1; $z = Zone 'Grand'; T 'la vue liste reste utilisable' ((Items $z).Count -gt 5)

Say '# dépôt sur un dossier'
$i = Item 'Bureau' 'n1.txt'; $d = Item 'Bureau' 'Archives'; Glide $i.Cx $i.Cy $d.Cx $d.Cy; Shot '4-sur-dossier.png'; [U]::Up($false); $ms = Wait-For { Test-Path "$Desk\Archives\n1.txt" }; Start-Sleep 1; T 'lâcher un fichier sur un dossier l''y range vraiment' ($ms -ge 0 -and -not (Test-Path "$Desk\n1.txt") -and -not (Item 'Bureau' 'n1.txt')) "$ms ms ; $(Names 'Bureau')"
Undo-In 'Bureau'; $ms = Wait-For { (Test-Path "$Desk\n1.txt") -and (Item 'Bureau' 'n1.txt') }; T 'Ctrl+Z le remet à sa place' ($ms -ge 0 -and (Names 'Bureau') -like 'Archives, n1.txt, n2.txt*') (Names 'Bureau')
$i = Item 'Bureau' 'n5.txt'; $d = Item 'Bureau' 'Archives'; Glide $i.Cx $i.Cy ([int]$d.X + 6) $d.Cy; [U]::Up($false); Start-Sleep 1; T 'lâcher au bord du dossier range à côté' ((Test-Path "$Desk\n5.txt") -and (Names 'Bureau') -like 'n5.txt, Archives*') (Names 'Bureau')
$i = Item 'Bureau' 'n2.txt'; $d = Item 'Bureau' 'Vers cible'; Glide $i.Cx $i.Cy $d.Cx $d.Cy; [U]::Up($false); $ms = Wait-For { Test-Path C:\Cible\n2.txt }; T 'un raccourci vers un dossier reçoit aussi' ($ms -ge 0 -and -not (Test-Path "$Desk\n2.txt")) "$ms ms"; Start-Sleep 1; Undo-In 'Bureau'; T 'Ctrl+Z aussi' ((Test-Path "$Desk\n2.txt") -and -not (Test-Path C:\Cible\n2.txt))
$i = Item 'Bureau' 'n3.txt'; $d = Item 'À trier' 'Corbeille'; Glide $i.Cx $i.Cy $d.Cx $d.Cy; [U]::Up($false); $ms = Wait-For { -not (Test-Path "$Desk\n3.txt") }; T 'lâcher sur la Corbeille y met le fichier' ($ms -ge 0) "$ms ms"; Start-Sleep 1; Undo-In 'Bureau'; $ms = Wait-For { Test-Path "$Desk\n3.txt" }; T 'Ctrl+Z l''en ressort' ($ms -ge 0) "$ms ms"
$d = Item 'Bureau' 'Archives'; Glide $d.Cx $d.Cy ($d.Cx + 12) ($d.Cy + 12); [U]::Up($false); Start-Sleep 1; T 'un dossier lâché sur lui-même ne bouge pas' ((Test-Path "$Desk\Archives") -and @(Get-ChildItem "$Desk\Archives").Count -eq 0 -and [U]::Class('#32770').Count -eq 0)
$i = Item 'Projets' 'a.txt'; $d = Item 'Projets' 'Archives'; [U]::Move($i.Cx, $i.Cy); [U]::Hold(0x11, $true); Glide $i.Cx $i.Cy $d.Cx $d.Cy; [U]::Up($false); [U]::Hold(0x11, $false); $ms = Wait-For { Test-Path C:\Racine\Projets\Archives\a.txt }; T 'avec Ctrl, une zone-dossier copie dans son sous-dossier' ($ms -ge 0 -and (Test-Path C:\Racine\Projets\a.txt)) "$ms ms"

Say '# ordre des onglets'
function Order-Of { $c = Config; @($c.zones | Where-Object group | ForEach-Object title) -join ',' }
$g = Zone 'Un'; $a = El $g 'Un'; $b = El $g 'Trois'; $lieu = At $g; Glide $a.Cx $a.Cy ($b.Cx + 10) $b.Cy; Shot '5-onglet.png'; [U]::Up($false); Start-Sleep 2; T 'tirer un onglet dans sa barre change son rang' ((Order-Of) -eq 'Deux,Trois,Un' -and (At (Zone 'Un')) -eq $lieu -and (El (Zone 'Un') 'Un').Cx -gt (El (Zone 'Un') 'Trois').Cx) (Order-Of)
Undo-In 'Un'; Start-Sleep 1; T 'Ctrl+Z rend l''ordre' ((Order-Of) -eq 'Un,Deux,Trois') (Order-Of)
$b = El (Zone 'Un') 'Deux'; [U]::Click($b.Cx, $b.Cy, 1, $false); Start-Sleep 1; [U]::Keys(0x11, 0x5A); Start-Sleep 1; $g = Zones | Where-Object { $_.Title -in 'Un', 'Deux', 'Trois' }; $b = El $g 'Trois'; [U]::Click($b.Cx, $b.Cy, 1, $false); $ms = Wait-For { Zone 'Trois' }; T 'après une annulation, un onglet s''ouvre toujours' ($ms -ge 0); $b = El (Zone 'Trois') 'Un'; [U]::Click($b.Cx, $b.Cy, 1, $false); Start-Sleep 1
$g = Zone 'Un'; $a = El $g 'Un'; $b = El $g 'Deux'; Glide $a.Cx $a.Cy ($b.Cx + 10) $b.Cy; [U]::Keys(0x1B); Start-Sleep -Milliseconds 300; [U]::Up($false); Start-Sleep 1; T 'Échap abandonne' ((Order-Of) -eq 'Un,Deux,Trois' -and (El (Zone 'Un') 'Un').Cx -lt (El (Zone 'Un') 'Deux').Cx) (Order-Of)
$g = Zone 'Un'; [U]::Click($g.X + 380, $g.Y + 240, 1, $false); [U]::Keys(0x11, 0x10, 0x22); Start-Sleep 2; $o1 = Order-Of; [U]::Keys(0x11, 0x10, 0x21); Start-Sleep 2; T 'Ctrl+Maj+Page déplace l''onglet affiché' ($o1 -eq 'Deux,Un,Trois' -and (Order-Of) -eq 'Un,Deux,Trois') "$o1 puis $(Order-Of)"

Say '# dossier parent libre'
$i = Item 'Projets' 'Client'; [U]::Click($i.Cx, $i.Cy, 2, $false); $ms = Wait-For { Item 'Projets' 'contrat.txt' }; Start-Sleep 1
$Error.Clear(); Rename-Item C:\Racine Racine2; $ms = Wait-For { Shows (Zone 'Projets') 'Dossier introuvable*' } 15000; T 'renommer le dossier parent est permis, la zone suit' ($Error.Count -eq 0 -and $ms -ge 0) "$ms ms $($Error -join ' ')"
$Error.Clear(); Rename-Item C:\Racine2 Racine; $ms = Wait-For { Item 'Projets' 'contrat.txt' } 15000; T 'le nom revenu, la zone aussi' ($Error.Count -eq 0 -and $ms -ge 0) "$ms ms"
1..30 | ForEach-Object { Set-Content "C:\Racine\Projets\Client\r$_.txt" $_ }; $ms = Wait-For { Item 'Projets' 'r30.txt' }; T 'les nouveaux fichiers sont toujours vus' ($ms -ge 0) "$ms ms"; Start-Sleep 1
$e = (New-Object -ComObject Shell.Application).NameSpace('C:\').ParseName('Racine'); $Error.Clear(); $e.Name = 'Racine3'; Start-Sleep 1; T 'permis aussi par l''Explorateur, après des changements' ((Test-Path C:\Racine3) -and -not (Test-Path C:\Racine)) "$Error"; Rename-Item C:\Racine3 Racine; $ms = Wait-For { Item 'Projets' 'r30.txt' } 15000
Start-Sleep 1; $Error.Clear(); Remove-Item C:\Racine -Recurse -Force; T 'effacer le dossier parent est permis' ($Error.Count -eq 0 -and -not (Test-Path C:\Racine)) "$Error"
T 'Enclave a survécu, aucune erreur notée' (-not $App.HasExited -and -not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Shot 'fin.png'; Say "$Good réussis, $Bad échec(s)"
