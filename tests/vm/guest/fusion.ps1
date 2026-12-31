# Annuler une copie ou un déplacement de dossier : ce qui était déjà là reste, ce que l'action a apporté repart.
. C:\guest\lib.ps1
function Liste($d) { (Get-ChildItem $d -Recurse | Sort-Object FullName | ForEach-Object { $_.FullName.Substring($d.Length + 1) + $(if ($_.PSIsContainer) { '\' } else { "=$(Get-Content $_.FullName -TotalCount 1)" }) }) -join ' ; ' }
function Corbeille { @((New-Object -ComObject Shell.Application).Namespace(10).Items() | ForEach-Object Name) -join ', ' }
function Boite { [U]::Of($App.Id) | Where-Object { $_.Visible -and $_.Class -in '#32770', 'OperationStatusWindow' } | Select-Object -First 1 }
# Copie ou coupe un élément d'une zone, puis le colle dans une autre.
function Coller($de, $item, $vers, $cut) { $i = Item $de $item; [U]::Click($i.Cx, $i.Cy, 1, $false); Start-Sleep -Milliseconds 700; [U]::Keys(0x11, $(if ($cut) { 0x58 } else { 0x43 })); Start-Sleep -Milliseconds 700; $z = Zone $vers; [U]::Click($z.X + 200, $z.Y + 16, 1, $false); Start-Sleep -Milliseconds 300; [U]::Keys(0x11, 0x56); Start-Sleep 3 }
function Annuler($vers) { $z = Zone $vers; [U]::Click($z.X + 200, $z.Y + 16, 1, $false); Start-Sleep -Milliseconds 300; [U]::Keys(0x11, 0x5A); Start-Sleep 4; $b = Boite; if ($b) { Say "       question de Windows : $($b.Title)"; Close-Win $b; Start-Sleep 1 }; -not $b }
function Preparer { Remove-Item C:\Source\*, C:\Dest\* -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory C:\Source\Projet\sous, C:\Source\Projet\neufdir, C:\Source\Projet\vide, C:\Source\Seul\dedans, C:\Dest\Projet\sous, C:\Dest\Projet\vide | Out-Null
  'Projet\nouveau.txt', 'Projet\sous\neuf2.txt', 'Projet\neufdir\neuf3.txt', 'Seul\s1.txt', 'Seul\dedans\s2.txt', 'note.txt' | ForEach-Object { Set-Content "C:\Source\$_" neuf }; 'Projet\ancien.txt', 'Projet\sous\ancien2.txt', 'note.txt' | ForEach-Object { Set-Content "C:\Dest\$_" precieux }
  Wait-For { (Item 'Source' 'Projet') -and (Item 'Source' 'Seul') -and (Item 'Dest' 'Projet') -and -not (Item 'Dest' 'Seul') } 15000 | Out-Null; Start-Sleep 2; $script:s0 = Liste C:\Source; $script:d0 = Liste C:\Dest }
function Comme-Avant($name, $calme) { $s = Liste C:\Source; $d = Liste C:\Dest; $ok = $calme -and $s -eq $s0 -and $d -eq $d0; T $name $ok $(if (-not $ok) { "sans question : $calme`n       source : $s`n       dest   : $d`n       Corbeille : $(Corbeille)" }) }

$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg, C:\Source, C:\Dest, "$Desk\Projet" | Out-Null; Set-Content "$Desk\Projet\bureau.txt" precieux; $d = $Desk -replace '\\', '\\'
@"
{"version":1,"welcomed":true,"settings":{"theme":"dark"},"zones":[
{"id":"11111111-1111-1111-1111-111111111111","title":"À trier","isInbox":true,"monitorId":"","dx":40,"dy":40,"w":420,"h":300,"items":[]},
{"id":"22222222-2222-2222-2222-222222222222","title":"Source","monitorId":"","dx":40,"dy":380,"w":420,"h":220,"folder":"C:\\Source"},
{"id":"33333333-3333-3333-3333-333333333333","title":"Dest","monitorId":"","dx":40,"dy":640,"w":420,"h":220,"folder":"C:\\Dest"},
{"id":"44444444-4444-4444-4444-444444444444","title":"Classée","monitorId":"","dx":500,"dy":40,"w":420,"h":300,"items":["$d\\Projet"]},
{"id":"55555555-5555-5555-5555-555555555555","title":"Autre","monitorId":"","dx":960,"dy":40,"w":420,"h":300,"items":[]}]}
"@ | Set-Content C:\cfg\config.json -Encoding UTF8
Start-Enclave; $ms = Wait-For { (Zones).Count -eq 5 -and (Item 'Classée' 'Projet') } 15000; Start-Sleep 5; T 'départ' ($ms -ge 0) (Names 'Classée'); Preparer

Say '# dossier nouveau à l''arrivée'
Coller 'Source' 'Seul' 'Dest' $false; T 'copié' (Test-Path C:\Dest\Seul\dedans\s2.txt); Comme-Avant 'Ctrl+Z retire la copie, sans question de Windows' (Annuler 'Dest'); Preparer
Coller 'Source' 'Seul' 'Dest' $true; T 'déplacé' ((Test-Path C:\Dest\Seul\dedans\s2.txt) -and -not (Test-Path C:\Source\Seul)); Comme-Avant 'Ctrl+Z le ramène' (Annuler 'Dest'); Preparer

Say '# dossier versé dans un autre du même nom'
Coller 'Source' 'Projet' 'Dest' $false; T 'copié : les deux contenus sont réunis' ((Test-Path C:\Dest\Projet\ancien.txt) -and (Test-Path C:\Dest\Projet\sous\ancien2.txt) -and (Test-Path C:\Dest\Projet\sous\neuf2.txt) -and (Test-Path C:\Dest\Projet\neufdir\neuf3.txt)) (Liste C:\Dest); Shot '1-fusion.png'; Comme-Avant 'Ctrl+Z ne retire que la copie' (Annuler 'Dest'); Shot '2-fusion-annulee.png'; Preparer
Coller 'Source' 'Projet' 'Dest' $true; T 'déplacé : les deux contenus sont réunis' ((Test-Path C:\Dest\Projet\ancien.txt) -and (Test-Path C:\Dest\Projet\sous\neuf2.txt) -and -not (Test-Path C:\Source\Projet)) (Liste C:\Dest); Comme-Avant 'Ctrl+Z ne ramène que ce qui est venu' (Annuler 'Dest'); Preparer

Say '# sur le bureau, dossier déjà rangé dans une zone'
Coller 'Source' 'Projet' 'Autre' $true; T 'versé dans celui du bureau, qui reste dans sa zone' ((Test-Path "$Desk\Projet\nouveau.txt") -and (Item 'Classée' 'Projet') -and -not (Item 'Autre' 'Projet')) "Classée : $(Names 'Classée') ; Autre : $(Names 'Autre')"; $items = @((Config).zones | Where-Object title -eq 'Autre').items; T 'rien d''étranger au bureau noté dans la zone' (@($items | Where-Object { $_ }).Count -eq 0) ($items -join ' ; ')
Comme-Avant 'Ctrl+Z ramène ce qui est venu' (Annuler 'Autre'); T 'le dossier du bureau est intact, toujours dans sa zone' ((Liste "$Desk\Projet") -eq 'bureau.txt=precieux' -and (Item 'Classée' 'Projet')) "$(Liste "$Desk\Projet") ; Classée : $(Names 'Classée')"; Preparer

Say '# fichier du même nom'
Coller 'Source' 'note.txt' 'Dest' $false; $b = Boite; Shot '3-conflit.png'; T 'Windows demande quoi faire' ($b) $b.Title; [U]::Keys(0x28); Start-Sleep -Milliseconds 300; [U]::Keys(0x0D); Start-Sleep 2; T 'ignoré : l''ancien reste' ((Get-Content C:\Dest\note.txt) -eq 'precieux'); $x = Annuler 'Dest'; T 'Ctrl+Z ensuite n''y touche pas' ((Test-Path C:\Dest\note.txt) -and (Get-Content C:\Dest\note.txt) -eq 'precieux') (Liste C:\Dest); Preparer
Coller 'Source' 'note.txt' 'Dest' $false; [U]::Keys(0x0D); Start-Sleep 2; T 'remplacé' ((Get-Content C:\Dest\note.txt) -eq 'neuf'); $x = Annuler 'Dest'; Say "       après Ctrl+Z : $(Liste C:\Dest) ; Corbeille : $(Corbeille)"; T 'la source est intacte' ((Liste C:\Source) -eq $s0)
T 'aucune erreur notée' (-not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Shot 'fin.png'; Say "$Good réussis, $Bad échec(s)"
