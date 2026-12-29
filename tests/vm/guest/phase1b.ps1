# Phase 1, deuxième partie : gestes sur les zones, clavier, fichiers, annulation.
. C:\guest\lib.ps1
$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg, C:\src | Out-Null
'alpha', 'beta', 'gamma', 'delta' | ForEach-Object { Set-Content "$Desk\$_.txt" $_ }; Set-Content C:\src\externe.txt externe
function Key($n) { (Join-Path $Desk $n) -replace '\\', '\\' }
@"
{"version":1,"welcomed":true,"settings":{"theme":"dark"},"zones":[
{"title":"À trier","isInbox":true,"monitorId":"","dx":40,"dy":40,"w":420,"h":300,"items":[]},
{"title":"Travail","monitorId":"","dx":600,"dy":40,"w":420,"h":300,"items":["$(Key 'alpha.txt')","$(Key 'beta.txt')"]},
{"title":"Bas","monitorId":"","corner":"bottomLeft","dx":1200,"dy":100,"w":420,"h":300,"collapsed":true,"items":["$(Key 'gamma.txt')"]}]}
"@ | Set-Content C:\cfg\config.json -Encoding UTF8
function Moved($t, $x, $y) { $w = Zone $t; [math]::Abs($w.X - $x) -le 1 -and [math]::Abs($w.Y - $y) -le 1 }
Start-Enclave; $ms = Wait-For { (Zones).Count -eq 3 -and (Items (Zone 'Travail')).Count -eq 2 } 15000; Start-Sleep 3; Shot '1-sombre.png'
T 'zones et éléments affichés' ($ms -ge 0) "$ms ms ; $((Zones | ForEach-Object { "$($_.Title) $(At $_)" }) -join ' ; ')"

# Écran inconnu au départ : les zones sont placées sans chevauchement. On les range à la main d'abord.
Say '# déplacer, aimanter, redimensionner, annuler'
$w = Zone 'Travail'; $x0 = $w.X; $y0 = $w.Y; [U]::Drag($w.X + 120, $w.Y + 16, $w.X + 120 + 700, $w.Y + 16 + 200, 20, 100); Start-Sleep 1; $w = Zone 'Travail'
T 'déplacer par le titre' ($w.X -gt $x0 + 600 -and $w.Y -gt $y0 + 150) "$x0,$y0 vers $(At $w)"; $x1 = $w.X; $y1 = $w.Y
[U]::Keys(0x11, 0x5A); Start-Sleep 1; T 'Ctrl+Z remet la zone' (Moved 'Travail' $x0 $y0) (At (Zone 'Travail'))
$w = Zone 'Travail'; [U]::Drag($w.X + 120, $w.Y + 16, $x1 + 120, $y1 + 16, 20, 100); Start-Sleep 1; $i = Zone 'À trier'; $w = Zone 'Travail'
$cx = $i.X + $i.W + 13; [U]::Drag($w.X + 120, $w.Y + 16, $cx + 120, $i.Y + 5 + 16, 25, 100); Start-Sleep 1; $w = Zone 'Travail'; T 'aimantation au voisin' ($w.X -eq $i.X + $i.W + 8 -and $w.Y -eq $i.Y) "$(At $i) puis $(At $w)"
$w = Zone 'Travail'; $l = $w.W; $h = $w.Ht; [U]::Drag($w.X + $w.W - 3, $w.Y + $w.Ht - 3, $w.X + $w.W + 97, $w.Y + $w.Ht + 57, 15, 100); Start-Sleep 1; $w = Zone 'Travail'; T 'redimensionner par le coin' ($w.W -eq $l + 100 -and $w.Ht -eq $h + 60) (At $w)
[U]::Move($w.X + 120, $w.Y + 16); [U]::Down($false); 1..10 | ForEach-Object { [U]::Move($w.X + 120 + $_ * 20, $w.Y + 16 + $_ * 10); Start-Sleep -Milliseconds 20 }; [U]::Keys(0x1B); [U]::Up($false); Start-Sleep 1; T 'Échap abandonne le déplacement' (Moved 'Travail' $w.X $w.Y) (At (Zone 'Travail'))
Start-Sleep 1; $c = Config; T 'position enregistrée' (($c.zones | Where-Object title -eq 'Travail').w -eq $l + 100) (($c.zones | ForEach-Object { "$($_.title) $($_.dx),$($_.dy) $($_.w)x$($_.h)" }) -join ' ; ')

Say '# enrouler, survol, verrou, renommer'
$b = Zone 'Bas'; T 'zone enroulée' ($b.Ht -eq 34) (At $b); [U]::Move($b.X + 100, $b.Y + 15); $ms = Wait-For { (Zone 'Bas').Ht -eq 300 } 2000; $o = Zone 'Bas'; T 'ouverture au survol' ($ms -ge 0) "$ms ms, $(At $o)"; Shot '2-survol.png'
$bas = ($c.zones | Where-Object title -eq 'Bas').corner -like 'bottom*'; T 'ouverture du bon côté' $(if ($bas) { $o.Y + $o.Ht -eq $b.Y + $b.Ht } else { $o.Y -eq $b.Y })
[U]::Move(2600, 900); $ms = Wait-For { (Zone 'Bas').Ht -eq 34 } 3000; T 'refermée quand le pointeur part' ($ms -ge 0) "$ms ms"
$w = Zone 'Travail'; [U]::Click($w.X + 120, $w.Y + 16, 2, $false); $ms = Wait-For { (Zone 'Travail').Ht -eq 34 } 1500; T 'double-clic sur le titre enroule' ($ms -ge 0) "$ms ms"; [U]::Move(2600, 900); Start-Sleep 1; [U]::Click($w.X + 120, $w.Y + 16, 2, $false); [U]::Move(2600, 900); Start-Sleep 2; T 'puis déroule' ((Zone 'Travail').Ht -gt 100)
$w = Zone 'Travail'; [U]::Click($w.X + 120, $w.Y + 16, 1, $true); Start-Sleep 1; Shot '3-menu-zone.png'; $m = [U]::Of($App.Id) | Where-Object { $_.Visible -and $_.Title -eq '' -and $_.W -gt 150 -and $_.Ht -gt 100 }; T 'menu de zone ouvert' (@($m).Count -ge 1); [U]::Keys(0x28); [U]::Keys(0x0D); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait('Client{ENTER}'); Start-Sleep 1; T 'renommer la zone au clavier' ($null -ne (Zone 'Client')) ((Zones | ForEach-Object Title) -join ', '); [U]::Keys(0x11, 0x5A); Start-Sleep 1; T 'Ctrl+Z rend le nom' ($null -ne (Zone 'Travail'))

Say '# fichiers'
$t = 'Travail'; $a = Item $t 'alpha.txt'; [U]::Click($a.Cx, $a.Cy, 1, $false); Start-Sleep -Milliseconds 300; [U]::Keys(0x71); Start-Sleep -Milliseconds 700; Shot '4-renommer.png'; [System.Windows.Forms.SendKeys]::SendWait('nouveau{ENTER}'); $ms = Wait-For { Test-Path "$Desk\nouveau.txt" }; Start-Sleep 1
T 'renommer un fichier (F2)' ($ms -ge 0 -and (Get-Content "$Desk\nouveau.txt") -eq 'alpha' -and (Item $t 'nouveau.txt')) ((Items (Zone $t) | ForEach-Object Name) -join ', ')
[U]::Keys(0x11, 0x5A); $ms = Wait-For { Test-Path "$Desk\alpha.txt" }; Start-Sleep 1; T 'Ctrl+Z rend le nom du fichier et sa zone' ($ms -ge 0 -and (Item $t 'alpha.txt')) ((Items (Zone $t) | ForEach-Object Name) -join ', ')
$a = Item $t 'beta.txt'; [U]::Click($a.Cx, $a.Cy, 1, $false); Start-Sleep -Milliseconds 300; [U]::Keys(0x2E); $ms = Wait-For { -not (Test-Path "$Desk\beta.txt") }; $bin = (New-Object -ComObject Shell.Application).NameSpace(10).Items().Count; T 'Suppr met à la Corbeille' ($ms -ge 0 -and $bin -eq 1) "$ms ms, Corbeille : $bin"; Start-Sleep 1; Shot '5-suppr.png'
$w = Zone $t; [U]::Click($w.X + 200, $w.Y + $w.Ht - 30, 1, $false); [U]::Keys(0x11, 0x5A); $ms = Wait-For { Test-Path "$Desk\beta.txt" }; Start-Sleep 1; T 'Ctrl+Z ressort le fichier de la Corbeille' ($ms -ge 0 -and (Get-Content "$Desk\beta.txt") -eq 'beta' -and (Item $t 'beta.txt')) ((Items (Zone $t) | ForEach-Object Name) -join ', ')
$d = Item 'À trier' 'delta.txt'; $w = Zone $t; $avant = Content; [U]::Drag($d.Cx, $d.Cy, $w.X + 250, $w.Y + 200, 25, 200); Start-Sleep 1; T 'glisser d''une zone à l''autre' (Item $t 'delta.txt') ((Items (Zone $t) | ForEach-Object Name) -join ', '); T 'sans toucher aux fichiers' ((Content) -eq $avant)
$a = Item $t 'alpha.txt'; $d = Item $t 'delta.txt'; [U]::Click($a.Cx, $a.Cy, 1, $false); [U]::Drag($d.Cx, $d.Cy, $a.X + 8, $a.Cy, 20, 200); Start-Sleep 1; $n = (Items (Zone $t) | ForEach-Object Name) -join ', '; T 'réordonner dans une zone' ($n -like 'delta.txt, alpha.txt*') $n
$a = Item $t 'alpha.txt'; $d = Item $t 'delta.txt'; [U]::Click($d.Cx, $d.Cy, 1, $false); [U]::Down($false); [U]::Up($false); Start-Sleep 2; Get-Process | Where-Object { $_.MainWindowTitle -like '*delta*' } | Stop-Process -Force
$d = Item $t 'delta.txt'; $a = Item $t 'alpha.txt'; $z = Zone 'À trier'; Start-Sleep 1; [U]::Click($a.Cx, $a.Cy, 1, $false); [U]::Move($d.Cx, $d.Cy); Start-Sleep -Milliseconds 700
Add-Type -Name K -Namespace N -MemberDefinition '[DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);'; [N.K]::keybd_event(0x11, 0, 0, 0); [U]::Click($d.Cx, $d.Cy, 1, $false); [N.K]::keybd_event(0x11, 0, 2, 0); Start-Sleep -Milliseconds 700
[U]::Drag($a.Cx, $a.Cy, $z.X + 300, $z.Y + 200, 25, 200); Start-Sleep 1; $n = (Items (Zone 'À trier') | ForEach-Object Name) -join ', '; T 'glisser une sélection multiple' ($n -like '*alpha.txt*' -and $n -like '*delta.txt*') $n

Say '# avec l''Explorateur'
Start-Process explorer C:\src; Wait-For { [U]::Class('CabinetWClass').Count } 10000 | Out-Null; Start-Sleep 3; $e = [U]::Class('CabinetWClass')[0]
$c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), 'externe.txt'; $f = [Windows.Automation.AutomationElement]::FromHandle($e.H).FindFirst('Descendants', $c); $w = Zone 'Travail'
if ($null -eq $f) { T 'fichier visible dans l''Explorateur' $false } else {
  $r = $f.Current.BoundingRectangle; $vis = Zones | Where-Object { [U]::At($_.X + $_.W - 60, $_.Y + $_.Ht - 20) -eq $_.H } | Select-Object -First 1; Shot '6-explorateur.png'
  T 'une zone dépasse de l''Explorateur' ($null -ne $vis) "$(At $e)"
  if ($vis) { [U]::Drag([int]$r.X + 20, [int]$r.Y + 10, $vis.X + $vis.W - 60, $vis.Y + $vis.Ht - 20, 30, 400); $ms = Wait-For { Test-Path "$Desk\externe.txt" }; Start-Sleep 1; T 'glisser depuis l''Explorateur déplace le fichier' ($ms -ge 0 -and -not (Test-Path C:\src\externe.txt) -and (Item $vis.Title 'externe.txt')) "$ms ms vers $($vis.Title)"
    [U]::Click($vis.X + 100, $vis.Y + $vis.Ht - 20, 1, $false); [U]::Keys(0x11, 0x5A); $ms = Wait-For { Test-Path C:\src\externe.txt }; T 'Ctrl+Z le renvoie d''où il vient' ($ms -ge 0 -and -not (Test-Path "$Desk\externe.txt")) "$ms ms" } }
[U]::Class('CabinetWClass') | ForEach-Object { [void][Windows.Automation.AutomationElement]::FromHandle($_.H).GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).Close() }

Say '# menu de Windows, processus isolé'; Start-Sleep 1; $z = Zone 'À trier'; $a = Items $z | Where-Object Name -eq 'alpha.txt'; [U]::Click($a.Cx, $a.Cy, 1, $true); $ms = Wait-For { @([U]::Class('#32768') | Where-Object Visible).Count } 10000; Start-Sleep 1; Shot '7-menu.png'; T 'menu complet de Windows' ($ms -ge 0) "$ms ms"
$hôte = Get-CimInstance Win32_Process -Filter "Name='Enclave.exe'" | Where-Object CommandLine -like '*--shell-host*'; Stop-Process -Id $hôte.ProcessId -Force; Start-Sleep 1; T 'l''arrêt de l''hôte laisse Enclave intact' (-not $App.HasExited -and (Zones).Count -eq 3)
[U]::Click($a.Cx, $a.Cy, 1, $true); $ms = Wait-For { @([U]::Class('#32768') | Where-Object Visible).Count } 10000; T 'le menu revient ensuite' ($ms -ge 0) "$ms ms"; [U]::Keys(0x1B); Start-Sleep -Milliseconds 500

Say '# bureau vide : double-clic et rectangle'
$w = Zone 'Travail'; [U]::Click($w.X + 200, $w.Y + $w.Ht - 30, 1, $false); Start-Sleep 1; [U]::Click(2300, 900, 2, $false); $ms = Wait-For { @(Zones).Count -eq 0 } 2000; T 'double-clic masque tout, depuis une autre fenêtre' ($ms -ge 0) "$ms ms"; Start-Sleep 1; [U]::Click(2300, 900, 1, $false); Start-Sleep 1; T 'un simple clic ne fait rien' (@(Zones).Count -eq 0); [U]::Click(2300, 900, 2, $false); $ms = Wait-For { @(Zones).Count -eq 3 } 2000; T 'double-clic réaffiche tout' ($ms -ge 0) "$ms ms"; Start-Sleep 1
$ok = 0; 1..10 | ForEach-Object { $avant = @(Zones).Count; [U]::Move(300, 1090); Start-Sleep -Milliseconds (700 + $_ * 23); [U]::Move(2300, 900); Start-Sleep -Milliseconds 30; 1..2 | ForEach-Object { [U]::Down($false); Start-Sleep -Milliseconds 40; [U]::Up($false); Start-Sleep -Milliseconds 70 }; if ((Wait-For { @(Zones).Count -ne $avant } 700) -ge 0) { $ok++ } }; T 'double-clic dès l''arrivée sur le bureau, depuis la barre des tâches' ($ok -eq 10) "$ok sur 10"; if (-not @(Zones).Count) { [U]::Click(2300, 900, 2, $false) }; Start-Sleep 1
[U]::Drag(2000, 700, 2350, 950, 20, 100); Start-Sleep 1; Shot '8-ebauche.png'; T 'rien n''est créé sans confirmation' (-not (Zone 'Nouvelle zone')); $x = Hit 'Créer une zone ici'; Start-Sleep 1; $n = Zone 'Nouvelle zone'; T 'zone créée au rectangle tracé' ($n -and [math]::Abs($n.X - 2000) -le 2 -and [math]::Abs($n.W - 350) -le 2) $(if ($n) { At $n })
[System.Windows.Forms.SendKeys]::SendWait('Idées{ENTER}'); Start-Sleep 1; T 'son nom se tape aussitôt' ($null -ne (Zone 'Idées')) ((Zones | ForEach-Object Title) -join ', '); Shot '9-idees.png'
T 'aucune erreur notée' (-not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Shot 'fin.png'; Say "$Good réussis, $Bad échec(s)"
