using System.Runtime.InteropServices;
using System.Text;
namespace Spike;

[StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; public int W => R - L; public int H => B - T; public override string ToString() => $"({L},{T}) {W}x{H}"; }

static class N
{
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    public delegate void WinEventProc(IntPtr hook, uint ev, IntPtr hwnd, int obj, int child, uint thread, uint time);
    [DllImport("user32")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32")] public static extern bool EnumChildWindows(IntPtr h, EnumProc p, IntPtr l);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string? c, string? t);
    [DllImport("user32")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
    [DllImport("user32")] public static extern IntPtr GetParent(IntPtr h);
    [DllImport("user32")] public static extern IntPtr GetWindow(IntPtr h, uint c);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32")] public static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32", SetLastError = true)] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
    [DllImport("user32")] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
    [DllImport("user32")] public static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr mod, WinEventProc p, uint pid, uint tid, uint f);
    [DllImport("user32", EntryPoint = "GetWindowLongPtrW")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
    [DllImport("user32", EntryPoint = "SetWindowLongPtrW")] public static extern IntPtr SetWindowLongPtr(IntPtr h, int i, IntPtr v);
    [DllImport("user32", SetLastError = true)] public static extern bool SetWindowDisplayAffinity(IntPtr h, uint a);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern uint RegisterWindowMessage(string s);
    [DllImport("user32")] public static extern IntPtr MonitorFromPoint(POINT p, uint f);
    [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("dwmapi")] public static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int s);
    [DllImport("shell32")] public static extern void SHGetSetSettings(ref SHELLSTATE s, uint mask, bool set);
    [DllImport("shell32", CharSet = CharSet.Unicode, PreserveSig = false)] public static extern void SHGetNameFromIDList(IntPtr pidl, uint sigdn, [MarshalAs(UnmanagedType.LPWStr)] out string name);
    [DllImport("shell32", CharSet = CharSet.Unicode, PreserveSig = false)] public static extern void SHCreateItemFromParsingName(string p, IntPtr bc, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out object o);
    [DllImport("gdi32")] public static extern bool DeleteObject(IntPtr h);
    [StructLayout(LayoutKind.Sequential)] public struct SHELLSTATE { public uint f1; public uint a, b; public int c; public uint d, e, f2; public uint pad1, pad2; }

    public const uint NOSIZE = 1, NOMOVE = 2, NOACTIVATE = 0x10, NOSENDCHANGING = 0x400;
    public static readonly IntPtr BOTTOM = 1, TOPMOST = -1, NOTOPMOST = -2;
    public static string Class(IntPtr h) { var s = new StringBuilder(128); GetClassName(h, s, 128); return s.ToString(); }

    /// SHELLDLL_DefView du bureau, où que l'Explorateur l'ait mise.
    public static IntPtr DefView()
    {
        IntPtr found = 0;
        EnumWindows((h, _) =>
        {
            var c = Class(h);
            if (c is "Progman" or "WorkerW")
                EnumChildWindows(h, (k, _) => { if (Class(k) == "SHELLDLL_DefView") { found = k; return false; } return true; }, 0);
            return found == 0;
        }, 0);
        return found;
    }
    public static IntPtr ListView()
    {
        IntPtr l = 0; var d = DefView();
        if (d != 0) EnumChildWindows(d, (k, _) => { if (Class(k) == "SysListView32") { l = k; return false; } return true; }, 0);
        return l;
    }
    public static IntPtr Host() { var d = DefView(); return d == 0 ? 0 : GetAncestor(d, 2); }

    /// Vrai si a est au-dessus de b dans l'ordre Z.
    public static bool Above(IntPtr a, IntPtr b)
    {
        for (var h = GetWindow(b, 3); h != 0; h = GetWindow(h, 3)) if (h == a) return true;
        return false;
    }
    public static bool ShellHidesIcons() { var s = new SHELLSTATE(); SHGetSetSettings(ref s, 0x4000, false); return (s.f1 & (1u << 12)) != 0; }
}
