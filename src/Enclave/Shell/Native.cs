using System.Runtime.InteropServices;
using System.Text;
namespace Enclave.Shell;

[StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
[StructLayout(LayoutKind.Sequential)] struct SIZE { public int W, H; }
[StructLayout(LayoutKind.Sequential)]
struct RECT
{
    public int L, T, R, B;
    public readonly Core.Box ToBox() => new(L, T, R - L, B - T);
}
[StructLayout(LayoutKind.Sequential)] struct WINDOWPOS { public IntPtr Hwnd, After; public int X, Y, W, H; public uint Flags; }

static class Native
{
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    public delegate bool MonitorProc(IntPtr m, IntPtr dc, ref RECT r, IntPtr l);
    public delegate void WinEventProc(IntPtr hook, uint ev, IntPtr hwnd, int obj, int child, uint thread, uint time);
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct MONITORINFOEX { public int Size; public RECT Monitor, Work; public uint Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct DISPLAY_DEVICE { public int Size; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Text; public uint Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Key; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct SHELLEXECUTEINFO { public int Size; public uint Mask; public IntPtr Hwnd; public string? Verb, File, Parameters, Directory; public int Show; public IntPtr App, IdList; public string? Class; public IntPtr Key; public uint HotKey; public IntPtr Icon, Process; }
    [StructLayout(LayoutKind.Sequential)] public struct RAWINPUTDEVICE { public ushort Page, Usage; public uint Flags; public IntPtr Target; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct NOTIFYICONDATA
    {
        public int Size; public IntPtr Hwnd; public uint Id, Flags, Callback; public IntPtr Icon; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Tip;
        public uint State, StateMask; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Info; public uint Version; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string Title; public uint InfoFlags; public Guid Guid; public IntPtr BalloonIcon;
    }

    [DllImport("user32")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32")] public static extern bool EnumChildWindows(IntPtr h, EnumProc p, IntPtr l);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
    [DllImport("user32")] public static extern IntPtr GetWindow(IntPtr h, uint c);
    [DllImport("user32")] public static extern bool IsWindow(IntPtr h);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32")] public static extern IntPtr GetParent(IntPtr h);
    [DllImport("user32")] public static extern int GetDlgCtrlID(IntPtr h);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint ms, out IntPtr r);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, StringBuilder l, uint f, uint ms, out IntPtr r);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
    [DllImport("user32")] public static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32")] public static extern short GetAsyncKeyState(int k);
    [DllImport("user32")] public static extern uint GetDoubleClickTime();
    [DllImport("user32")] public static extern IntPtr SetCapture(IntPtr h);
    [DllImport("user32")] public static extern bool ReleaseCapture();
    [DllImport("user32")] public static extern IntPtr SetTimer(IntPtr h, IntPtr id, uint ms, IntPtr proc);
    [DllImport("user32")] public static extern int GetSystemMetrics(int i);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32")] public static extern bool AllowSetForegroundWindow(int pid);
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
    [DllImport("user32")] public static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr mod, WinEventProc p, uint pid, uint tid, uint f);
    [DllImport("user32")] public static extern bool UnhookWinEvent(IntPtr h);
    [DllImport("user32", EntryPoint = "GetWindowLongPtrW")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
    [DllImport("user32", EntryPoint = "SetWindowLongPtrW")] public static extern IntPtr SetWindowLongPtr(IntPtr h, int i, IntPtr v);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern uint RegisterWindowMessage(string s);
    [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32")] public static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, MonitorProc p, IntPtr l);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern bool GetMonitorInfo(IntPtr m, ref MONITORINFOEX i);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern bool EnumDisplayDevices(string? dev, uint i, ref DISPLAY_DEVICE d, uint f);
    [DllImport("shcore")] public static extern int GetDpiForMonitor(IntPtr m, int type, out uint x, out uint y);
    [DllImport("user32", SetLastError = true)] public static extern bool RegisterRawInputDevices([In] RAWINPUTDEVICE[] d, uint n, uint size);
    [DllImport("user32")] public static extern unsafe uint GetRawInputData(IntPtr h, uint cmd, byte* data, ref uint size, uint header);
    [DllImport("user32")] public static extern IntPtr CreatePopupMenu();
    [DllImport("user32")] public static extern bool DestroyMenu(IntPtr m);
    [DllImport("user32", SetLastError = true)] public static extern int TrackPopupMenuEx(IntPtr m, uint f, int x, int y, IntPtr h, IntPtr p);
    [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32")] public static extern IntPtr CreateIconFromResourceEx(byte[] b, uint n, bool icon, uint ver, int w, int h, uint f);
    [DllImport("user32")] public static extern bool DestroyIcon(IntPtr h);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern bool AppendMenu(IntPtr m, uint f, IntPtr id, string? text);
    [DllImport("user32", SetLastError = true)] public static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint key);
    [DllImport("user32")] public static extern bool UnregisterHotKey(IntPtr h, int id);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr CreateWindowEx(uint ex, string cls, string? title, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr instance, IntPtr p);
    [DllImport("user32")] public static extern bool DestroyWindow(IntPtr h);
    [DllImport("user32")] public static extern bool SetLayeredWindowAttributes(IntPtr h, uint key, byte alpha, uint f);
    [DllImport("user32")] static extern bool SetWindowDisplayAffinity(IntPtr h, uint a);
    [DllImport("kernel32")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr p, uint f, StringBuilder name, ref int size);
    [DllImport("dwmapi")] public static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int s);
    [DllImport("dwmapi")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int s);
    [DllImport("gdi32")] public static extern bool DeleteObject(IntPtr h);
    [DllImport("ole32")] public static extern int OleFlushClipboard();
    [DllImport("shell32", CharSet = CharSet.Unicode)] public static extern bool Shell_NotifyIcon(uint msg, ref NOTIFYICONDATA d);
    [DllImport("shell32", CharSet = CharSet.Unicode, PreserveSig = false)] public static extern void SHCreateItemFromParsingName(string p, IntPtr bc, in Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object o);
    [DllImport("shell32", CharSet = CharSet.Unicode, PreserveSig = false)] public static extern void SHGetKnownFolderPath(in Guid id, uint f, IntPtr token, [MarshalAs(UnmanagedType.LPWStr)] out string path);
    [DllImport("shell32", CharSet = CharSet.Unicode)] public static extern int SHParseDisplayName(string n, IntPtr bc, out IntPtr pidl, uint f, out uint attr);
    [DllImport("shell32", CharSet = CharSet.Unicode)] public static extern bool ShellExecuteEx(ref SHELLEXECUTEINFO i);
    [DllImport("shell32", PreserveSig = false)] public static extern void SHCreateShellItemArrayFromIDLists(uint n, [In] IntPtr[] pidls, [MarshalAs(UnmanagedType.IUnknown)] out object o);

    public const uint NOSIZE = 1, NOMOVE = 2, NOZORDER = 4, NOACTIVATE = 0x10;
    /// <summary>Change l'ordre d'une zone sans l'activer. Sans NOOWNERZORDER (0x200), Windows range la zone qui a eu le clavier
    /// derrière sa propre fenêtre de saisie (IME) et elle reste cachée après Win+D.</summary>
    public const uint ORDER = NOSIZE | NOMOVE | NOACTIVATE | 0x200;
    public const int EXSTYLE = -20, EX_TOOLWINDOW = 0x80, EX_NOACTIVATE = 0x08000000;
    public static readonly IntPtr BOTTOM = 1, TOPMOST = -1, NOTOPMOST = -2;

    public static string Class(IntPtr h) { var s = new StringBuilder(128); GetClassName(h, s, 128); return s.ToString(); }
    /// <summary>Envoie un message à une fenêtre d'un autre logiciel, sans l'attendre plus de 3 s.</summary>
    /// <returns>Faux si elle ne répond pas.</returns>
    public static bool Send(IntPtr h, uint m, IntPtr w, string l) => SendMessageTimeout(h, m, w, l, 2, 3000, out _) != 0;
    public static bool Send(IntPtr h, uint m, IntPtr w, IntPtr l) => SendMessageTimeout(h, m, w, l, 2, 3000, out _) != 0;
    /// <summary>Texte d'un champ d'un autre logiciel ; vide s'il ne répond pas.</summary>
    public static string Text(IntPtr h) { var s = new StringBuilder(4096); return SendMessageTimeout(h, 13, s.Capacity, s, 2, 3000, out _) != 0 ? s.ToString() : ""; }
    public static bool Above(IntPtr a, IntPtr b) { for (var h = GetWindow(b, 3); h != 0; h = GetWindow(h, 3)) if (h == a) return true; return false; }
    public static uint Pid(IntPtr h) { GetWindowThreadProcessId(h, out var p); return p; }
    /// <summary>Retire une fenêtre des captures et des partages d'écran. Avant Windows 10 2004, elle y apparaît en noir.</summary>
    /// <returns>Faux si Windows refuse : la fenêtre reste alors visible dans les captures.</returns>
    public static bool Guard(IntPtr h, bool on) => on ? SetWindowDisplayAffinity(h, 0x11) || SetWindowDisplayAffinity(h, 1) : SetWindowDisplayAffinity(h, 0);
    /// <summary>Nom du programme d'une fenêtre, sans « .exe » ; vide s'il n'est pas lisible.</summary>
    public static string Program(IntPtr h)
    {
        uint pid = Pid(h); var name = Name(pid);
        if (name.Equals("ApplicationFrameHost", StringComparison.OrdinalIgnoreCase)) EnumChildWindows(h, (k, _) => { if (Pid(k) == pid) return true; name = Name(Pid(k)); return false; }, 0); // application du Store : le vrai programme est dedans
        return name;
        static string Name(uint pid)
        {
            var p = OpenProcess(0x1000, false, pid); if (p == 0) return ""; var s = new StringBuilder(1024); int n = s.Capacity;
            try { return QueryFullProcessImageName(p, 0, s, ref n) ? Path.GetFileNameWithoutExtension(s.ToString()) : ""; } finally { CloseHandle(p); }
        }
    }
    public static POINT Cursor() { GetCursorPos(out var p); return p; }
}
