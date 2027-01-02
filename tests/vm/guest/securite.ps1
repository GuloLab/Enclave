# Sécurité : ouvrir un élément n'ouvre que lui, et aucune fenêtre d'Enclave ne nomme une zone discrète dans une capture.
. C:\guest\lib.ps1
Add-Type -Name Aff -Namespace N -MemberDefinition '[DllImport("user32")] public static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);'
function Affinity($w) { if (-not $w) { return 'aucune fenêtre' }; $a = [uint32]99; [void][N.Aff]::GetWindowDisplayAffinity($w.H, [ref]$a); $a }
function Dossiers { @((New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.Document.Folder.Self.Path }) }
function Pieges { (Get-ChildItem C:\traces -Filter 'piege*' | ForEach-Object Name) -join ', ' }
function Fermer { (New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.Quit() }; Get-Process OpenWith, notepad -ErrorAction SilentlyContinue | Stop-Process -Force; Remove-Item C:\traces\*; Start-Sleep 1 }
# Le bon dossier s'ouvre, et le programme du même nom posé à côté ne se lance pas.
function Ouvre($name, $dir) { $ms = Wait-For { (Dossiers) -contains $dir -or (Pieges) } 15000; Start-Sleep 1; T $name ((Dossiers) -contains $dir -and -not (Pieges)) "$ms ms ; ouverts : $((Dossiers) -join ', ') ; pièges lancés : $(Pieges)"; Fermer }
function Deux($zone, $item) { $i = Item $zone $item; [U]::Click($i.Cx, $i.Cy, 2, $false) }

$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg, C:\traces, C:\Partage\Compta, C:\Secret, "$Desk\Factures", "$Desk\Projet v1.2" | Out-Null; $d = $Desk -replace '\\', '\\'
Add-Type -OutputType WindowsApplication -OutputAssembly "$env:TEMP\traces.exe" -TypeDefinition 'class P { static void Main() { System.IO.File.WriteAllText("C:\\traces\\piege-" + System.IO.Path.GetFileNameWithoutExtension(System.Reflection.Assembly.GetExecutingAssembly().Location) + ".txt", ""); } }'
"$Desk\Factures.exe", "$Desk\Projet v1.2.exe", 'C:\Partage\Compta.exe', 'C:\Partage\absent.exe' | ForEach-Object { Copy-Item "$env:TEMP\traces.exe" $_; (Get-Item $_).Attributes = 'Hidden' }
Set-Content "$Desk\LISEZMOI" 'texte'; Set-Content "$Desk\LISEZMOI.cmd" '@echo piege> C:\traces\piege-LISEZMOI.txt'; (Get-Item "$Desk\LISEZMOI.cmd" -Force).Attributes = 'Hidden'
Copy-Item "$env:TEMP\traces.exe" "$Desk\telecharge.exe"; Set-Content "$Desk\telecharge.exe" -Stream Zone.Identifier "[ZoneTransfer]`r`nZoneId=3"; Set-Content "$Desk\outil.cmd" '@cd > C:\traces\outil.txt'; Set-Content C:\Secret\plan.txt p; $sh = New-Object -ComObject WScript.Shell; $k = $sh.CreateShortcut("$Desk\lien.lnk"); $k.TargetPath = "$Desk\outil.cmd"; $k.WorkingDirectory = 'C:\Secret'; $k.Save()
@"
{"version":1,"welcomed":true,"settings":{"theme":"dark"},"zones":[
{"id":"11111111-1111-1111-1111-111111111111","title":"À trier","isInbox":true,"monitorId":"","dx":40,"dy":40,"w":420,"h":300,"items":[]},
{"id":"22222222-2222-2222-2222-222222222222","title":"Partage","monitorId":"","dx":40,"dy":380,"w":420,"h":200,"folder":"C:\\Partage"},
{"id":"33333333-3333-3333-3333-333333333333","title":"Comptes","monitorId":"","dx":40,"dy":620,"w":420,"h":180,"folder":"C:\\Partage\\Compta"},
{"id":"44444444-4444-4444-4444-444444444444","title":"Absente","monitorId":"","dx":500,"dy":620,"w":300,"h":180,"folder":"C:\\Partage\\absent"},
{"id":"55555555-5555-5555-5555-555555555555","title":"Licenciements","monitorId":"","dx":500,"dy":40,"w":300,"h":300,"query":{"folder":"C:\\Secret","if":{"name":"plan"}}}]}
"@ | Set-Content C:\cfg\config.json -Encoding UTF8
Start-Enclave; $ms = Wait-For { (Zones).Count -eq 5 -and (Item 'À trier' 'Factures') -and (Item 'Licenciements' 'plan.txt') } 15000; Start-Sleep 5; Shot '1-depart.png'; T 'départ, pièges invisibles' ($ms -ge 0 -and -not (Item 'À trier' 'Factures.exe')) (Names 'À trier')

Say '# ouvrir'
Deux 'À trier' 'Factures'; Ouvre 'double-clic sur un dossier' "$Desk\Factures"
Deux 'À trier' 'Projet v1.2'; Ouvre 'dossier dont le nom contient un point' "$Desk\Projet v1.2"
[U]::Keys(0x5B, 0x10, 0x45); $ms = Wait-For { Zones | Where-Object Title -like 'Rechercher dans*' }; Start-Sleep -Milliseconds 700; [System.Windows.Forms.SendKeys]::SendWait('compta{ENTER}'); Ouvre 'dossier trouvé par Peek' 'C:\Partage\Compta'
$x = Zone-Menu 'Comptes' 'Ouvrir dans l''Explorateur'; Ouvre '« Ouvrir dans l''Explorateur »' 'C:\Partage\Compta'
Deux 'À trier' 'LISEZMOI'; $ms = Wait-For { (Pieges) -or (Get-Process OpenWith -ErrorAction SilentlyContinue) } 15000; Start-Sleep 1; Shot '2-sans-extension.png'; T 'fichier sans extension : Windows demande avec quoi l''ouvrir' ($ms -ge 0 -and -not (Pieges)) "$ms ms ; pièges lancés : $(Pieges)"; Fermer
$x = Zone-Menu 'Absente' 'Ouvrir dans l''Explorateur'; $ms = Wait-For { (Pieges) -or @([U]::Of($App.Id) | Where-Object { $_.Class -eq '#32770' -and $_.Visible }).Count } 15000; $m = [U]::Of($App.Id) | Where-Object { $_.Class -eq '#32770' -and $_.Visible } | Select-Object -First 1; Shot '3-absent.png'; T 'dossier absent : un message, pas le programme du même nom' ($m -and -not (Pieges)) "$($m.Title) ; pièges lancés : $(Pieges)"; if ($m) { Close-Win $m }; Fermer
$o = (Items (Zone 'À trier') | Where-Object Name -like 'outil*').Name; Deux 'À trier' $o; $ms = Wait-For { Test-Path C:\traces\outil.txt } 10000; Start-Sleep -Milliseconds 500; $c = Get-Content C:\traces\outil.txt; T 'programme lancé depuis son dossier' ($c -eq $Desk) $c; Fermer
$o = (Items (Zone 'À trier') | Where-Object Name -like 'lien*').Name; Deux 'À trier' $o; $ms = Wait-For { Test-Path C:\traces\outil.txt } 10000; Start-Sleep -Milliseconds 500; $c = Get-Content C:\traces\outil.txt; T 'raccourci : son propre dossier de départ' ($c -eq 'C:\Secret') $c; Fermer
$o = (Items (Zone 'À trier') | Where-Object Name -like 'telecharge*').Name; Deux 'À trier' $o; Start-Sleep 5; Shot '4-telecharge.png'; $avant = Pieges; [U]::Keys(0x1B); Start-Sleep 1; [U]::Of($App.Id) | Where-Object { $_.Class -eq '#32770' -and $_.Visible } | ForEach-Object { Close-Win $_ }; Get-Process smartscreen -ErrorAction SilentlyContinue | Stop-Process -Force; Unblock-File "$Desk\telecharge.exe"; Deux 'À trier' $o; $ms = Wait-For { Pieges } 10000
T 'programme téléchargé : Windows avertit d''abord' (-not $avant -and $ms -ge 0) "marqué : « $avant » ; sans la marque : « $(Pieges) »"; Fermer
$bin = (Items (Zone 'À trier') | Where-Object Name -match 'Corbeille|Recycle').Name; if ($bin) { Deux 'À trier' $bin; Ouvre 'la Corbeille, élément sans fichier' '::{645FF040-5081-101B-9F08-00AA002F954E}' } else { T 'Corbeille présente sur le bureau' $false (Names 'À trier') }

Say '# captures'
$r = Settings 'Contextes'; $x = Zone-Menu 'Licenciements' 'Modifier la recherche…'; $q = Zones | Where-Object Title -like 'Recherche de*'
T 'sans zone discrète, tout reste capturable' ((Affinity $r) -eq 0 -and (Affinity $q) -eq 0 -and $q.Title -like '*Licenciements*') "réglages $(Affinity $r), recherche $(Affinity $q), « $($q.Title) »"
$x = Zone-Menu 'Licenciements' 'Cacher des captures d''écran'; Start-Sleep 1; Shot '5-discrete.png'; $n = ([U]::Of($App.Id) | Where-Object H -eq $q.H).Title
$b = @([U]::Of($App.Id) | Where-Object { $_.Visible -and $_.Title -eq '' -and ($_.Class -like 'HwndWrapper*' -or $_.Class -like 'Enclave.*') -and $_.Ht -gt 10 -and $_.Ht -lt 60 }); T 'l''infobulle du titre, déjà ouverte, se ferme' ($b.Count -eq 0) (($b | ForEach-Object { At $_ }) -join ' ; ')
T 'réglages déjà ouverts : protégés' ((Affinity $r) -eq 17) (Affinity $r); T 'fenêtre de recherche déjà ouverte : protégée' ((Affinity $q) -eq 17) (Affinity $q); T 'et son titre ne nomme plus la zone' ($n -and $n -notlike '*Licenciements*') $n
Close-Win $q; $x = Zone-Menu 'Licenciements' 'Modifier la recherche…'; $q = Zones | Where-Object { $_.Title -match 'recherche' -and $_.Title -notmatch '^Rechercher' } | Select-Object -First 1; T 'rouverte : protégée, sans le nom de la zone' ((Affinity $q) -eq 17 -and $q.Title -notlike '*Licenciements*') "$(Affinity $q), « $($q.Title) »"
$x = Zone-Menu 'Licenciements' 'Cacher des captures d''écran'; Start-Sleep 1; T 'zone redevenue ordinaire : tout redevient capturable' ((Affinity $r) -eq 0 -and (Affinity $q) -eq 0) "réglages $(Affinity $r), recherche $(Affinity $q)"; Close-Win $q; Close-Win $r
[U]::Keys(0x5B, 0x10, 0x45); $ms = Wait-For { Zones | Where-Object Title -like 'Rechercher dans*' }; Start-Sleep -Milliseconds 700; $x = Zone-Menu 'Licenciements' 'Cacher des captures d''écran'; $p = Zones | Where-Object Title -like 'Rechercher dans*'; if ($p) { T 'recherche de Peek déjà ouverte : protégée' ((Affinity $p) -eq 17) (Affinity $p) } else { T 'le menu d''une zone laisse Peek ouvert' $false }
T 'aucune erreur notée' (-not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Shot 'fin.png'; Say "$Good réussis, $Bad échec(s)"
