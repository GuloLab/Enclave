# Script de preuve P0 exécuté dans Windows Sandbox (invisible, muette).
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public class Win { public IntPtr H; public string Title, Class; public int X, Y, W, Ht; public bool Visible; }
public static class U {
  delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr h, P p, IntPtr l);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] public static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("kernel32")] static extern bool QueryProcessCycleTime(IntPtr h, out ulong c);
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  static Win Make(IntPtr h) { var t = new StringBuilder(200); GetWindowText(h, t, 200); var c = new StringBuilder(200); GetClassName(h, c, 200); RECT r; GetWindowRect(h, out r); return new Win { H = h, Title = t.ToString(), Class = c.ToString(), X = r.L, Y = r.T, W = r.R - r.L, Ht = r.B - r.T, Visible = IsWindowVisible(h) }; }
  public static Win[] Of(int pid) { var l = new List<Win>(); EnumWindows((h, _) => { int p; GetWindowThreadProcessId(h, out p); if (p == pid) l.Add(Make(h)); return true; }, IntPtr.Zero); return l.ToArray(); }
  public static Win[] Class(string cls) { var l = new List<Win>(); EnumWindows((h, _) => { var w = Make(h); if (w.Class == cls) l.Add(w); return true; }, IntPtr.Zero); return l.ToArray(); }
  public static bool NativeIcons() { bool shown = false; EnumWindows((h, _) => { var c = Make(h).Class; if (c != "Progman" && c != "WorkerW") return true; EnumChildWindows(h, (k, __) => { var w = Make(k); if (w.Class == "SysListView32" && w.Visible) shown = true; return true; }, IntPtr.Zero); return true; }, IntPtr.Zero); return shown; }
  public static void Keys(params int[] k) { foreach (var c in k) { keybd_event((byte)c, 0, 0, IntPtr.Zero); Thread.Sleep(30); } Array.Reverse(k); foreach (var c in k) { keybd_event((byte)c, 0, 2, IntPtr.Zero); Thread.Sleep(20); } }
  public static ulong Cycles(Process p) { ulong c; QueryProcessCycleTime(p.Handle, out c); return c; }
}
'@

$out = 'C:\out\resultat.txt'
$lines = New-Object Collections.Generic.List[string]
function Say($s) { $lines.Add($s); $s | Out-File -FilePath $out -Append -Encoding UTF8 }
function Wait-For([scriptblock]$c, $ms = 10000) { $s = [Diagnostics.Stopwatch]::StartNew(); while ($s.ElapsedMilliseconds -lt $ms) { if (& $c) { return [int]$s.ElapsedMilliseconds }; Start-Sleep -Milliseconds 15 }; -1 }

$exe = 'C:\app\enclave-poc.exe'
$sz = (Get-Item $exe).Length
Say ("EXE bytes={0} ({1:F2} Mio)" -f $sz, ($sz / 1MB))

# --- PoC 1 : 10 zones D2D/WIC + grain 1.8% + UIA + WDA_EXCLUDEFROMCAPTURE + Win+D ---
Say '# PoC 1'
$sw = [Diagnostics.Stopwatch]::StartNew()
$p1 = Start-Process $exe -ArgumentList '--poc1', 'C:\poc1' -PassThru
$ms1 = Wait-For { (@([U]::Of($p1.Id) | Where-Object { $_.Class -eq 'Enclave.Zone' -and $_.Visible -and $_.W -gt 100 })).Count -eq 10 } 10000
$startMs = $sw.ElapsedMilliseconds
Start-Sleep -Seconds 2
$p1.Refresh()
$ram1 = $p1.PrivateMemorySize64 / 1MB
$c0 = [U]::Cycles($p1); $t0 = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Seconds 5; $c1 = [U]::Cycles($p1)
$cpuPct = (($c1 - $c0) / $t0.Elapsed.TotalSeconds) / 3.2e7 / 4
$z1 = [U]::Of($p1.Id) | Where-Object { $_.Title -eq 'Zone 1' } | Select-Object -First 1
$aff1 = [uint32]0; [void][U]::GetWindowDisplayAffinity($z1.H, [ref]$aff1)

$root1 = [Windows.Automation.AutomationElement]::FromHandle($z1.H)
$liCond = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::ListItem)
$btnCond = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), 'Enrouler'
$liCount = $root1.FindAll('Descendants', $liCond).Count
$firstLi = $root1.FindFirst('Descendants', $liCond)
$selOk = $false
if ($firstLi) {
  $sp = $firstLi.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern)
  $sp.Select()
  $selOk = $sp.Current.IsSelected
}
$btn = $root1.FindFirst('Descendants', $btnCond)
$invOk = $false
if ($btn) {
  $btn.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
  Start-Sleep -Milliseconds 200
  $z1After = [U]::Of($p1.Id) | Where-Object { $_.H -eq $z1.H } | Select-Object -First 1
  $invOk = ($z1After.Ht -eq 34)
}
Say ("PoC1 start={0}ms (wait={1}ms) ram={2:F2}Mo cpu4={3:F4}% aff=0x{4:X} listItems={5} select={6} invokeRoll={7}" -f $startMs, $ms1, $ram1, $cpuPct, $aff1, $liCount, $selOk, $invOk)
Stop-Process -Id $p1.Id -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500

# --- PoC 2 : FileOp, Oplock, FileId, PIDL trap, Watchdog, ShellHost ---
Say '# PoC 2'
New-Item -ItemType Directory -Force C:\poc\Factures, C:\traces | Out-Null
Add-Type -OutputType WindowsApplication -OutputAssembly C:\poc\Factures.exe -TypeDefinition 'class P { static void Main() { System.IO.File.WriteAllText("C:\\traces\\piege.txt", "boom"); } }'
(Get-Item C:\poc\Factures.exe).Attributes = 'Hidden'
$p2 = Start-Process $exe -ArgumentList '--poc2', 'C:\out\poc2.json' -PassThru
$ms2 = Wait-For { Test-Path C:\out\poc2.json } 15000
Start-Sleep -Seconds 2
$p2Json = if (Test-Path C:\out\poc2.json) { Get-Content C:\out\poc2.json -Raw } else { '{}' }
$p2Obj = $p2Json | ConvertFrom-Json
$wdRam = -1.0
if ($p2Obj.watchdog_pid -gt 0) {
  $wd = Get-Process -Id $p2Obj.watchdog_pid -ErrorAction SilentlyContinue
  if ($wd) { $wd.Refresh(); $wdRam = $wd.PrivateMemorySize64 / 1MB }
}
Stop-Process -Id $p2.Id -Force -ErrorAction SilentlyContinue
$restoreMs = Wait-For { [U]::NativeIcons() } 5000
Start-Sleep -Milliseconds 500
$trapHit = Test-Path C:\traces\piege.txt
Say ("PoC2 json={0} wdRam={1:F2}Mo restoreMs={2}ms trapHit={3}" -f $p2Json, $wdRam, $restoreMs, $trapHit)

# Shell-host menu
Set-Content C:\poc\menu_test.txt 'hello'
$pm = Start-Process $exe -ArgumentList '--poc2-menu', 'C:\out\poc2_menu.json', 'C:\poc\menu_test.txt' -PassThru
$msMenu = Wait-For { @([U]::Class('#32768') | Where-Object Visible).Count -gt 0 } 10000
$menuJson = if (Test-Path C:\out\poc2_menu.json) { Get-Content C:\out\poc2_menu.json -Raw } else { '{}' }
$menuObj = $menuJson | ConvertFrom-Json
$shRam = -1.0
if ($menuObj.shell_host_pid -gt 0) {
  $sh = Get-Process -Id $menuObj.shell_host_pid -ErrorAction SilentlyContinue
  if ($sh) { $sh.Refresh(); $shRam = $sh.PrivateMemorySize64 / 1MB }
}
[U]::Keys(0x1B)
Start-Sleep -Milliseconds 300
if ($menuObj.shell_host_pid -gt 0) { Stop-Process -Id $menuObj.shell_host_pid -Force -ErrorAction SilentlyContinue }
Say ("PoC2_menu json={0} popupMs={1}ms shellHostRam={2:F2}Mo" -f $menuJson, $msMenu, $shRam)

# --- PoC 3 : OLE DnD + IconLoader LRU ---
Say '# PoC 3'
$p3 = Start-Process $exe -ArgumentList '--poc3', 'C:\out\poc3.json' -PassThru
$ms3 = Wait-For { Test-Path C:\out\poc3.json } 15000
Start-Sleep -Milliseconds 300
$p3Json = if (Test-Path C:\out\poc3.json) { Get-Content C:\out\poc3.json -Raw } else { '{}' }
Say ("PoC3 wait={0}ms json={1}" -f $ms3, $p3Json)

# --- PoC 4 : SettingsWindow native + UIA + WDA ---
Say '# PoC 4'
$sw4 = [Diagnostics.Stopwatch]::StartNew()
$p4 = Start-Process $exe -ArgumentList '--poc4' -PassThru
$ms4 = Wait-For { (@([U]::Of($p4.Id) | Where-Object { $_.Class -eq 'Enclave.Settings' -and $_.Visible })).Count -gt 0 } 10000
$open4Ms = $sw4.ElapsedMilliseconds
$sWin = [U]::Of($p4.Id) | Where-Object { $_.Class -eq 'Enclave.Settings' } | Select-Object -First 1
$aff4 = [uint32]0; [void][U]::GetWindowDisplayAffinity($sWin.H, [ref]$aff4)
$p4.Refresh(); $ram4 = $p4.PrivateMemorySize64 / 1MB
$root4 = [Windows.Automation.AutomationElement]::FromHandle($sWin.H)
$editCond = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Edit)
$btn4Cond = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), 'Enregistrer'
$editOk = ($null -ne $root4.FindFirst('Descendants', $editCond))
$btn4Ok = ($null -ne $root4.FindFirst('Descendants', $btn4Cond))
[void][U]::PostMessage($sWin.H, 0x10, 0, 0)
Start-Sleep -Milliseconds 500
Say ("PoC4 open={0}ms (wait={1}ms) ram={2:F2}Mo aff=0x{3:X} editUia={4} btnUia={5} closed={6}" -f $open4Ms, $ms4, $ram4, $aff4, $editOk, $btn4Ok, $p4.HasExited)
