using System.Runtime.InteropServices;
using System.Text.Json;
namespace Spike;

[ComImport, Guid("85CB6900-4D95-11CF-960C-0080C7F4EE85"), InterfaceType(ComInterfaceType.InterfaceIsDual)]
interface IShellWindows
{
    int Count { get; }
    [return: MarshalAs(UnmanagedType.IDispatch)] object Item(object i);
    [return: MarshalAs(UnmanagedType.IUnknown)] object NewEnum();
    int Register([MarshalAs(UnmanagedType.IDispatch)] object p, int hwnd, int cls);
    int RegisterPending(int tid, ref object a, ref object b, int cls);
    void Revoke(int c);
    void OnNavigate(int c, ref object l);
    void OnActivated(int c, bool a);
    [return: MarshalAs(UnmanagedType.IDispatch)] object FindWindowSW(ref object loc, ref object root, int cls, out int hwnd, int opt);
}
[ComImport, Guid("6D5140C1-7436-11CE-8034-00AA006009FA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IServiceProviderCom { void QueryService(ref Guid sid, ref Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[ComImport, Guid("000214E2-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellBrowser
{
    void GetWindow(out IntPtr h); void CSH(bool b); void M1(); void M2(); void M3(); void M4(); void M5(); void M6(); void M7(); void M8(); void M9(); void M10();
    void QueryActiveShellView([MarshalAs(UnmanagedType.IUnknown)] out object view);
}
[ComImport, Guid("1AF3A467-214F-4298-908E-06B03E0B39F9"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IFolderView2
{
    void GetCurrentViewMode(out uint m); void SetCurrentViewMode(uint m);
    void GetFolder(ref Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object o);
    void Item(int i, out IntPtr pidl); void ItemCount(uint f, out int n);
    void Items(uint f, ref Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object o);
    void GetSelectionMarkedItem(out int i); void GetFocusedItem(out int i);
    void GetItemPosition(IntPtr pidl, out POINT p); void GetSpacing(ref POINT p); void GetDefaultSpacing(out POINT p);
    [PreserveSig] int GetAutoArrange();
    void SelectItem(int i, uint f);
    void SelectAndPositionItems(uint n, [MarshalAs(UnmanagedType.LPArray, SizeParamIndex = 0)] IntPtr[] pidls, [MarshalAs(UnmanagedType.LPArray, SizeParamIndex = 0)] POINT[] pts, uint f);
    void SetGroupBy(IntPtr k, bool a); void GetGroupBy(IntPtr k, out bool a);
    void SetViewProperty(IntPtr a, IntPtr b, IntPtr c); void GetViewProperty(IntPtr a, IntPtr b, IntPtr c);
    void SetTileViewProperties(IntPtr a, IntPtr b); void SetExtendedTileViewProperties(IntPtr a, IntPtr b);
    void SetText(int t, [MarshalAs(UnmanagedType.LPWStr)] string s);
    void SetCurrentFolderFlags(uint mask, uint flags); void GetCurrentFolderFlags(out uint flags);
}

static class Icons
{
    public record Pos(string Key, int X, int Y);
    public const uint NOICONS = 0x1000;

    public static IFolderView2 View()
    {
        var sw = (IShellWindows)Activator.CreateInstance(Type.GetTypeFromCLSID(new("9BA05972-F6A8-11CF-A442-00A0C90A8F39"))!)!;
        object loc = 0, root = Type.Missing;
        var disp = sw.FindWindowSW(ref loc, ref root, 8, out _, 1);
        Guid sid = new("4C96BE40-915C-11CF-99D3-00AA004AE837"), iid = typeof(IShellBrowser).GUID;
        ((IServiceProviderCom)disp).QueryService(ref sid, ref iid, out var b);
        ((IShellBrowser)b).QueryActiveShellView(out var v);
        return (IFolderView2)v;
    }
    static List<(string key, IntPtr pidl, POINT p)> Read(IFolderView2 v)
    {
        var l = new List<(string, IntPtr, POINT)>();
        v.ItemCount(2 /*SVGIO_ALLVIEW*/, out int n);
        for (int i = 0; i < n; i++)
        {
            v.Item(i, out var pidl); v.GetItemPosition(pidl, out var p);
            N.SHGetNameFromIDList(pidl, 0x80028000, out var name);
            l.Add((name, pidl, p));
        }
        return l;
    }
    static void Free(List<(string key, IntPtr pidl, POINT p)> l) => l.ForEach(x => Marshal.FreeCoTaskMem(x.pidl));
    public static List<Pos> Snapshot() { var r = Read(View()); var s = r.Select(x => new Pos(x.key, x.p.X, x.p.Y)).ToList(); Free(r); return s; }
    public static void Save(string f) => File.WriteAllText(f, JsonSerializer.Serialize(Snapshot(), new JsonSerializerOptions { WriteIndented = true }));
    public static List<Pos> Load(string f) => JsonSerializer.Deserialize<List<Pos>>(File.ReadAllText(f))!;
    /// Nombre d'icônes dont la position diffère, plus celles absentes d'un côté.
    public static (int moved, int missing, int extra) Diff(List<Pos> want)
    {
        var now = Snapshot().GroupBy(p => p.Key).ToDictionary(g => g.Key, g => g.First());
        int moved = want.Count(w => now.TryGetValue(w.Key, out var n) && (n.X != w.X || n.Y != w.Y));
        return (moved, want.Count(w => !now.ContainsKey(w.Key)), now.Keys.Except(want.Select(w => w.Key)).Count());
    }
    public static void Restore(List<Pos> want)
    {
        var v = View(); var cur = Read(v); var map = want.GroupBy(p => p.Key).ToDictionary(g => g.Key, g => g.First());
        var todo = cur.Where(c => map.ContainsKey(c.key)).ToArray();
        v.SelectAndPositionItems((uint)todo.Length, todo.Select(t => t.pidl).ToArray(), todo.Select(t => new POINT { X = map[t.key].X, Y = map[t.key].Y }).ToArray(), 0x80);
        Free(cur);
    }
    /// Déplace une seule icône vers un emplacement libre (preuve de restauration).
    public static void MoveOne(int dx, int dy)
    {
        var v = View(); var cur = Read(v); var t = cur[^1];
        v.SelectAndPositionItems(1, [t.pidl], [new POINT { X = t.p.X + dx, Y = t.p.Y + dy }], 0x80); Free(cur);
    }

    public static bool Shown() => N.IsWindowVisible(N.ListView());
    public static void Toggle7402() => N.SendMessageTimeout(N.DefView(), 0x111, 0x7402, 0, 2, 3000, out _);
    public static void Flags(bool hide) => View().SetCurrentFolderFlags(NOICONS, hide ? NOICONS : 0);
    /// Réaffiche les icônes quel que soit le moyen qui les a masquées.
    public static void ForceShow()
    {
        try { View().GetCurrentFolderFlags(out var f); if ((f & NOICONS) != 0 && !N.ShellHidesIcons()) Flags(false); } catch { }
        if (N.ShellHidesIcons()) Toggle7402();
    }
    public static double WaitShown(bool shown, int ms = 5000)
    {
        var sw = System.Diagnostics.Stopwatch.StartNew();
        while (Shown() != shown && sw.ElapsedMilliseconds < ms) Thread.Sleep(5);
        return Shown() == shown ? sw.Elapsed.TotalMilliseconds : -1;
    }
}
