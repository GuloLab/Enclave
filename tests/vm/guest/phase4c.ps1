# Phase 4, troisième partie : un fichier du panier est suivi quand il change de nom ou de dossier hors d'Enclave.
. C:\guest\lib.ps1
$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg, C:\Loin\Sous, C:\Ailleurs, C:\Recoit, C:\Montre | Out-Null
'a', 'b', 'c', 'd', 'e', 'f' | ForEach-Object { Set-Content "C:\Loin\$_.txt" $_ }; Set-Content C:\Loin\Sous\s.txt s; Set-Content "$Desk\bureau.txt" x
@'
{"version":1,"welcomed":true,"settings":{"theme":"dark"},"zones":[
{"title":"À trier","isInbox":true,"monitorId":"","dx":40,"dy":40,"w":420,"h":300,"items":[]},
{"title":"Montre","monitorId":"","dx":40,"dy":400,"w":420,"h":300,"folder":"C:\\Montre"},
{"title":"Panier","monitorId":"","dx":500,"dy":40,"w":520,"h":420,"basket":["C:\\Loin\\a.txt","C:\\Loin\\b.txt","C:\\Loin\\c.txt","C:\\Loin\\d.txt","C:\\Loin\\e.txt","C:\\Loin\\f.txt","C:\\Loin\\Sous\\s.txt"]}]}
'@ | Set-Content C:\cfg\config.json -Encoding UTF8
function Names { (Items (Zone 'Panier') | ForEach-Object Name) -join ', ' }
function Lost { Shows (Zone 'Panier') 'introuvables*' }
function Has($path) { (Config).zones[2].basket -contains $path }
function Glide($x, $y, $x2, $y2) { [U]::Move($x, $y); Start-Sleep -Milliseconds 120; [U]::Down($false); Start-Sleep -Milliseconds 80; 1..15 | ForEach-Object { [U]::Move($x + ($x2 - $x) * $_ / 15, $y + ($y2 - $y) * $_ / 15); Start-Sleep -Milliseconds 16 }; Start-Sleep -Milliseconds 250 }
Start-Enclave; $ms = Wait-For { (Zones).Count -eq 3 -and (Item 'Panier' 'a.txt') -and (Item 'À trier' 'bureau.txt') } 15000; Start-Sleep 3

Say '# suivre'
T 'chaque fichier a son identifiant, gardé dans la configuration' (@((Config).zones[2].ids.PSObject.Properties).Count -eq 7) "$(@((Config).zones[2].ids.PSObject.Properties).Count) sur 7"
Rename-Item C:\Loin\a.txt 'a neuf.txt'; $ms = Wait-For { Item 'Panier' 'a neuf.txt' } 13000; T 'renommé dans un dossier que rien ne montre' ($ms -ge 0 -and -not (Item 'Panier' 'a.txt') -and -not (Lost)) "$ms ms ; $(Names)"
Move-Item C:\Loin\b.txt C:\Ailleurs\b.txt; $ms = Wait-For { Has 'C:\Ailleurs\b.txt' } 13000; T 'déplacé dans un autre dossier' ($ms -ge 0 -and (Item 'Panier' 'b.txt') -and -not (Lost)) "$ms ms"
Rename-Item C:\Loin\Sous 'Sous neuf'; $ms = Wait-For { Has 'C:\Loin\Sous neuf\s.txt' } 13000; T 'son dossier renommé' ($ms -ge 0 -and (Item 'Panier' 's.txt') -and -not (Lost)) "$ms ms"
T 'l''ordre du panier ne change pas' ((Names) -eq 'a neuf.txt, b.txt, c.txt, d.txt, e.txt, f.txt, s.txt') (Names); Shot '1-suivis.png'

Say '# ne pas suivre à tort'
# 40 s : quatre lectures du panier, dont une au moins tombe presque sûrement pendant les 300 ms où le nom manque
1..50 | ForEach-Object { Remove-Item C:\Loin\c.sauve -ErrorAction SilentlyContinue; Rename-Item C:\Loin\c.txt c.sauve; Start-Sleep -Milliseconds 300; Set-Content C:\Loin\c.txt "c modifié $_"; Start-Sleep -Milliseconds 500 }; Start-Sleep 12; T 'enregistré par remplacement, comme le font des logiciels : le panier garde le nouveau' ((Has 'C:\Loin\c.txt') -and -not (Has 'C:\Loin\c.sauve') -and -not (Lost))
$sh = New-Object -ComObject Shell.Application; $sh.Namespace('C:\Loin').ParseName('d.txt').InvokeVerb('delete'); $x = Wait-For { -not (Test-Path C:\Loin\d.txt) } 8000; if (Test-Path C:\Loin\d.txt) { [U]::Keys(0x0D); $x = Wait-For { -not (Test-Path C:\Loin\d.txt) } 5000 }; $ms = Wait-For { Lost } 13000; T 'mis à la Corbeille : introuvable, pas suivi dans la Corbeille' ($ms -ge 0 -and (Has 'C:\Loin\d.txt') -and -not (Test-Path C:\Loin\d.txt)) "$ms ms ; $((Config).zones[2].basket -join ', ')"
Set-Content C:\Loin\d.txt d; $ms = Wait-For { -not (Lost) } 13000; T 'il revient s''il réapparaît' ($ms -ge 0 -and (Item 'Panier' 'd.txt')) "$ms ms"

Say '# Enclave fermé pendant ce temps'
Stop-Process -Id $App.Id -Force; Start-Sleep 2; Rename-Item C:\Loin\e.txt 'e neuf.txt'; Start-Enclave; $ms = Wait-For { Item 'Panier' 'e neuf.txt' } 15000; T 'renommé pendant qu''Enclave était arrêté' ($ms -ge 0) "$ms ms"; Start-Sleep 2; T 'rien d''introuvable au retour' (-not (Lost)) (Names)

Say '# sorti du panier'
Start-Process explorer C:\Recoit; $x = Wait-For { [U]::Class('CabinetWClass').Count } 15000; Start-Sleep 3; $e = [U]::Class('CabinetWClass')[0]; Add-Type -Name M -Namespace D -MemberDefinition '[DllImport("user32")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool r);'; [void][D.M]::MoveWindow($e.H, 1500, 60, 1000, 600, $true); Start-Sleep 1
$i = Item 'Panier' 'f.txt'; Glide $i.Cx $i.Cy 2100 400; [U]::Up($false); $ms = Wait-For { Test-Path C:\Recoit\f.txt } 8000; $m2 = Wait-For { -not (Item 'Panier' 'f.txt') } 8000; Start-Sleep 12; T 'glissé vers l''Explorateur : il quitte le panier, il n''y est pas suivi' ($ms -ge 0 -and $m2 -ge 0 -and -not (Has 'C:\Recoit\f.txt') -and -not (Has 'C:\Loin\f.txt') -and -not (Lost)) "$ms ms, $m2 ms ; $(Names)"
[U]::Class('CabinetWClass') | ForEach-Object { [void][N.Msg]::PostMessage($_.H, 0x10, 0, 0) }; Start-Sleep 1
$avant = Names; $i = Item 'Panier' 'c.txt'; $z = Zone 'Montre'; Glide $i.Cx $i.Cy ($z.X + 300) ($z.Y + 200); [U]::Up($false); $ms = Wait-For { Test-Path C:\Montre\c.txt } 8000; Start-Sleep 12; T 'glissé vers une zone-dossier : pareil' ($ms -ge 0 -and -not (Has 'C:\Montre\c.txt') -and -not (Lost)) (Names)
$z = Zone 'Panier'; [U]::Click($z.X + 200, $z.Y + 16, 1, $false); [U]::Keys(0x11, 0x5A); $ms = Wait-For { (Names) -eq $avant } 12000; T 'Ctrl+Z le remet, fichier et panier' ($ms -ge 0 -and (Test-Path C:\Loin\c.txt)) "$ms ms ; $(Names)"
$i = Item 'Panier' 'a neuf.txt'; [U]::Click($i.Cx, $i.Cy, 1, $false); [U]::Keys(0x2E); Start-Sleep 1; Rename-Item 'C:\Loin\a neuf.txt' 'a encore.txt'; $z = Zone 'Panier'; [U]::Click($z.X + 200, $z.Y + 16, 1, $false); [U]::Keys(0x11, 0x5A); $ms = Wait-For { Item 'Panier' 'a encore.txt' } 13000; T 'retiré, renommé ailleurs, puis Ctrl+Z : retrouvé' ($ms -ge 0 -and -not (Lost)) "$ms ms ; $(Names)"
T 'aucune erreur notée' (-not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Say "$Good réussis, $Bad échec(s)"
