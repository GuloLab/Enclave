using System.Runtime.InteropServices;
using System.Windows.Threading;
using Microsoft.Win32;
namespace Enclave.Shell;

/// <summary>La fenêtre du bureau de Windows et ses icônes natives.</summary>
static class Desktop
{
    const uint NoIcons = 0x1000;

    public static IntPtr DefView()
    {
        IntPtr found = 0;
        Native.EnumWindows((h, _) =>
        {
            if (Native.Class(h) is "Progman" or "WorkerW") found = Child(h, "SHELLDLL_DefView");
            return found == 0;
        }, 0);
        return found;
    }
    static IntPtr Child(IntPtr parent, string cls) { IntPtr r = 0; Native.EnumChildWindows(parent, (k, _) => { if (Native.Class(k) != cls) return true; r = k; return false; }, 0); return r; }
    /// <summary>Fenêtre de premier niveau qui porte le bureau : Progman, ou un WorkerW avant Windows 11 24H2.</summary>
    public static IntPtr Host() { var d = DefView(); return d == 0 ? 0 : Native.GetAncestor(d, 2); }
    public static bool IconsShown() { var d = DefView(); return d != 0 && Native.IsWindowVisible(Child(d, "SysListView32")); }

    /// <summary>Vue du bureau de l'Explorateur. Lève une exception s'il n'est pas prêt.</summary>
    public static IFolderView2 View()
    {
        var windows = Clsid.New<IShellWindows>("9BA05972-F6A8-11CF-A442-00A0C90A8F39");
        object loc = 0, root = Type.Missing;
        var disp = windows.FindWindowSW(ref loc, ref root, 8, out _, 1) ?? throw new COMException("bureau indisponible");
        ((IServiceProviderCom)disp).QueryService(new Guid("4C96BE40-915C-11CF-99D3-00AA004AE837"), typeof(IShellBrowser).GUID, out var b);
        ((IShellBrowser)b).QueryActiveShellView(out var v);
        return (IFolderView2)v;
    }

    /// <summary>Affiche ou masque les icônes natives, en réessayant le temps que l'Explorateur réponde.</summary>
    public static bool SetIcons(bool show, int tries = 20)
    {
        for (int i = 0; i < tries; i++)
        {
            try { View().SetCurrentFolderFlags(NoIcons, show ? 0 : NoIcons); for (int k = 0; k < 40; k++) { if (IconsShown() == show) return true; Thread.Sleep(10); } }
            catch (Exception e) when (e is COMException or InvalidCastException or InvalidComObjectException or NullReferenceException) { }
            Thread.Sleep(250);
        }
        return false;
    }
}

/// <summary>Garde les zones au niveau du bureau : en bas de pile, relevées tant que Windows montre le bureau.</summary>
sealed class Anchor : IDisposable
{
    readonly Func<IEnumerable<IntPtr>> _zones; readonly System.Windows.Interop.HwndSource _witness; readonly Native.WinEventProc _proc; readonly DispatcherTimer _timer;
    readonly IntPtr _foreground; IntPtr _reorder, _host; bool _shown, _peeking;
    /// <summary>Les zones sont au-dessus des fenêtres : Windows montre le bureau, ou l'utilisateur les a appelées.</summary>
    public bool Raised => _shown || _peeking;
    public bool Peeking { get => _peeking; set { _peeking = value; Settle(); } }
    /// <summary>Processus au premier plan : à chaque changement, et toutes les 2 s.</summary>
    public event Action<uint>? Foreground; public event Action? HostChanged;

    public Anchor(Func<IEnumerable<IntPtr>> zones)
    {
        _zones = zones;
        _witness = new(new System.Windows.Interop.HwndSourceParameters("Enclave.Temoin") { WindowStyle = unchecked((int)0x80000000), ExtendedWindowStyle = Native.EX_TOOLWINDOW | Native.EX_NOACTIVATE, Width = 1, Height = 1, PositionX = -32000, PositionY = -32000 });
        Native.SetWindowPos(_witness.Handle, Native.BOTTOM, 0, 0, 0, 0, Native.ORDER);
        _proc = (_, _, _, _, _, _, _) => Check();
        _foreground = Native.SetWinEventHook(3, 3, 0, _proc, 0, 0, 0);
        Find();
        _timer = new(TimeSpan.FromSeconds(2), DispatcherPriority.Background, (_, _) => Check(), Dispatcher.CurrentDispatcher);
    }
    void Find()
    {
        _host = Desktop.Host(); if (_reorder != 0) { Native.UnhookWinEvent(_reorder); _reorder = 0; }
        if (_host == 0) return;
        Native.GetWindowThreadProcessId(_host, out var pid); _reorder = Native.SetWinEventHook(0x8004, 0x8004, 0, _proc, pid, 0, 2);
    }
    public void Check()
    {
        if (!Native.IsWindow(_host)) { Find(); if (_host == 0) return; _shown = false; Settle(); HostChanged?.Invoke(); }
        bool up = Native.Above(_host, _witness.Handle);
        if (up != _shown) { _shown = up; Settle(); }
        if (Native.GetForegroundWindow() is var f && f != 0) Foreground?.Invoke(Native.Pid(f));
    }
    /// <summary>Remet toutes les zones à leur niveau. La dernière de la liste finit au-dessus des autres.</summary>
    public void Settle() => UI.ZoneWindow.Ordered(() =>
    {
        foreach (var z in Raised ? _zones() : _zones().Reverse())
        {
            if (!Raised) Native.SetWindowPos(z, Native.NOTOPMOST, 0, 0, 0, 0, Native.ORDER);
            Native.SetWindowPos(z, Raised ? Native.TOPMOST : Native.BOTTOM, 0, 0, 0, 0, Native.ORDER);
        }
    });
    public void Dispose() { _timer.Stop(); Native.UnhookWinEvent(_foreground); if (_reorder != 0) Native.UnhookWinEvent(_reorder); _witness.Dispose(); }
}

/// <summary>Dernière application utilisée, tant que sa fenêtre existe. Le bureau, la barre des tâches, le menu Démarrer et Enclave ne comptent pas : aller voir ses zones ne termine pas un contexte.</summary>
sealed class FrontApp
{
    IntPtr _w; string _name = "";
    public string Name()
    {
        var f = Native.GetForegroundWindow();
        if (f != 0 && f != _w && !Skip(f)) (_w, _name) = (f, Native.Program(f));
        return Native.IsWindow(_w) && Native.IsWindowVisible(_w) ? _name : "";
    }
    static bool Skip(IntPtr h) => Native.Class(h) is "Progman" or "WorkerW" or "Shell_TrayWnd" or "Shell_SecondaryTrayWnd" or "NotifyIconOverflowWindow" or "TopLevelWindowForOverflowXamlIsland" or "XamlExplorerHostIslandWindow" or "MultitaskingViewFrame" or "ForegroundStaging" or "Windows.UI.Core.CoreWindow" || Native.Program(h) is "" or "Enclave";
    /// <summary>Programmes qui ont une fenêtre visible et titrée.</summary>
    public static List<string> Open()
    {
        var l = new SortedSet<string>(StringComparer.OrdinalIgnoreCase); Native.EnumWindows((h, _) => { if (Native.IsWindowVisible(h) && Native.GetWindow(h, 4) == 0 && (Native.GetWindowLongPtr(h, Native.EXSTYLE) & Native.EX_TOOLWINDOW) == 0 && !Skip(h)) l.Add(Native.Program(h)); return true; }, 0); return [.. l];
    }
}

/// <summary>Bureaux virtuels, lus dans le registre : Windows ne documente aucune façon de demander lequel est affiché.</summary>
static class VirtualDesktops
{
    const string Root = @"Software\Microsoft\Windows\CurrentVersion\Explorer\";
    /// <returns>Un identifiant vide si Windows ne le dit pas ; un contexte qui le demande ne s'active alors jamais.</returns>
    public static Guid Current()
    {
        foreach (var path in new[] { Root + "VirtualDesktops", $@"{Root}SessionInfo\{System.Diagnostics.Process.GetCurrentProcess().SessionId}\VirtualDesktops" })
        { using var k = Registry.CurrentUser.OpenSubKey(path); if (k?.GetValue("CurrentVirtualDesktop") is byte[] { Length: 16 } b) return new(b); }
        return default;
    }
    public static List<(Guid Id, string? Name)> All()
    {
        using var k = Registry.CurrentUser.OpenSubKey(Root + "VirtualDesktops"); if (k?.GetValue("VirtualDesktopIDs") is not byte[] all) return [];
        return all.Chunk(16).Where(b => b.Length == 16).Select(b => new Guid(b)).Select(id => { using var d = k.OpenSubKey($@"Desktops\{id:B}"); return (id, d?.GetValue("Name") as string); }).ToList();
    }
}

/// <summary>Souris sur le bureau vide : double-clic, et rectangle tracé.</summary>
// N'écoute que si le pointeur est au-dessus du bureau nu, pour ne rien coûter ailleurs. La fenêtre active ne suffit pas :
// en 26100, Windows n'émet aucun événement quand un clic sur le bureau la change.
sealed class DesktopMouse : IDisposable
{
    readonly System.Windows.Interop.HwndSource _w; bool _on, _held; POINT? _down; long _lastClick; POINT _lastAt;
    public event Action? DoubleClick, Pressed; public event Action<Core.Box>? Drawing, Drawn;
    public void Dispose() => _w.Dispose();

    public DesktopMouse()
    {
        _w = new(new System.Windows.Interop.HwndSourceParameters("Enclave.Souris") { ParentWindow = -3, WindowStyle = 0 }); // fenêtre de messages, invisible
        _w.AddHook(Hook); Native.SetTimer(_w.Handle, 1, 100, 0); // assez court pour tomber avant le second clic d'un double-clic fait dès l'arrivée ; minuterie de Windows, bien moins coûteuse que celle de WPF
    }
    void Follow()
    {
        int key = Native.GetAsyncKeyState(1); // bit de poids fort : enfoncé ; bit 0 : enfoncé puis relâché depuis le dernier relevé
        bool on = _down != null || OnDesktop(Native.Cursor()), fresh = (key & 1) != 0 || (key < 0 && !_held); _held = key < 0;
        if (on == _on) return;
        _on = on; _down = null;
        Native.RegisterRawInputDevices([new() { Page = 1, Usage = 2, Flags = on ? 0x100u : 1u, Target = on ? _w.Handle : 0 }], 1, (uint)Marshal.SizeOf<Native.RAWINPUTDEVICE>());
        if (on && fresh) { _lastClick = Environment.TickCount64; _lastAt = Native.Cursor(); } // clic arrivé juste avant l'écoute ; jamais un tracé, le bouton peut tenir un fichier venu d'ailleurs
    }
    static bool OnDesktop(POINT p) => Native.Class(Native.WindowFromPoint(p)) is "SHELLDLL_DefView" or "SysListView32" or "Progman" or "WorkerW";
    void Down()
    {
        var p = Native.Cursor(); if (!OnDesktop(p)) { _down = null; _lastClick = 0; return; }
        Pressed?.Invoke();
        _down = p; long now = Environment.TickCount64;
        if (now - _lastClick <= Native.GetDoubleClickTime() && Math.Abs(p.X - _lastAt.X) <= Native.GetSystemMetrics(36) && Math.Abs(p.Y - _lastAt.Y) <= Native.GetSystemMetrics(37)) { _lastClick = 0; _down = null; DoubleClick?.Invoke(); return; }
        _lastClick = now; _lastAt = p;
    }
    void Up()
    {
        if (_down is not { } a) return;
        _down = null; Drawn?.Invoke(Between(a, Native.Cursor()));
    }
    static Core.Box Between(POINT a, POINT b) => new(Math.Min(a.X, b.X), Math.Min(a.Y, b.Y), Math.Abs(a.X - b.X), Math.Abs(a.Y - b.Y));
    unsafe IntPtr Hook(IntPtr h, int msg, IntPtr w, IntPtr l, ref bool handled)
    {
        if (msg == 0x113) Follow();
        if (msg != 0xFF) return 0;
        byte* buf = stackalloc byte[64]; uint n = 64;
        if (Native.GetRawInputData(l, 0x10000003, buf, ref n, 24) == uint.MaxValue || *(uint*)buf != 0) return 0;
        ushort flags = *(ushort*)(buf + 24 + 4); // RAWMOUSE.usButtonFlags
        if ((flags & 1) != 0) Down();
        else if ((flags & 2) != 0) Up();
        else if (_down is { } a) Drawing?.Invoke(Between(a, Native.Cursor()));
        return 0;
    }
}

/// <summary>Raccourci global par RegisterHotKey : aucun hook, AltGr reste intact.</summary>
sealed class Hotkey : IDisposable
{
    readonly System.Windows.Interop.HwndSource _w = new(new System.Windows.Interop.HwndSourceParameters("Enclave.Raccourci") { ParentWindow = -3, WindowStyle = 0 });
    public event Action? Pressed;
    public Hotkey() => _w.AddHook((IntPtr h, int m, IntPtr a, IntPtr b, ref bool handled) => { if (m == 0x312) Pressed?.Invoke(); return 0; });
    /// <returns>Faux si un autre logiciel tient déjà ce raccourci.</returns>
    public bool Set(Core.Shortcut s) { Native.UnregisterHotKey(_w.Handle, 1); return s.Key == 0 || (s.Allowed && Native.RegisterHotKey(_w.Handle, 1, (uint)s.Mods | 0x4000, (uint)s.Key)); } // 0x4000 : pas de répétition
    public void Dispose() { Native.UnregisterHotKey(_w.Handle, 1); _w.Dispose(); }
}

/// <summary>Voile sombre posé sur tous les écrans, sous les zones appelées. Une fenêtre noire de Windows à opacité fixe : aucun tampon d'image.</summary>
sealed class Backdrop : IDisposable
{
    public IntPtr Handle { get; }
    public Backdrop(double opacity)
    {
        const uint popup = 0x80000000, blackRect = 4, layered = 0x80000, topmost = 8;
        Handle = Native.CreateWindowEx(layered | topmost | Native.EX_TOOLWINDOW, "Static", "Enclave.Voile", popup | blackRect | 0x100, Native.GetSystemMetrics(76), Native.GetSystemMetrics(77), Native.GetSystemMetrics(78), Native.GetSystemMetrics(79), 0, 0, 0, 0); // 0x100 : reçoit les clics
        Native.SetLayeredWindowAttributes(Handle, 0, (byte)(opacity * 255), 2);
        Native.SetWindowPos(Handle, Native.TOPMOST, 0, 0, 0, 0, Native.NOSIZE | Native.NOMOVE | Native.NOACTIVATE | 0x40);
    }
    public void Dispose() => Native.DestroyWindow(Handle);
}
