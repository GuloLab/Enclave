# Images de la page d'accueil et du site : un bureau de démonstration, entièrement fictif, en clair et en sombre. Exemple : ..\Test.ps1 captures -Out C:\resultats
# Fond d'écran, photos et icônes de documents sont dessinés ici : aucune image d'un tiers.
. C:\guest\lib.ps1
$ecran = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $script:Cfg = 'C:\cfg'; $corbeille = '::{645FF040-5081-101B-9F08-00AA002F954E}'
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class Fond { [DllImport("user32", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(uint a, uint b, string c, uint d); [DllImport("shell32")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b); [DllImport("user32")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool r); }'

function Teinte($a, $b, $t) { [Drawing.Color]::FromArgb([int]($a.R + ($b.R - $a.R) * $t), [int]($a.G + ($b.G - $a.G) * $t), [int]($a.B + ($b.B - $a.B) * $t)) }
function Paysage($file, $w, $h, $haut, $bas, $terre, $graine, $soleil = 0.72) {
  $haut, $bas, $terre = $haut, $bas, $terre | ForEach-Object { [Drawing.ColorTranslator]::FromHtml($_) }; $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode = 'AntiAlias'
  $f = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Rectangle 0, 0, $w, $h), $haut, $bas, 90; $g.FillRectangle($f, 0, 0, $w, $h)
  $r = $h * 0.09; $g.FillEllipse((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(200, 255, 244, 226))), [single]($w * $soleil - $r), [single]($h * 0.34 - $r), [single]($r * 2), [single]($r * 2))
  foreach ($k in 0..4) { $p = New-Object 'Collections.Generic.List[Drawing.PointF]'; $p.Add((New-Object Drawing.PointF 0, $h)); $base = $h * (0.5 + 0.105 * $k); $amp = $h * (0.12 - 0.014 * $k)
    for ($x = 0; $x -le $w + 8; $x += 8) { $u = $x / $h; $y = $base - $amp * ([math]::Sin($u * (1.7 + $k * 0.5) + $graine + $k * 2.1) * 0.6 + [math]::Sin($u * (4.1 + $k) + $graine * 1.7 + $k) * 0.28); $p.Add((New-Object Drawing.PointF ([single]$x), ([single]$y))) }
    $p.Add((New-Object Drawing.PointF ($w + 8), $h)); $g.FillPolygon((New-Object Drawing.SolidBrush (Teinte $bas $terre (0.3 + 0.17 * $k))), $p.ToArray()) }
  $g.Dispose(); $b.Save($file); $b.Dispose()
}
# Icône d'un type de document : une page, un bandeau de couleur, un motif. Un vrai PC montre celles de ses logiciels.
function Page-Icone($ext, $couleur, $motif) {
  $c = [Drawing.ColorTranslator]::FromHtml($couleur); $b = New-Object Drawing.Bitmap 256, 256; $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode = 'AntiAlias'; $p = New-Object Drawing.Drawing2D.GraphicsPath
  $p.AddLines([Drawing.PointF[]]@((New-Object Drawing.PointF 44, 14), (New-Object Drawing.PointF 156, 14), (New-Object Drawing.PointF 212, 70), (New-Object Drawing.PointF 212, 242), (New-Object Drawing.PointF 44, 242))); $p.CloseFigure()
  $g.FillPath([Drawing.Brushes]::White, $p); $g.DrawPath((New-Object Drawing.Pen ([Drawing.Color]::FromArgb(150, 150, 165)), 5), $p); $s = New-Object Drawing.SolidBrush $c; $g.FillRectangle($s, 47, 186, 162, 53)
  switch ($motif) { 'lignes' { 88, 114, 140 | ForEach-Object { $g.FillRectangle($s, 70, $_, 116, 11) } } 'grille' { foreach ($x in 70, 112, 154) { foreach ($y in 84, 116, 148) { $g.FillRectangle($s, $x, $y, 34, 22) } } } 'barres' { $g.FillRectangle($s, 76, 130, 26, 40); $g.FillRectangle($s, 115, 104, 26, 66); $g.FillRectangle($s, 154, 82, 26, 88) } }
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); $o = $m.ToArray(); $f = "C:\icones\$ext.ico"; $w = New-Object IO.BinaryWriter ([IO.File]::Create($f)); 0, 1, 1 | ForEach-Object { $w.Write([uint16]$_) }; 0, 0, 0, 0 | ForEach-Object { $w.Write([byte]$_) }; $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$o.Length); $w.Write([uint32]22); $w.Write($o); $w.Close()
  $k = "HKCU:\Software\Classes\Demo.$ext"; New-Item "$k\DefaultIcon" -Force | Set-ItemProperty -Name '(default)' -Value $f; New-Item "HKCU:\Software\Classes\.$ext" -Force | Set-ItemProperty -Name '(default)' -Value "Demo.$ext"
  if ($ext -eq 'pdf') { New-Item 'HKCU:\Software\Classes\MSEdgePDF\DefaultIcon' -Force | Set-ItemProperty -Name '(default)' -Value $f }   # Edge est choisi d'office pour les PDF
}
function Fichier($path, $jours = 0, $taille = 24KB) { $b = New-Object byte[] $taille; (New-Object Random $path.GetHashCode()).NextBytes($b); [IO.File]::WriteAllBytes($path, $b); $f = Get-Item $path; $f.CreationTime = $f.LastWriteTime = (Get-Date).AddDays(-$jours) }

Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\PushNotifications ToastEnabled 0 -Type DWord
New-Item -ItemType Directory C:\cfg, C:\icones, C:\out\images, 'C:\Projets\Site web', C:\Projets\Jardin, C:\Projets\Livre, C:\Reçus, "$Desk\Clients", "$Desk\Vacances 2027" | Out-Null
Page-Icone 'docx' '#3B6FD4' 'lignes'; Page-Icone 'xlsx' '#2E9E6B' 'grille'; Page-Icone 'pptx' '#D9743A' 'barres'; Page-Icone 'txt' '#7C8398' 'lignes'; Page-Icone 'pdf' '#C9414B' 'lignes'; [Fond]::SHChangeNotify(0x8000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
Paysage 'C:\fond.png' $ecran.Width $ecran.Height '#2E2A6B' '#F0A58F' '#1B1B3F' 1.3 0.385; [void][Fond]::SystemParametersInfo(20, 0, 'C:\fond.png', 3)
$photos = [ordered]@{ 'Lac' = '#7FB4E8', '#E6F1F7', '#1F4E63', 0.4; 'Montagne' = '#5B7FC7', '#F4D9C6', '#2B3558', 2.2; 'Dunes' = '#F2B26B', '#FBE6C4', '#8A4B23', 3.7; 'Forêt' = '#9CCBB0', '#EAF5E4', '#173F2B', 5.1; 'Aube' = '#5A3F86', '#F7B4A0', '#2A1B45', 0.9; 'Fjord' = '#8AA6B8', '#DDE8EC', '#24404F', 4.4 }
foreach ($n in $photos.Keys) { $v = $photos[$n]; Paysage "$Desk\$n.png" 900 640 $v[0] $v[1] $v[2] $v[3]; (Get-Item "$Desk\$n.png").CreationTime = (Get-Item "$Desk\$n.png").LastWriteTime = (Get-Date).AddDays(-12) }
Fichier "$Desk\Budget 2027.xlsx" 2; Fichier "$Desk\Contrat Morel.docx" 9; Fichier "$Desk\Présentation.pptx" 5; Fichier "$Desk\Planning.xlsx" 1; Fichier "$Desk\Notes de réunion.txt" 3; Fichier "$Desk\Assurance auto.pdf" 40; Fichier "$Desk\Recettes.docx" 60; Fichier "$Desk\Liste de courses.txt" 1
Fichier "$Desk\Devis toiture.pdf" 0; Fichier "$Desk\Facture électricité.pdf" 1; Fichier "$Desk\Billets de train.pdf" 0
Fichier 'C:\Projets\Plan du jardin.pdf' 4 380KB; Fichier 'C:\Projets\Chapitre 3.docx' 1 96KB; Fichier 'C:\Projets\Maquette.pptx' 6 2100KB; Fichier 'C:\Projets\Dépenses.xlsx' 15 48KB
Fichier 'C:\Reçus\Mode d''emploi.pdf' 1 900KB; Fichier 'C:\Reçus\Attestation.pdf' 3; Fichier 'C:\Reçus\Affiche.pptx' 5 1500KB
$sh = New-Object -ComObject WScript.Shell; $sys = "$env:SystemRoot\System32"
function Raccourci($n, $cible) { $l = $sh.CreateShortcut("$Desk\$n.lnk"); $l.TargetPath = $cible; $l.Save() }
Raccourci 'Calculatrice' "$sys\calc.exe"; Raccourci 'Terminal' "$sys\cmd.exe"; Raccourci 'Loupe' "$sys\magnify.exe"; Raccourci 'Caractères' "$sys\charmap.exe"
Get-ChildItem C:\Users\Public\Desktop, $Desk -Filter *.lnk | Where-Object Name -like '*Edge*' | Remove-Item -Force; Start-Sleep 2

function P([string[]]$n) { ($n | ForEach-Object { '"' + $(if ($_ -like '::*') { $_ } else { "$Desk\$_".Replace('\', '\\') }) + '"' }) -join ',' }
$travail = '11111111-1111-1111-1111-111111111111'; $perso = '22222222-2222-2222-2222-222222222222'; $g = '99999999-9999-9999-9999-999999999999'
# Colonne de droite de l'image principale. Peek la place autrement : sa recherche s'ouvre au milieu de l'écran.
function Droite($x, $y, $w, $h) { @"
{"title":"Projets","monitorId":"MOI","dx":$x,"dy":$y,"w":$w,"h":$h,"view":"details","folder":"C:\\Projets","group":"$g","front":true},
{"title":"Reçus récemment","monitorId":"MOI","dx":$x,"dy":$y,"w":$w,"h":$h,"view":"list","group":"$g","query":{"folder":"C:\\Reçus","deep":true,"if":{"days":30}}}
"@ }
$colonne = (Droite 420 262 380 256) + @"
,{"title":"Photos","monitorId":"MOI","dx":420,"dy":24,"w":380,"h":222,"tint":"Amber","items":[$(P 'Lac.png', 'Montagne.png', 'Dunes.png', 'Forêt.png', 'Aube.png', 'Fjord.png')]},
{"title":"Pour le dossier","monitorId":"MOI","dx":420,"dy":534,"w":380,"h":162,"basket":["C:\\Projets\\Plan du jardin.pdf","C:\\Reçus\\Attestation.pdf"]}
"@
function Bureau($theme, $x = 24, $droite = $colonne, $contextes = '') { @"
{"version":1,"welcomed":true,"settings":{"theme":"$theme"},"contexts":[$contextes],"zones":[
{"id":"$travail","title":"Travail","monitorId":"MOI","dx":$x,"dy":24,"w":380,"h":222,"items":[$(P 'Clients', 'Budget 2027.xlsx', 'Contrat Morel.docx', 'Présentation.pptx', 'Planning.xlsx', 'Notes de réunion.txt')]},
{"title":"Outils","monitorId":"MOI","dx":$x,"dy":262,"w":380,"h":134,"tint":"Teal","items":[$(P 'Calculatrice.lnk', 'Terminal.lnk', 'Loupe.lnk', 'Caractères.lnk')]},
{"id":"$perso","title":"Personnel","monitorId":"MOI","dx":$x,"dy":412,"w":380,"h":134,"tint":"Plum","items":[$(P 'Vacances 2027', 'Recettes.docx', 'Assurance auto.pdf', 'Liste de courses.txt')]},
{"title":"À trier","isInbox":true,"monitorId":"MOI","dx":$x,"dy":562,"w":380,"h":134,"items":[$(P $corbeille)]},
$droite]}
"@.Replace('MOI', $moi) }
function Lancer($json) { if ($App -and -not $App.HasExited) { Stop-Process -Id $App.Id -Force; Start-Sleep 2 }; Remove-Item C:\cfg\* -Recurse -Force; if ($json) { [IO.File]::WriteAllText('C:\cfg\config.json', $json) }; Start-Enclave; $x = Wait-For { Zones } 15000; [U]::Move(2300, 900); Start-Sleep 4 }
function Image($nom, $x, $y, $w, $h) { $i = New-Object Drawing.Bitmap ([int]$w), ([int]$h); $k = [Drawing.Graphics]::FromImage($i); $k.CopyFromScreen([int]$x, [int]$y, 0, 0, $i.Size); $i.Save("C:\out\images\$nom.png"); $k.Dispose(); $i.Dispose(); T $nom ((Get-Item "C:\out\images\$nom.png").Length -gt 20KB) "$([int]$w)x$([int]$h)" }
function Autour($nom, $z, $m = 36) { Image $nom ($z.X - $m) ($z.Y - $m) ($z.W + 2 * $m) ($z.Ht + 2 * $m) }
function Reglages($page, $h = 760) { $r = Settings $page; [void][Fond]::MoveWindow($r.H, 1000, 60, 1000, $h, $true); Start-Sleep 1; Zones | Where-Object Title -like 'Réglages*' | Select-Object -First 1 }

Lancer ''; Press (Zones | Where-Object Title -eq 'Ranger votre bureau') 'Accepter'; Start-Sleep 3; $moi = (Config).zones[0].monitorId.Replace('\', '\\'); T 'écran reconnu' ($moi.Length -gt 0)

foreach ($t in 'clair', 'sombre') {
  $theme = @{ clair = 'light'; sombre = 'dark' }[$t]; $n = [int]($t -eq 'clair'); Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme $n
  Say "# $t"; Lancer ''; $w = Zones | Where-Object Title -eq 'Ranger votre bureau'; Autour "premier-rangement-$t" $w

  Lancer (Bureau $theme); T 'toutes les zones, rien hors de sa place' ((Zones).Count -eq 7 -and (Items (Zone 'Travail')).Count -eq 6 -and (Items (Zone 'À trier')).Count -eq 4 -and (Zone 'Travail').X -eq 24) ((Zones | ForEach-Object { "$($_.Title) $(At $_)" }) -join ' ; '); $v = 'Travail', 'Outils', 'Personnel', 'À trier', 'Photos', 'Pour le dossier' | ForEach-Object { Vides $_ }; T 'aucune icône ne manque' (@($v).Count -eq 0) ($v -join ', '); Image "bureau-$t" 0 0 1240 720

  $x = Zone-Menu 'Travail' 'Ajouter une règle…'; Start-Sleep 1; $r = Zones | Where-Object Title -like 'Réglages*'; [void][Fond]::MoveWindow($r.H, 1000, 60, 1000, 540, $true); Start-Sleep 1; Type-In $r 'Le nom contient' 'devis, facture'; [U]::Move(2300, 900); Start-Sleep 1; T 'effet de la règle affiché' (Shows (Zones | Where-Object Title -like 'Réglages*') '*Devis toiture*vers*Travail*'); Autour "regles-$t" (Zones | Where-Object Title -like 'Réglages*')

  Lancer (Bureau $theme 24 $colonne "{`"title`":`"Réunion`",`"on`":true,`"app`":`"teams, zoom`",`"zones`":{`"$travail`":`"roll`",`"$perso`":`"hide`"}}"); $r = Reglages 'Contextes'; Autour "contextes-$t" $r
  $x = Hit 'Dispositions'; Start-Sleep 1; Type-In $r 'Nom de la disposition' 'Bureau rangé'; if (-not (Like $r 'Bureau rangé, *')) { $x = Hit 'Enregistrer' }; Start-Sleep 1; Close-Win $r
  $x = Zone-Menu 'Outils' 'Supprimer la zone'; Start-Sleep 2; $r = Reglages 'Dispositions'; $c = Like $r 'Bureau rangé, *'; [U]::Click($c.Cx, $c.Cy, 1, $false); Start-Sleep 2; [U]::Move(2300, 900); Start-Sleep 1; Autour "dispositions-$t" $r

  Raccourci 'Ancien jeu' 'C:\Jeux\jeu.exe'; Copy-Item "$Desk\Planning.xlsx" "$Desk\Planning - Copie.xlsx"; Fichier "$Desk\Vieux brouillon.docx" 200; Lancer (Bureau $theme); $r = Reglages 'Ménage' 640; $x = Wait-For { Shows $r 'Raccourcis cassés*' } 20000; Start-Sleep 2; Autour "menage-$t" $r
  Remove-Item "$Desk\Ancien jeu.lnk", "$Desk\Planning - Copie.xlsx", "$Desk\Vieux brouillon.docx"

  Lancer (Bureau $theme 640 (Droite 1088 440 560 256)); $fond, $encre = $(if ($n) { '255,255,255', '40,40,55' } else { '30,31,38', '225,225,235' })
  $doc = Start-Process powershell -PassThru -ArgumentList '-NoProfile', '-WindowStyle', 'Hidden', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes(@"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$f = New-Object Windows.Forms.Form; `$f.Text = 'Compte rendu'; `$f.StartPosition = 'Manual'; `$f.Location = '560,-40'; `$f.Size = '1240,910'; `$f.BackColor = '$fond'; `$f.Padding = '500,40,60,20'
`$t = New-Object Windows.Forms.RichTextBox; `$t.BorderStyle = 'None'; `$t.ScrollBars = 'None'; `$t.BackColor = '$fond'; `$t.ForeColor = '$encre'; `$t.Dock = 'Fill'; `$t.Font = New-Object Drawing.Font 'Segoe UI', 13; `$t.Text = "Compte rendu du 12 décembre``n``n" + ("Le devis de la toiture est arrivé. Il reste à comparer les deux offres, puis à prévenir l'assurance avant la fin du mois.``n``n" * 8); `$t.Select(0, 28); `$t.SelectionFont = New-Object Drawing.Font 'Segoe UI Semibold', 22; `$t.Select(0, 0)
`$f.Controls.Add(`$t); [Windows.Forms.Application]::Run(`$f)
"@))); $x = Wait-For { [U]::Of($doc.Id) | Where-Object { $_.Title -eq 'Compte rendu' -and $_.Visible } } 15000; Start-Sleep 1; [U]::Click(1300, 25, 1, $false); Start-Sleep 1; [U]::Move(2300, 900)
  [U]::Keys(0x5B, 0x10, 0x45); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('pla'); Start-Sleep 2; T 'Peek trouve dans deux zones' ((Like (Zone 'Rechercher dans toutes les zones') '*Planning*') -and (Like (Zone 'Rechercher dans toutes les zones') '*Plan du jardin*')); Image "peek-$t" 612 0 1064 720; Stop-Process -Id $doc.Id -Force

  Lancer (Bureau $theme)
  $boite = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', 'Add-Type -AssemblyName System.Windows.Forms; $d = New-Object Windows.Forms.SaveFileDialog; $d.InitialDirectory = [Environment]::GetFolderPath(''MyDocuments''); $d.Filter = ''Document (*.pdf)|*.pdf''; $d.FileName = ''Devis signé.pdf''; [void]$d.ShowDialog()'
  $x = Wait-For { [U]::Class('#32770') | Where-Object { $_.Visible -and $_.Title -like 'Enregistrer*' } } 15000; $d = [U]::Class('#32770') | Where-Object { $_.Visible -and $_.Title -like 'Enregistrer*' } | Select-Object -First 1; [void][Fond]::MoveWindow($d.H, 900, 120, 900, 520, $true); Start-Sleep 1; [U]::Click(1300, 134, 1, $false); [U]::Move(2300, 900); Start-Sleep 2; $x = Wait-For { Zone 'Dossiers de vos zones' } 5000
  $b = Zone 'Dossiers de vos zones'; T 'barre des dossiers à côté de la boîte' ($null -ne $b) $(if ($b) { At $b }); Image "boite-$t" 860 90 980 640; Stop-Process -Id $boite.Id -Force; Start-Sleep 1
}
T 'aucune erreur notée' (-not (Test-Path C:\cfg\erreurs.log)); Say "$Good réussis, $Bad échec(s)"
