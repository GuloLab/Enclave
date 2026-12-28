# Lance un programme sur un bureau Windows séparé : rien n'apparaît à l'écran ni dans la barre des tâches.
if (-not ('HiddenDesktop' -as [type])) {
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.ComponentModel; using System.Runtime.InteropServices; using System.Text;
public static class HiddenDesktop {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct SI { public int cb; public string r, desk, title; public int x,y,xs,ys,xc,yc,fill,flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
  delegate bool EP(IntPtr h, IntPtr l);
  [DllImport("user32", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr CreateDesktop(string n, IntPtr a, IntPtr b, int f, uint acc, IntPtr s);
  [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool CreateProcess(string app, StringBuilder cmd, IntPtr a, IntPtr b, bool inh, uint f, IntPtr env, string dir, ref SI si, out PI pi);
  [DllImport("user32")] static extern bool EnumDesktopWindows(IntPtr d, EP p, IntPtr l);
  [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  static IntPtr _d; const string Name = "EnclaveTests";
  public static int Start(string cmd) {
    if (_d == IntPtr.Zero) _d = CreateDesktop(Name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
    if (_d == IntPtr.Zero) throw new Win32Exception();
    var si = new SI(); si.cb = Marshal.SizeOf(typeof(SI)); si.desk = "WinSta0\\" + Name; PI pi;
    if (!CreateProcess(null, new StringBuilder(cmd), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, null, ref si, out pi)) throw new Win32Exception();
    return pi.pid; }
  public static string[] Windows() { var l = new List<string>(); EnumDesktopWindows(_d, (h, _) => { if (IsWindowVisible(h)) { var s = new StringBuilder(200); GetClassName(h, s, 200); int p; GetWindowThreadProcessId(h, out p); l.Add(p + " " + s); } return true; }, IntPtr.Zero); return l.ToArray(); }
}
'@ }
