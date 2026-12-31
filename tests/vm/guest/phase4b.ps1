# Phase 4, deuxième partie : les boîtes Ouvrir et Enregistrer des autres logiciels vont au dossier d'une zone.
. C:\guest\lib.ps1
Add-Type -TypeDefinition @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class D { public delegate bool P(IntPtr h, IntPtr l);
 [DllImport("user32")] static extern bool EnumChildWindows(IntPtr h, P p, IntPtr l); [DllImport("user32")] public static extern int GetDlgCtrlID(IntPtr h); [DllImport("user32")] public static extern IntPtr GetParent(IntPtr h); [DllImport("user32")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool r); [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int c); [DllImport("user32")] public static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);
 [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, StringBuilder l);
 public static string C(IntPtr h) { var s = new StringBuilder(200); GetClassName(h, s, 200); return s.ToString(); } public static string T(IntPtr h) { var s = new StringBuilder(500); SendMessage(h, 13, (IntPtr)500, s); return s.ToString(); }
 public static List<IntPtr> Kids(IntPtr h) { var l = new List<IntPtr>(); EnumChildWindows(h, (k, _) => { l.Add(k); return true; }, IntPtr.Zero); return l; } }
"@
$long = 'C:\Un dossier au nom vraiment long pour remplir la barre\Un autre dossier au nom vraiment très long\Encore un dossier au nom interminable et plus'
$script:Cfg = 'C:\cfg'; New-Item -ItemType Directory C:\cfg, C:\Projets\Client, C:\Depart, C:\Recus, C:\Partira, $long | Out-Null
'un.txt', 'deux.txt' | ForEach-Object { Set-Content "C:\Projets\$_" x }; Set-Content C:\Projets\Client\contrat.txt c; Set-Content C:\Depart\d.txt d; Set-Content C:\Recus\r.txt r; Set-Content C:\Projets\page.html '<p>Essai</p>'
@'
{"version":1,"welcomed":true,"settings":{"theme":"dark"},"zones":[
{"title":"À trier","isInbox":true,"monitorId":"","dx":2200,"dy":40,"w":420,"h":300,"items":[]},
{"title":"Projets","monitorId":"","dx":2200,"dy":400,"w":420,"h":300,"folder":"C:\\Projets"},
{"title":"Reçus de l'année à classer","monitorId":"","dx":1700,"dy":40,"w":420,"h":300,"query":{"folder":"C:\\Recus","if":{}}},
{"title":"Long","monitorId":"","dx":1700,"dy":400,"w":420,"h":300,"folder":"LONG"},
{"title":"Partira","monitorId":"","dx":1700,"dy":700,"w":420,"h":200,"folder":"C:\\Partira"},
{"title":"Absent","monitorId":"","dx":2200,"dy":720,"w":420,"h":200,"folder":"C:\\Nulle part"},
{"title":"Panier","monitorId":"","dx":1200,"dy":700,"w":420,"h":200,"basket":["C:\\Depart\\d.txt"]}]}
'@.Replace('LONG', $long.Replace('\', '\\')) | Set-Content C:\cfg\config.json -Encoding UTF8
Start-Enclave; $ms = Wait-For { (Zones).Count -eq 7 -and (Item 'Projets' 'un.txt') -and (Item 'Panier' 'd.txt') } 15000; Start-Sleep 3
$v = @(Vides 'Panier') + @(Vides 'Projets'); T 'chaque icône est là au démarrage' ($v.Count -eq 0) ($v -join ', ')

$picker = 'Add-Type -TypeDefinition ''using System; using System.Runtime.InteropServices; [ComImport, Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")] public class Fod {} [ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] public interface ISi { void a(IntPtr a, ref Guid b, ref Guid c, out IntPtr d); void b(out ISi p); void GetDisplayName(uint n, [MarshalAs(UnmanagedType.LPWStr)] out string s); } [ComImport, Guid("42f85136-db7e-439c-85f1-e4075d135fc8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] public interface IFd { [PreserveSig] int Show(IntPtr o); void a(uint c, IntPtr s); void b(uint i); void c(out uint i); void d(IntPtr e, out uint k); void e(uint k); void SetOptions(uint o); void f(out uint o); void g(ISi i); void h(ISi i); void i(out ISi i); void j(out ISi i); void k([MarshalAs(UnmanagedType.LPWStr)] string s); void l([MarshalAs(UnmanagedType.LPWStr)] out string s); void m([MarshalAs(UnmanagedType.LPWStr)] string s); void n([MarshalAs(UnmanagedType.LPWStr)] string s); void o([MarshalAs(UnmanagedType.LPWStr)] string s); void GetResult(out ISi i); } public static class Pk { public static string Go() { var f = (IFd)new Fod(); f.SetOptions(0x20 | 0x40); if (f.Show(IntPtr.Zero) != 0) return "Cancel"; ISi r; f.GetResult(out r); string s; r.GetDisplayName(0x80058000, out s); return "OK " + s; } }''; $r = [Pk]::Go()'
$cas = @{
  ouvrir = '$d = New-Object Windows.Forms.OpenFileDialog; $d.InitialDirectory = "C:\Depart"; $d.FileName = "d.txt"'; enregistrer = '$d = New-Object Windows.Forms.SaveFileDialog; $d.InitialDirectory = "C:\Depart"; $d.FileName = "mon rapport.txt"'; long = '$d = New-Object Windows.Forms.SaveFileDialog; $d.InitialDirectory = "' + $long + '"; $d.FileName = "mon rapport.txt"'
  ancienne = '$d = New-Object Windows.Forms.OpenFileDialog; $d.AutoUpgradeEnabled = $false; $d.InitialDirectory = "C:\Depart"'; anciennesave = '$d = New-Object Windows.Forms.SaveFileDialog; $d.AutoUpgradeEnabled = $false; $d.FileName = "vieux.txt"; $d.InitialDirectory = "C:\Depart"'
  deux = '$d = New-Object Windows.Forms.SaveFileDialog; $d.InitialDirectory = "C:\Depart"; [void]$d.ShowDialog(); Start-Sleep 3; $d = New-Object Windows.Forms.SaveFileDialog; $d.InitialDirectory = "C:\Depart"'
}
function Box($kind) {
  $code = if ($kind -eq 'dossiers') { $picker + "; Set-Content C:\cfg-$kind.txt `$r" } elseif ($kind -eq 'message') { 'Add-Type -AssemblyName System.Windows.Forms; [void][Windows.Forms.MessageBox]::Show("Bonjour")' } else { "Add-Type -AssemblyName System.Windows.Forms; $($cas[$kind]); `$r = `$d.ShowDialog(); Set-Content C:\cfg-$kind.txt `"`$r `$(`$d.FileName)`"" }
  Remove-Item "C:\cfg-$kind.txt" -ErrorAction SilentlyContinue; $script:P = Start-Process powershell -ArgumentList '-NoProfile', '-STA', '-WindowStyle', 'Hidden', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))) -PassThru
  [void](Wait-For { $script:B = [U]::Of($P.Id) | Where-Object { $_.Class -eq '#32770' -and $_.Visible } | Select-Object -First 1; $script:B } 15000); $script:Kind = $kind
}
function Again { $script:B = [U]::Of($P.Id) | Where-Object { $_.H -eq $B.H } }
function Bar { [U]::Of($App.Id) | Where-Object { $_.Title -eq 'Dossiers de vos zones' -and $_.Visible } | Select-Object -First 1 }
function Lieu { if ($k = [D]::Kids($B.H) | Where-Object { [D]::C($_) -eq 'ToolbarWindow32' -and [D]::C([D]::GetParent($_)) -eq 'Breadcrumb Parent' } | Select-Object -First 1) { ([D]::T($k)) -replace '^Adresse\s*:\s*' } }
function Nom { [D]::T(([D]::Kids($B.H) | Where-Object { [D]::C($_) -eq 'Edit' -and [D]::GetDlgCtrlID($_) -in 1148, 1001, 1152 } | Select-Object -First 1)) }
function To($title) { $e = El (Bar) "Aller à $title"; if ($e) { [U]::Click($e.Cx, $e.Cy, 1, $false) }; [bool]$e }
function Reply { [void](Wait-For { Test-Path "C:\cfg-$Kind.txt" } 5000); if (Test-Path "C:\cfg-$Kind.txt") { Start-Sleep -Milliseconds 200; Get-Content "C:\cfg-$Kind.txt" } }
function Done { if (-not $P.HasExited) { Stop-Process -Id $P.Id -Force }; Start-Sleep 1 }
function Front { [U]::GetForegroundWindow() -eq $B.H }

Say '# boîte Ouvrir'
Box 'ouvrir'; $ms = Wait-For { Bar }; Start-Sleep 1; Again; $z = Bar; Shot '1-ouvrir.png'; T 'la barre apparaît sous la boîte Ouvrir' ($ms -ge 0 -and $z.Y -ge $B.Y + $B.Ht - 20) "$ms ms ; boîte $(At $B) ; barre $(At $z)"
T 'un bouton par dossier de zone, ni zone classique, ni panier, ni dossier absent' ((El $z 'Aller à Projets') -and (El $z "Aller à Reçus de l'année à classer") -and (El $z 'Aller à Long') -and -not (El $z 'Aller à Absent') -and -not (El $z 'Aller à Panier') -and -not (El $z 'Aller à À trier'))
T 'la boîte garde le clavier' (Front) ([U]::Name([U]::GetForegroundWindow())); $avant = Nom; $x = To 'Projets'; $ms = Wait-For { (Lieu) -eq 'C:\Projets' }; T 'un clic mène au dossier' ($ms -ge 0) "$ms ms ; $(Lieu)"; Start-Sleep 1; T 'le nom du fichier n''a pas changé, rien n''est validé' ((Nom) -eq $avant -and (Front)) "[$(Nom)]"; Shot '2-arrive.png'
[System.Windows.Forms.SendKeys]::SendWait('un.txt{ENTER}'); $r = Reply; T 'on tape le nom aussitôt, le bon fichier s''ouvre' ($r -eq 'OK C:\Projets\un.txt') $r; $ms = Wait-For { -not (Bar) }; T 'la barre part avec la boîte' ($ms -ge 0) "$ms ms"; Done

Say '# boîte Enregistrer'
Box 'enregistrer'; $ms = Wait-For { Bar }; Start-Sleep 1; $x = To "Reçus de l'année à classer"; $ms = Wait-For { (Lieu) -eq 'C:\Recus' }; Start-Sleep 1; T 'une zone intelligente mène au dossier fouillé' ($ms -ge 0 -and (Nom) -eq 'mon rapport') "$ms ms ; $(Lieu) ; [$(Nom)]"
$x = To 'Projets'; $ms = Wait-For { (Lieu) -eq 'C:\Projets' }; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); $r = Reply; T 'Entrée enregistre sous le même nom, dans le nouveau dossier' ($r -eq 'OK C:\Projets\mon rapport.txt') $r; Done
Box 'long'; $x = Wait-For { Bar }; Start-Sleep 1; [void][D]::MoveWindow($B.H, 60, 40, 420, 420, $true); Start-Sleep 1; Again; $z = Bar; Shot '3-etroite.png'; T 'la barre suit la boîte et tient dans l''écran' ([math]::Abs(($z.X + $z.W / 2) - ($B.X + $B.W / 2)) -lt 60 -and $z.Y -ge $B.Y + $B.Ht - 20 -and $z.X -ge 0) "boîte $(At $B) ; barre $(At $z)"
$x = To 'Projets'; $ms = Wait-For { (Lieu) -eq 'C:\Projets' }; T 'marche dans une boîte étroite, au chemin trop long' ($ms -ge 0 -and (Nom) -eq 'mon rapport') "$ms ms ; $(Lieu)"
[void][D]::MoveWindow($B.H, 900, 500, 900, 560, $true); Start-Sleep 1; Again; $z = Bar; T 'sans place dessous, la barre passe au-dessus' ($z.Y + $z.Ht -le $B.Y + 10) "boîte $(At $B) ; barre $(At $z)"
[void][D]::ShowWindow($B.H, 3); Start-Sleep 1; Again; $z = Bar; Shot '4-plein.png'; T 'boîte en plein écran : la barre se pose en haut' ($z.Y -ge 0 -and $z.Y -lt 40) "boîte $(At $B) ; barre $(At $z)"; Done

Say '# anciennes boîtes, choix d''un dossier, message'
Box 'ancienne'; $ms = Wait-For { Bar }; Start-Sleep 1; Shot '5-ancienne.png'; $x = To 'Projets'; Start-Sleep 2; [System.Windows.Forms.SendKeys]::SendWait('un.txt{ENTER}'); $r = Reply; T 'ancienne boîte Ouvrir' ($r -eq 'OK C:\Projets\un.txt') "$ms ms ; $r"; Done
Box 'anciennesave'; $ms = Wait-For { Bar }; Start-Sleep 1; $n = Nom; $x = To 'Projets'; Start-Sleep 2; $n2 = Nom; $e = [D]::Kids($B.H) | Where-Object { [D]::C($_) -eq 'Button' -and [D]::GetDlgCtrlID($_) -eq 1 } | Select-Object -First 1; [void][N.Msg]::PostMessage($e, 0xF5, 0, 0); $r = Reply; T 'ancienne boîte Enregistrer, nom conservé' ($n -eq $n2 -and $r -like 'OK C:\Projets\vieux*') "[$n] [$n2] $r"; Done
Box 'dossiers'; $ms = Wait-For { Bar }; Start-Sleep 1; $x = To 'Projets'; $ms = Wait-For { (Lieu) -eq 'C:\Projets' }; Start-Sleep 1; $ouverte = [bool]([U]::Of($P.Id) | Where-Object { $_.H -eq $B.H -and $_.Visible }); $e = [D]::Kids($B.H) | Where-Object { [D]::C($_) -eq 'Button' -and [D]::GetDlgCtrlID($_) -eq 1 } | Select-Object -First 1; [void][N.Msg]::PostMessage($e, 0xF5, 0, 0); $r = Reply; T 'choix d''un dossier : y va sans valider' ($ms -ge 0 -and $ouverte -and $r -eq 'OK C:\Projets') "$ms ms ; $r"; Done
Box 'message'; Start-Sleep 3; T 'aucune barre à côté d''un simple message' ($B -and -not (Bar)); Done

Say '# clavier'
Box 'ouvrir'; $x = Wait-For { Bar }; Start-Sleep 1; [U]::Keys(0x5B, 0x10, 0x45); Start-Sleep -Milliseconds 600; Shot '6-clavier.png'; $f1 = [Windows.Automation.AutomationElement]::FocusedElement.Current.Name; [U]::Keys(0x27); Start-Sleep -Milliseconds 200; $f2 = [Windows.Automation.AutomationElement]::FocusedElement.Current.Name; T 'le raccourci de Peek donne le clavier à la barre, les flèches circulent' ($f1 -eq 'Aller à Projets' -and $f2 -eq "Aller à Reçus de l'année à classer") "$f1 / $f2"
[U]::Keys(0x1B); Start-Sleep -Milliseconds 400; T 'Échap rend le clavier à la boîte, qui reste ouverte' ((Front) -and (Bar)); [U]::Keys(0x5B, 0x10, 0x45); Start-Sleep -Milliseconds 500; [U]::Keys(0x27); [U]::Keys(0x0D); $ms = Wait-For { (Lieu) -eq 'C:\Recus' }; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('r.txt{ENTER}'); $r = Reply; T 'Entrée y va, puis on tape le nom' ($r -eq 'OK C:\Recus\r.txt') "$ms ms ; $r"; Done
Box 'ouvrir'; $x = Wait-For { Bar }; Start-Sleep 1; [U]::Keys(0x5B, 0x10, 0x45); Start-Sleep -Milliseconds 500; [U]::Keys(0x5B, 0x10, 0x45); $ms = Wait-For { Zones | Where-Object Title -eq 'Rechercher dans toutes les zones' }; T 'le même raccourci une seconde fois ouvre la recherche' ($ms -ge 0) "$ms ms"; [U]::Keys(0x1B); Start-Sleep 1; Done

Say '# historique d''adresses de l''Explorateur'
$K = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths'; New-Item -ItemType Directory C:\Tape -Force | Out-Null
function Typed { $k = Get-Item $K -ErrorAction SilentlyContinue; if ($k) { ($k.GetValueNames() | Sort-Object { [int]($_ -replace '\D') } | ForEach-Object { "$_=$($k.GetValue($_))" }) -join ' ' } }
function Seed($v) { Remove-Item $K -Recurse -ErrorAction SilentlyContinue; New-Item $K -Force | Out-Null; $i = 0; foreach ($x in $v) { $i++; Set-ItemProperty $K "url$i" $x } }
Seed 'C:\Depart', 'C:\Projets'; Box 'enregistrer'; $x = Wait-For { Bar }; Start-Sleep 1; $x = To 'Projets'; $x = Wait-For { (Lieu) -eq 'C:\Projets' }; Start-Sleep 1; $x = To "Reçus de l'année à classer"; $x = Wait-For { (Lieu) -eq 'C:\Recus' }; Start-Sleep 1; [U]::Keys(0x1B); Start-Sleep 3; T 'un dossier choisi dans la barre n''y reste pas, ceux qui y étaient restent' ((Typed) -eq 'url1=C:\Projets url2=C:\Depart') (Typed); Done
Seed 'C:\Depart'; Box 'enregistrer'; $x = Wait-For { Bar }; Start-Sleep 1; $x = To "Reçus de l'année à classer"; $x = Wait-For { (Lieu) -eq 'C:\Recus' }; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('^l'); Start-Sleep -Milliseconds 500; [System.Windows.Forms.SendKeys]::SendWait('^aC:\Tape{ENTER}'); $x = Wait-For { (Lieu) -eq 'C:\Tape' }; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('%{F4}'); Start-Sleep 3; T 'une adresse tapée à la main y reste' ((Typed) -eq 'url1=C:\Tape url2=C:\Depart') (Typed); Done # Échap ne ferme pas la boîte depuis sa barre d'adresse
Seed 'C:\Depart'; Box 'deux'; $x = Wait-For { Bar }; Start-Sleep 1; $x = To "Reçus de l'année à classer"; $x = Wait-For { (Lieu) -eq 'C:\Recus' }; Start-Sleep 1; [U]::Keys(0x1B); Start-Sleep 5; $script:B = [U]::Of($P.Id) | Where-Object { $_.Class -eq '#32770' -and $_.Visible } | Select-Object -First 1; $seconde = [bool]$B; [U]::Keys(0x1B); Start-Sleep 3; T 'une seconde boîte du même logiciel ne l''y remet pas' ($seconde -and (Typed) -eq 'url1=C:\Depart') (Typed); Done
Remove-Item $K -Recurse; Box 'enregistrer'; $x = Wait-For { Bar }; Start-Sleep 1; $x = To 'Projets'; $x = Wait-For { (Lieu) -eq 'C:\Projets' }; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); $r = Reply; Start-Sleep 3; T 'pareil si on enregistre, avec un historique vide' ($r -eq 'OK C:\Projets\mon rapport.txt' -and -not (Typed)) "$r ; [$(Typed)]"; Done

Say '# cas limites'
$i = Item 'Projets' 'Client'; [U]::Click($i.Cx, $i.Cy, 2, $false); $x = Wait-For { Item 'Projets' 'contrat.txt' }; Box 'ouvrir'; $x = Wait-For { Bar }; Start-Sleep 1; $x = To 'Projets'; $ms = Wait-For { (Lieu) -eq 'C:\Projets\Client' }; T 'le sous-dossier ouvert dans la zone est celui de la boîte' ($ms -ge 0) (Lieu)
Remove-Item C:\Partira -Force; $ici = Lieu; $x = To 'Partira'; Start-Sleep 2; T 'dossier effacé entre-temps : la boîte ne bouge pas' ((Lieu) -eq $ici -and (Front)) (Lieu); Done
$x = Zone-Menu 'Long' 'Cacher des captures d''écran'; Box 'ouvrir'; $x = Wait-For { Bar }; Start-Sleep 1; $a = [uint32]0; [void][D]::GetWindowDisplayAffinity((Bar).H, [ref]$a); T 'une zone discrète protège aussi la barre' ($a -eq 0x11) "affinité $a"; Done; $x = Zone-Menu 'Long' 'Cacher des captures d''écran'
$edge = @(Get-ChildItem 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe' -ErrorAction SilentlyContinue)[0]
if ($edge) {
  Start-Process $edge.FullName '--no-first-run --disable-features=msEdgeSidebarV2 file:///C:/Projets/page.html'; Start-Sleep 8; [U]::Keys(0x11, 0x53); $ms = Wait-For { Bar } 8000; Start-Sleep 1; Shot '7-edge.png'; $f = [U]::GetForegroundWindow(); $script:B = [pscustomobject]@{ H = $f }
  if ($ms -ge 0) { $x = To 'Projets'; $m2 = Wait-For { (Lieu) -like 'C:\Projets*' }; T 'marche dans Edge, avec son propre « Enregistrer sous »' ($m2 -ge 0) "$ms ms, $m2 ms ; $(Lieu) ; [$(Nom)]"; [U]::Keys(0x1B); Start-Sleep 1 } else { Say "non testé  Edge : devant $([U]::Name($f))" }
  Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}
$x = Settings 'Options'; $x = Hit 'Montrer les dossiers de mes zones à côté des boîtes Ouvrir et Enregistrer'; Start-Sleep 1; Shot '8-reglage.png'; Box 'ouvrir'; Start-Sleep 3; T 'réglage éteint : aucune barre' ($B -and -not (Bar) -and (Config).settings.dialogs -eq $false); Done
$x = Hit 'Montrer les dossiers de mes zones à côté des boîtes Ouvrir et Enregistrer'; $x = Hit 'Clair'; Start-Sleep 1; $w = Zones | Where-Object Title -like 'Réglages*'; Close-Win $w; Box 'enregistrer'; $ms = Wait-For { Bar }; Start-Sleep 1; Shot '9-clair.png'; T 'réglage rallumé : la barre revient' ($ms -ge 0); Done
# Enclave sans droits d'administrateur face à une boîte qui les a : Windows interdit de lui parler.
Stop-Process -Id $App.Id -Force; Start-Sleep 2; Copy-Item C:\app C:\app2 -Recurse; $x = icacls C:\app2\Enclave.exe /setintegritylevel M; $script:Exe = 'C:\app2\Enclave.exe'; Start-Enclave; $x = Wait-For { Item 'Long' 'x' } 100; $x = Wait-For { (Zones).Count -eq 7 } 15000; Start-Sleep 3; Box 'ouvrir'; Start-Sleep 3; $niveau = (whoami /groups | Select-String 'S-1-16-(\d+)').Matches[0].Groups[1].Value
if ([int]$niveau -gt 8192) { T 'boîte d''un logiciel en administrateur : pas de barre qui ne marcherait pas' ($B -and -not (Bar)) "niveau de la boîte $niveau" } else { Say "non testé  administrateur : les scénarios tournent au niveau $niveau" }; Done
T 'Enclave a survécu, aucune erreur notée' (-not $App.HasExited -and -not (Test-Path C:\cfg\erreurs.log)) $(if (Test-Path C:\cfg\erreurs.log) { Get-Content C:\cfg\erreurs.log -Raw })
Say "$Good réussis, $Bad échec(s)"
