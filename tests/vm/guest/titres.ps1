# Titres des zones : alignement, gras, italique. Mesurés sur l'image, car c'est elle que l'on voit.
. C:\guest\lib.ps1
$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg, C:\Alpha\Sous | Out-Null; Set-Content C:\Alpha\a1.txt a1; Set-Content "$Desk\n1.txt" n1
@"
{"version":1,"welcomed":true,"settings":{"theme":"dark"},"zones":[
{"title":"À trier","isInbox":true,"monitorId":"","dx":40,"dy":40,"w":380,"h":120,"items":[]},
{"title":"Projets","monitorId":"","dx":40,"dy":180,"w":380,"h":120,"items":[]},
{"title":"Alpha","monitorId":"","dx":40,"dy":320,"w":380,"h":160,"folder":"C:\\Alpha"},
{"title":"Dernier mois","monitorId":"","dx":40,"dy":500,"w":380,"h":120,"query":{"folder":"C:\\Alpha","deep":true,"if":{"days":30}}},
{"title":"Un titre bien trop long pour tenir dans une zone aussi étroite","monitorId":"","dx":40,"dy":640,"w":240,"h":120,"items":[]},
{"title":"Onglet un","monitorId":"","dx":40,"dy":780,"w":380,"h":120,"items":[],"group":"11111111-1111-1111-1111-111111111111","front":true},
{"title":"Onglet deux","monitorId":"","dx":40,"dy":780,"w":380,"h":120,"items":[],"group":"11111111-1111-1111-1111-111111111111"}]}
"@ | Set-Content C:\cfg\config.json -Encoding UTF8
Start-Enclave; $ms = Wait-For { (Zones).Count -eq 6 -and (Item 'Alpha' 'a1.txt') } 15000; Start-Sleep 3

# Bords et quantité de texte clair dans la barre de titre, en pixels depuis la gauche ; le début (icône) et la fin (compteurs) peuvent être ignorés.
function Ink($zone, $from = 4, $cut = 4) {
  $w = Zone $zone; $s = $w.W / (Width $zone); $i = New-Object Drawing.Bitmap $w.W, ([int](24 * $s)); $g = [Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($w.X, $w.Y + [int](5 * $s), 0, 0, $i.Size); $a = -1; $b = -1; $n = 0
  for ($x = [int]($from * $s); $x -lt $w.W - $cut * $s; $x++) { for ($y = 0; $y -lt $i.Height; $y++) { $l = $i.GetPixel($x, $y).GetBrightness(); if ($l -gt 0.55) { if ($a -lt 0) { $a = $x }; $b = $x; $n += $l } } }
  $g.Dispose(); $i.Dispose(); [pscustomobject]@{ Left = $a / $s; Right = ($w.W - $b) / $s; Off = (($a + $b) - $w.W) / 2 / $s; Sum = [int]$n; Wide = ($b - $a) / $s }
}
# Pente du texte : proche de zéro s'il est droit, nettement négative s'il est en italique.
function Lean($zone) {
  $w = Zone $zone; $i = New-Object Drawing.Bitmap $w.W, 24; $g = [Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($w.X, $w.Y + 5, 0, 0, $i.Size); $p = @(for ($x = 4; $x -lt $w.W - 4; $x++) { for ($y = 0; $y -lt 24; $y++) { if ($i.GetPixel($x, $y).GetBrightness() -gt 0.55) { , @($x, $y) } } }); $g.Dispose(); $i.Dispose()
  $a = $b = 1e9; $top = ($p | ForEach-Object { $_[1] } | Measure-Object -Minimum -Maximum); $mid = ($top.Minimum + $top.Maximum) / 2; foreach ($q in $p) { if ($q[1] -lt $mid) { $a = [Math]::Min($a, $q[0]) } else { $b = [Math]::Min($b, $q[0]) } }; $b - $a # le P de « Projets » : son bord gauche recule vers le bas
}
function Width($zone) { ((Config).zones | Where-Object title -eq $zone).w }
function Say-Ink($i) { 'gauche {0:F0}, droite {1:F0}, écart au centre {2:F1}, encre {3}, largeur {4:F0}' -f $i.Left, $i.Right, $i.Off, $i.Sum, $i.Wide }
function Choose($names, $shot) { $x = Settings 'Options'; foreach ($n in $names) { $r = Hit $n; Start-Sleep -Milliseconds 700 }; Shot "$shot-reglages.png"; Close-Win (Zones | Where-Object Title -like 'Réglages*'); [U]::Move(1200, 700); Start-Sleep 2; Shot "$shot.png" }

[U]::Move(1200, 700); Start-Sleep 1; Shot '0-defaut.png'; $d = Ink 'Projets'; $droit = Lean 'Projets'; $tab = Ink 'Onglet un'; T 'par défaut : à gauche' ($d.Left -lt 16 -and $d.Sum -gt 0) (Say-Ink $d)
Choose 'Centre' '1-centre'; $p = Ink 'Projets'; T 'centré sur la zone' ([Math]::Abs($p.Off) -le 1.5) (Say-Ink $p); T 'choix enregistré' ((Config).settings.titleAlign -eq 'Center') (Config).settings.titleAlign
$a = Ink 'Alpha' 30; T 'centré aussi avec une icône devant' ([Math]::Abs($a.Off) -le 1.5) (Say-Ink $a); $r = Ink 'Dernier mois' 30 110; T 'et avec un compteur à droite' ([Math]::Abs(($r.Left + $r.Left + $r.Wide) / 2 - 190) -le 1.5) (Say-Ink $r)
$l = Ink 'Un titre bien trop long pour tenir dans une zone aussi étroite'; T 'titre trop long : coupé, sans déborder' ($l.Left -ge 10 -and $l.Right -ge 28) (Say-Ink $l); $t = Ink 'Onglet un'; T 'les onglets ne bougent pas' ($t.Left -eq $tab.Left -and $t.Right -eq $tab.Right) (Say-Ink $t)
$z = Zone 'Projets'; $x = Zone-Menu 'Projets' 'Renommer la zone'; Shot '2-renommer.png'; [Windows.Forms.SendKeys]::SendWait('Nouveau projet{ENTER}'); Start-Sleep 1; [U]::Move(1200, 700); Start-Sleep 2; $p = Ink 'Nouveau projet'; T 'toujours centré après un renommage' ([Math]::Abs($p.Off) -le 1.5 -and $p.Wide -gt 60) (Say-Ink $p)
[U]::Click($z.X + 200, $z.Y + 16, 1, $false); [U]::Keys(0x11, 0x5A); Start-Sleep 1; [U]::Move(1200, 700); Start-Sleep 2; T 'Ctrl+Z rend le nom, pas l''alignement' ((Zone 'Projets') -and (Config).settings.titleAlign -eq 'Center')
Choose 'Droite' '3-droite'; $p = Ink 'Projets'; T 'à droite, avant le bouton d''enroulement' ($p.Right -ge 28 -and $p.Right -le 36) (Say-Ink $p)
Choose 'Gauche', 'Gras' '4-gras'; $g = Ink 'Projets'; T 'gras : plus d''encre, à gauche' ($g.Sum -gt $d.Sum * 1.05 -and $g.Left -lt 16) (Say-Ink $g); $t = Ink 'Onglet un'; T 'les onglets suivent' ($t.Sum -gt $tab.Sum) (Say-Ink $t)
$fonts = @((New-Object Drawing.Text.InstalledFontCollection).Families | ForEach-Object Name); Say "$($fonts.Count) polices : $($fonts -join ', ')"
$x = Settings 'Options'; $f = Like (Zones | Where-Object Title -like 'Réglages*') 'Police : *'; T 'police d''Enclave au départ' ($f.Name -eq 'Police : Police d''Enclave') $f.Name; [U]::Click($f.Cx, $f.Cy, 1, $false); Start-Sleep 1; Shot '9-polices.png'
[Windows.Forms.SendKeys]::SendWait('cour'); Start-Sleep -Milliseconds 400; Shot '9b-polices-cour.png'; [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 1; T 'taper le début du nom puis Entrée choisit la police' ((Config).settings.titleFont -eq 'Courier New') (Config).settings.titleFont
$f = Like (Zones | Where-Object Title -like 'Réglages*') 'Police : *'; [U]::Click($f.Cx, $f.Cy, 1, $false); Start-Sleep 1; Shot '9c-polices-reouverte.png'; [U]::Keys(0x1B); Start-Sleep -Milliseconds 500; Close-Win (Zones | Where-Object Title -like 'Réglages*'); [U]::Move(1200, 700); Start-Sleep 2; Shot '9d-courier.png'
$k = Ink 'Projets'; T 'la police se voit dans les titres' ($k.Wide -gt $g.Wide + 3) (Say-Ink $k); $x = Settings 'Options'; $x = Pick 'Police' 'Police d''Enclave'; Close-Win (Zones | Where-Object Title -like 'Réglages*'); [U]::Move(1200, 700); Start-Sleep 2; $k = Ink 'Projets'; T 'retour à la police d''Enclave' ($null -eq (Config).settings.titleFont -and $k.Wide -eq $g.Wide) (Say-Ink $k)
Choose 'Gras', 'Italique' '5-italique'; $c = (Config).settings; $l = Lean 'Projets'; T 'italique seul, et penché à l''écran' ($c.titleItalic -and -not $c.titleBold -and $l -le $droit - 1) "décalage du P : $droit droit, $l en italique"; $k0 = Ink 'Projets'; $x = Settings 'Options'; $x = Pick 'Police' 'Wingdings'; Close-Win (Zones | Where-Object Title -like 'Réglages*'); [U]::Move(1200, 700); Start-Sleep 2; $k = Ink 'Projets'; T 'police de dessins : le titre reste lisible' ((Config).settings.titleFont -eq 'Wingdings' -and $k.Sum -eq $k0.Sum) (Say-Ink $k); $x = Settings 'Options'; $x = Pick 'Police' 'Police d''Enclave'; Close-Win (Zones | Where-Object Title -like 'Réglages*'); Choose 'Gras', 'Centre' '6-tout'; Stop-Process -Id $App.Id -Force; Start-Sleep 2; $j = Get-Content C:\cfg\config.json -Raw -Encoding UTF8; [IO.File]::WriteAllText('C:\cfg\config.json', $j.Replace('"titleBold"', '"titleFont": "Police absente", "titleBold"')); Start-Enclave; $ms = Wait-For { (Zones).Count -eq 6 } 15000; Start-Sleep 3; Shot '7-relance.png'
$c = (Config).settings; $p = Ink 'Projets'; T 'tout est relu après un arrêt forcé, police absente comprise' ($c.titleFont -eq 'Police absente' -and $c.titleItalic -and $c.titleBold -and [Math]::Abs($p.Off) -le 2) (Say-Ink $p); Start-Sleep 20; $u = [U]::Cycles($App); Start-Sleep 20; $pc = ([U]::Cycles($App) - $u) / 20 / 3.2e7; T 'au repos, rien ne tourne' ($pc -lt 0.5) ("{0:F2} % d'un cœur" -f $pc)
$z = Zone 'À trier'; [U]::Click($z.X + 120, $z.Y + 16, 1, $true); Start-Sleep 1; $e = $null; foreach ($w in [U]::Of($App.Id) | Where-Object Visible) { $e = Like $w 'Supprimer la zone'; if ($e) { break } }; 1..8 | ForEach-Object { [U]::Move($e.Cx - 16 + 2 * $_, $e.Cy); Start-Sleep -Milliseconds 40 }; Start-Sleep 2; Shot '10-infobulle.png'
T 'infobulle de « À trier » : dit pourquoi elle ne se supprime pas, et se montre bien que l''entrée soit grisée' (-not $e.E.Current.IsEnabled -and @([U]::Of($App.Id) | Where-Object { $_.Visible -and (Like $_ 'Cette zone montre tout*') }).Count -gt 0) $e.E.Current.HelpText; [U]::Keys(0x1B); Start-Sleep 1
$z = Zone 'Projets'; $x = Zone-Menu 'Projets' 'Supprimer la zone'; T 'zone supprimée' (-not (Zone 'Projets')); $z2 = Zone 'Alpha'; [U]::Drag($z2.X + 200, $z2.Y + 16, $z2.X + 700, $z2.Y + 116, 15, 100); Start-Sleep 1; $la = At (Zone 'Alpha'); Stop-Process -Id $App.Id -Force; Start-Sleep 2; Start-Enclave; $ms = Wait-For { (Zones).Count -eq 5 } 15000; Start-Sleep 3
$r = Settings 'Dispositions'; $k = Like $r '*Supprimer la zone*Projets*'; [U]::Click($k.Cx, $k.Cy, 1, $false); Start-Sleep 1; Shot '11-remettre.png'; $x = Hit 'Remettre la zone supprimée : Projets'; $ms = Wait-For { Zone 'Projets' }; Start-Sleep 1
T 'après une relance, la zone supprimée revient à sa place' ($ms -ge 0 -and (At (Zone 'Projets')) -eq (At $z)) (At (Zone 'Projets')); T 'les autres zones n''ont pas bougé' ((At (Zone 'Alpha')) -eq $la -and $la -ne (At $z2)) $la; Shot '12-remise.png'; Close-Win (Zones | Where-Object Title -like 'Réglages*')
$z = Zone 'Projets'; [U]::Click($z.X + 200, $z.Y + 16, 1, $false); [U]::Keys(0x11, 0x5A); Start-Sleep 1; T 'et Ctrl+Z annule ce retour' (-not (Zone 'Projets'))
Choose 'Clair' '8-clair'; T 'Enclave a survécu, aucune erreur notée' (-not $App.HasExited -and -not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Say "$Good réussis, $Bad échec(s)"
