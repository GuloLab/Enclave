# Outils des scénarios : souris et clavier simulés, relevé des fenêtres, vérifications.
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
try {
  [void][Windows.Automation.AutomationElement]::RootElement
  $uiaProv = [Reflection.Assembly]::LoadWithPartialName('UIAutomationClientsideProviders')
  if ($uiaProv) { [Windows.Automation.ClientSettings]::RegisterClientSideProviderAssembly($uiaProv.GetName()) }
} catch {}
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public class Win { public IntPtr H; public string Title, Class; public int X, Y, W, Ht; public bool Visible; }
public static class U {
  [DllImport("user32")] static extern bool SetCursorPos(int x, int y); [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e); [DllImport("user32")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  delegate bool P(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(P p, IntPtr l); [DllImport("user32")] static extern bool EnumChildWindows(IntPtr h, P p, IntPtr l); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r); [DllImport("user32")] static extern IntPtr WindowFromPoint(POINT p); [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f); [DllImport("user32")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r); [DllImport("kernel32")] static extern bool QueryProcessCycleTime(IntPtr h, out ulong c);
  [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; } [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(1, 0, 0, 0, IntPtr.Zero); }
  public static void Down(bool right) { mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); } public static void Up(bool right) { mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); }
  public static void Wheel(int d) { mouse_event(0x800, 0, 0, d, IntPtr.Zero); }
  public static void Click(int x, int y, int n, bool right) { Move(x, y); Thread.Sleep(80); for (int i = 0; i < n; i++) { Down(right); Thread.Sleep(50); Up(right); Thread.Sleep(80); } }
  public static void Drag(int x, int y, int x2, int y2, int steps, int hold) { Move(x, y); Thread.Sleep(120); Down(false); Thread.Sleep(80); for (int i = 1; i <= steps; i++) { Move(x + (x2 - x) * i / steps, y + (y2 - y) * i / steps); Thread.Sleep(16); } Thread.Sleep(hold); Up(false); }
  public static void Keys(params int[] k) { foreach (var c in k) { keybd_event((byte)c, 0, 0, IntPtr.Zero); Thread.Sleep(30); } Array.Reverse(k); foreach (var c in k) { keybd_event((byte)c, 0, 2, IntPtr.Zero); Thread.Sleep(20); } }
  public static void Hold(int k, bool down) { keybd_event((byte)k, 0, down ? 0u : 2u, IntPtr.Zero); Thread.Sleep(40); }
  static Win Make(IntPtr h) { var t = new StringBuilder(200); GetWindowText(h, t, 200); var c = new StringBuilder(200); GetClassName(h, c, 200); RECT r; GetWindowRect(h, out r); return new Win { H = h, Title = t.ToString(), Class = c.ToString(), X = r.L, Y = r.T, W = r.R - r.L, Ht = r.B - r.T, Visible = IsWindowVisible(h) }; }
  [DllImport("user32")] static extern IntPtr GetTopWindow(IntPtr h); [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint c); [DllImport("user32")] static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
  /// Fenêtres de premier niveau du haut vers le bas ; ^ : toujours visible ; (x) : cachée ; {…} : son propriétaire.
  public static string Order(int pid) { var s = new StringBuilder(); for (var h = GetTopWindow(IntPtr.Zero); h != IntPtr.Zero; h = GetWindow(h, 2)) { int p; GetWindowThreadProcessId(h, out p); var w = Make(h); if (p != pid && !(w.Visible && w.Class != "WorkerW")) continue; var o = GetWindow(h, 4); s.Append(" > " + (w.Title == "" ? w.Class.Substring(0, Math.Min(12, w.Class.Length)) : w.Title) + (((long)GetWindowLongPtr(h, -20) & 8) != 0 ? "^" : "") + (w.Visible ? "" : "(x)") + (o == IntPtr.Zero ? "" : "{" + Make(o).Title + "/" + Make(o).Class + "}")); } return s.ToString(); }
  public static string Name(IntPtr h) { var w = Make(h); return w.Class + " [" + w.Title + "]"; }
  public static Win[] Of(int pid) { var l = new List<Win>(); EnumWindows((h, _) => { int p; GetWindowThreadProcessId(h, out p); if (p == pid) l.Add(Make(h)); return true; }, IntPtr.Zero); return l.ToArray(); }
  public static Win[] Class(string cls) { var l = new List<Win>(); EnumWindows((h, _) => { var w = Make(h); if (w.Class == cls) l.Add(w); return true; }, IntPtr.Zero); return l.ToArray(); }
  public static bool NativeIcons() { bool shown = false; EnumWindows((h, _) => { if (Make(h).Class != "Progman" && Make(h).Class != "WorkerW") return true; EnumChildWindows(h, (k, __) => { var w = Make(k); if (w.Class == "SysListView32" && w.Visible) shown = true; return true; }, IntPtr.Zero); return true; }, IntPtr.Zero); return shown; }
  public static int PidAt(int x, int y) { int p; GetWindowThreadProcessId(WindowFromPoint(new POINT { X = x, Y = y }), out p); return p; } public static IntPtr At(int x, int y) { return GetAncestor(WindowFromPoint(new POINT { X = x, Y = y }), 2); }
  /// Plus longue absence de réponse d'une fenêtre, en ms.
  public static double Hang(IntPtr h, int ms) { var all = Stopwatch.StartNew(); double max = 0; while (all.ElapsedMilliseconds < ms) { var s = Stopwatch.StartNew(); IntPtr r; SendMessageTimeout(h, 0, IntPtr.Zero, IntPtr.Zero, 0, 5000, out r); max = Math.Max(max, s.Elapsed.TotalMilliseconds); Thread.Sleep(5); } return max; }
  public static ulong Cycles(Process p) { ulong c; QueryProcessCycleTime(p.Handle, out c); return c; }
}
'@
$script:Good = 0; $script:Bad = 0; $Exe = 'C:\app\Enclave.exe'; $Desk = [Environment]::GetFolderPath('Desktop')
function T($name, $ok, $detail = '') { if ($ok) { $script:Good++; Say "ok     $name  $detail" } else { $script:Bad++; Say "ECHEC  $name  $detail"; if ($script:App -and -not $script:App.HasExited) { $v = [U]::Of($script:App.Id) | Where-Object Visible; $k = $v | Select-Object -First 1; if ($k) { Say ("       réponse en {0:F0} ms ; fenêtres : {1}" -f [U]::Hang($k.H, 100), (($v | ForEach-Object { "$($_.Title) $(At $_)" }) -join ' ; ')); Say "       devant : $([U]::Name([U]::GetForegroundWindow()))" } }; Shot ("echec-{0:D2}.png" -f $script:Bad) } }
function Wait-For([scriptblock]$c, $ms = 5000) { $s = [Diagnostics.Stopwatch]::StartNew(); while ($s.ElapsedMilliseconds -lt $ms) { if (& $c) { return [int]$s.ElapsedMilliseconds }; Start-Sleep -Milliseconds 40 }; -1 }
function Start-Enclave([string[]]$more = @()) { $script:App = Start-Process $Exe -ArgumentList (@('--config', $script:Cfg) + $more) -PassThru; $script:App.Handle | Out-Null }
function Zones { @([U]::Of($script:App.Id) | Where-Object { ($_.Class -like 'HwndWrapper*' -or $_.Class -like 'Enclave.*') -and $_.Visible -and $_.W -gt 60 -and $_.X -gt -10000 }) }
function Zone($title) { Zones | Where-Object Title -eq $title | Select-Object -First 1 }
function Items($win) { if (-not $win) { return }; $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::ListItem); @([Windows.Automation.AutomationElement]::FromHandle($win.H).FindAll('Descendants', $c) | Where-Object { -not $_.Current.BoundingRectangle.IsEmpty } | ForEach-Object { $r = $_.Current.BoundingRectangle; [pscustomobject]@{ Name = $_.Current.Name; X = $r.X; Y = $r.Y; Cx = [int]($r.X + $r.Width / 2); Cy = [int]($r.Y + 24) } }) }
function Item($zone, $name) { Items (Zone $zone) | Where-Object Name -eq $name | Select-Object -First 1 }
function Press($win, $button) { $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $button; $e = [Windows.Automation.AutomationElement]::FromHandle($win.H).FindFirst('Descendants', $c); $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
function Config { Get-Content "$script:Cfg\config.json" -Raw -Encoding UTF8 | ConvertFrom-Json }
function Content { (Get-ChildItem $Desk -Recurse -File | Sort-Object FullName | ForEach-Object { "$($_.FullName.Substring($Desk.Length))=$((Get-FileHash $_.FullName).Hash)" }) -join '|' }
# Éléments d'une zone dont l'icône manque : à sa place, le fond presque uni.
function Vides($titre) { $i = New-Object Drawing.Bitmap 36, 36; $k = [Drawing.Graphics]::FromImage($i); foreach ($e in Items (Zone $titre)) { $k.CopyFromScreen($e.Cx - 18, $e.Cy - 18, 0, 0, $i.Size); $l = for ($x = 0; $x -lt 36; $x += 2) { for ($y = 0; $y -lt 36; $y += 2) { $i.GetPixel($x, $y).GetBrightness() } }; $m = $l | Measure-Object -Minimum -Maximum; if ($m.Maximum - $m.Minimum -lt 0.15) { $e.Name } } }
function At($w) { "$($w.X),$($w.Y) $($w.W)x$($w.Ht)" }
# Fenêtre ordinaire qui couvre presque tout l'écran.
function Cover($exe = 'powershell') { $p = Start-Process $exe -ArgumentList '-NoProfile -WindowStyle Hidden -Command "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = ''Couverture''; $f.StartPosition = ''Manual''; $f.Left = 20; $f.Top = 0; $f.Width = 2700; $f.Height = 1040; [Windows.Forms.Application]::Run($f)"' -PassThru; Wait-For { @([U]::Of($p.Id) | Where-Object { $_.Title -eq 'Couverture' -and $_.Visible }).Count } 15000 | Out-Null; Start-Sleep 1; $f = [U]::Of($p.Id) | Where-Object Title -eq 'Couverture' | Select-Object -First 1; [U]::Click($f.X + 300, $f.Y + 15, 1, $false); Start-Sleep -Milliseconds 300; $p }
# Clique un élément nommé dans n'importe quelle fenêtre visible d'Enclave.
function Hit($name) {
  $names = @($name)
  if ($name -like "*$([char]0x2026)*") { $names += ($name -replace [char]0x2026, '.') }
  foreach ($nm in $names) {
    $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $nm
    foreach ($w in [U]::Of($script:App.Id) | Where-Object Visible) {
      try {
        $root = [Windows.Automation.AutomationElement]::FromHandle($w.H)
        foreach ($e in $root.FindAll('Subtree', $c)) {
          if ($w.Class -eq '#32768' -and -not $e.Current.BoundingRectangle.IsEmpty) {
            $r = $e.Current.BoundingRectangle
            [U]::Click([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2), 1, $false)
            return $true
          }
          foreach ($p in $e.GetSupportedPatterns()) {
            $k = $p.ProgrammaticName; $o = $e.GetCurrentPattern($p)
            if ($k -like 'Invoke*') { $o.Invoke(); return $true }
            if ($k -like 'Toggle*') { $o.Toggle(); return $true }
            if ($k -like 'SelectionItem*') { $o.Select(); return $true }
            if ($k -like 'ExpandCollapse*') { $o.Expand(); return $true }
          }
        }
      } catch {}
    }
  }
  $false
}
function Zone-Menu($title, $entry, $sub = '') { $w = Zone $title; [U]::Click($w.X + 120, $w.Y + 16, 1, $true); Start-Sleep -Milliseconds 700; $r = Hit $entry; if ($sub) { Start-Sleep -Milliseconds 700; $r = Hit $sub }; Start-Sleep 1; $r }
# Élément nommé d'une fenêtre, avec son centre.
function El($win, $name) { if (-not $win) { return }; $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $name; $e = @([Windows.Automation.AutomationElement]::FromHandle($win.H).FindAll('Descendants', $c)) | Sort-Object { $_.Current.ControlType -ne [Windows.Automation.ControlType]::Button } | Select-Object -First 1; if ($e) { $r = $e.Current.BoundingRectangle; [pscustomobject]@{ E = $e; Cx = [int]($r.X + $r.Width / 2); Cy = [int]($r.Y + $r.Height / 2); W = $r.Width } } }
function Shows($win, $like) { @([Windows.Automation.AutomationElement]::FromHandle($win.H).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like -and -not $_.Current.IsOffscreen }).Count -gt 0 }
# Premier élément visible dont le nom suit un modèle.
function Like($win, $like) { if (-not $win) { return }; $e = @([Windows.Automation.AutomationElement]::FromHandle($win.H).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)) | Where-Object { $_.Current.Name -like $like -and -not $_.Current.IsOffscreen } | Select-Object -First 1; if ($e) { $r = $e.Current.BoundingRectangle; [pscustomobject]@{ E = $e; Name = $e.Current.Name; Cx = [int]($r.X + $r.Width / 2); Cy = [int]($r.Y + $r.Height / 2) } } }
function Settings($page) { $x = Tray-Menu 'Réglages…'; Start-Sleep 1; $x = Hit $page; Start-Sleep 1; Zones | Where-Object Title -like 'Réglages*' | Select-Object -First 1 }
function Close-Win($w) { [void][N.Msg]::PostMessage($w.H, 0x10, 0, 0); Start-Sleep -Milliseconds 800 }
function Pick($field, $choice) { $w = Zones | Where-Object Title -like 'Réglages*'; $b = Like $w "$field : *"; $b.E.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 700; $r = Hit $choice; Start-Sleep -Milliseconds 700; $r }
function Chosen($zone) { $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.SelectionItemPattern]::IsSelectedProperty), $true; @([Windows.Automation.AutomationElement]::FromHandle((Zone $zone).H).FindAll('Descendants', $c) | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::ListItem } | ForEach-Object { $_.Current.Name }) }
function Names($zone) { (Items (Zone $zone) | ForEach-Object Name) -join ', ' }
function Type-In($win, $name, $text) { $c = New-Object Windows.Automation.AndCondition (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $name), (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Edit)); $e = @([Windows.Automation.AutomationElement]::FromHandle($win.H).FindAll('Descendants', $c)) | Select-Object -Last 1; $e.SetFocus(); Start-Sleep -Milliseconds 300; [U]::Keys(0x11, 0x41); [System.Windows.Forms.SendKeys]::SendWait($text + '{ENTER}'); Start-Sleep -Milliseconds 700 }
Add-Type -Name Msg -Namespace N -MemberDefinition '[DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);'
function Tray-Menu($entry) { $w = [U]::Of($script:App.Id) | Where-Object Title -eq 'Enclave.Notification' | Select-Object -First 1; [void][N.Msg]::PostMessage($w.H, 0x8001, 0, 0x205); Start-Sleep 1; Shot 'menu-notification.png'; Hit $entry }
