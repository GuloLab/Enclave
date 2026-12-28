using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
namespace Spike;

[ComImport, Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IDesktopWallpaper
{
    void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? m, [MarshalAs(UnmanagedType.LPWStr)] string w);
    [return: MarshalAs(UnmanagedType.LPWStr)] string GetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? m);
    [return: MarshalAs(UnmanagedType.LPWStr)] string GetMonitorDevicePathAt(uint i);
    uint GetMonitorDevicePathCount();
    [PreserveSig] int GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)] string m, out RECT r);
}
[StructLayout(LayoutKind.Sequential)] struct SIZE { public int W, H; }
[ComImport, Guid("BCC18B79-BA16-442F-80C4-8A59C30C463B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellItemImageFactory { [PreserveSig] int GetImage(SIZE s, uint f, out IntPtr hbm); }

record Mon(string Id, RECT R, BitmapSource? Blur);

static class Wall
{
    const int K = 8; // réduction du fond avant flou
    public static List<Mon> Monitors(bool blur)
    {
        var w = (IDesktopWallpaper)Activator.CreateInstance(Type.GetTypeFromCLSID(new("C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD"))!)!;
        var l = new List<Mon>();
        for (uint i = 0; i < w.GetMonitorDevicePathCount(); i++)
        {
            var id = w.GetMonitorDevicePathAt(i);
            if (w.GetMonitorRECT(id, out var r) != 0 || r.W == 0) continue; // écran connu mais débranché
            string? path = null; try { path = w.GetWallpaper(id); } catch (COMException) { }
            l.Add(new(id, r, blur && File.Exists(path) ? Blurred(path!, r) : null));
        }
        return l;
    }
    public static BitmapSource Blurred(string path, RECT r)
    {
        int w = r.W / K, h = r.H / K;
        var img = new BitmapImage(); img.BeginInit(); img.UriSource = new Uri(path); img.CacheOption = BitmapCacheOption.OnLoad; img.DecodePixelWidth = w * 2; img.EndInit();
        var v = new System.Windows.Shapes.Rectangle { Width = w + 40, Height = h + 40, Fill = new ImageBrush(img) { Stretch = Stretch.UniformToFill }, Effect = new BlurEffect { Radius = 10, RenderingBias = RenderingBias.Quality } };
        v.Measure(new(w + 40, h + 40)); v.Arrange(new Rect(-20, -20, w + 40, h + 40));
        var rt = new RenderTargetBitmap(w, h, 96, 96, PixelFormats.Pbgra32); rt.Render(v); 
        var flat = new FormatConvertedBitmap(rt, PixelFormats.Bgr32, null, 0); var copy = new WriteableBitmap(flat); copy.Freeze(); return copy;
    }
    public static Brush Slice(Mon m, RECT z) => m.Blur == null ? new SolidColorBrush(Color.FromRgb(32, 34, 40)) :
        new ImageBrush(m.Blur) { ViewboxUnits = BrushMappingMode.Absolute, Viewbox = new((z.L - m.R.L) / (double)K, (z.T - m.R.T) / (double)K, z.W / (double)K, z.H / (double)K), Stretch = Stretch.Fill };
}

class Zone : Window
{
    public IntPtr H; public RECT Px; public readonly WrapPanel Panel = new() { Margin = new(8, 4, 8, 8) };
    public Zone(string title, RECT px, Brush back, bool layered = false)
    {
        Px = px; WindowStyle = WindowStyle.None; ResizeMode = ResizeMode.NoResize; ShowInTaskbar = false; ShowActivated = false; AllowsTransparency = layered;
        Background = layered ? Brushes.Transparent : Brushes.Black; Left = px.L; Top = px.T; Width = 10; Height = 10;
        var dock = new DockPanel { Background = new SolidColorBrush(Color.FromArgb(96, 16, 18, 24)) };
        var t = new TextBlock { Text = title, Foreground = Brushes.White, FontSize = 13, FontWeight = FontWeights.SemiBold, Margin = new(12, 8, 12, 4) };
        DockPanel.SetDock(t, Dock.Top); dock.Children.Add(t); dock.Children.Add(new ScrollViewer { Content = Panel, VerticalScrollBarVisibility = ScrollBarVisibility.Hidden });
        Content = new Border { Background = back, Child = dock, CornerRadius = new(layered ? 8 : 0) };
        SourceInitialized += (_, _) =>
        {
            H = new WindowInteropHelper(this).Handle;
            N.SetWindowLongPtr(H, -20, N.GetWindowLongPtr(H, -20) | 0x80 | 0x08000000); // TOOLWINDOW | NOACTIVATE
            int round = 2; N.DwmSetWindowAttribute(H, 33, ref round, 4);
            N.SetWindowPos(H, N.BOTTOM, px.L, px.T, px.W, px.H, N.NOACTIVATE);
        };
    }
    public void Add(string name, ImageSource? icon)
    {
        var s = new StackPanel { Width = 76, Margin = new(2) };
        s.Children.Add(new Image { Source = icon, Width = 32, Height = 32, Margin = new(0, 4, 0, 2) });
        s.Children.Add(new TextBlock { Text = name, Foreground = Brushes.White, FontSize = 11, TextAlignment = TextAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });
        Panel.Children.Add(s);
    }
}

/// Garde les zones au niveau du bureau : en bas de pile, relevées tant que Windows montre le bureau.
class Anchor
{
    readonly List<Zone> _zones; readonly Window _sentinel; readonly IntPtr _s; IntPtr _host; readonly N.WinEventProc _proc; readonly DispatcherTimer _timer;
    public bool Raised; public int Checks; public List<string> Log = [];
    public Anchor(List<Zone> zones)
    {
        _zones = zones;
        _sentinel = new Window { Width = 1, Height = 1, Left = -32000, Top = -32000, WindowStyle = WindowStyle.None, ShowInTaskbar = false, ShowActivated = false };
        _s = new WindowInteropHelper(_sentinel).EnsureHandle();
        N.SetWindowLongPtr(_s, -20, N.GetWindowLongPtr(_s, -20) | 0x80 | 0x08000000);
        N.SetWindowPos(_s, N.BOTTOM, 0, 0, 0, 0, N.NOSIZE | N.NOMOVE | N.NOACTIVATE);
        _host = N.Host(); _proc = (_, _, _, _, _, _, _) => Check();
        N.SetWinEventHook(3, 3, 0, _proc, 0, 0, 2);               // changement de premier plan
        HookHost();
        _timer = new DispatcherTimer(TimeSpan.FromSeconds(2), DispatcherPriority.Background, (_, _) => Check(), Dispatcher.CurrentDispatcher);
    }
    void HookHost() { N.GetWindowThreadProcessId(_host, out var pid); N.SetWinEventHook(0x8004, 0x8004, 0, _proc, pid, 0, 2); } // réordonnancement par l'Explorateur
    public void Check()
    {
        Checks++;
        if (N.Class(_host) == "") { _host = N.Host(); if (_host != 0) { HookHost(); Log.Add("nouvel hôte"); } }
        if (_host == 0) return;
        bool up = N.Above(_host, _s);
        if (up == Raised) return;
        Raised = up; Log.Add($"{Stopwatch.GetTimestamp()} {(up ? "bureau montré" : "retour")}");
        foreach (var z in _zones)
        {
            if (!up) N.SetWindowPos(z.H, N.NOTOPMOST, 0, 0, 0, 0, N.NOSIZE | N.NOMOVE | N.NOACTIVATE);
            N.SetWindowPos(z.H, up ? N.TOPMOST : N.BOTTOM, 0, 0, 0, 0, N.NOSIZE | N.NOMOVE | N.NOACTIVATE);
        }
    }
}

static class ZoneTests
{
    static ImageSource? Icon(string path)
    {
        var iid = typeof(IShellItemImageFactory).GUID; N.SHCreateItemFromParsingName(path, 0, ref iid, out var o);
        if (((IShellItemImageFactory)o).GetImage(new SIZE { W = 32, H = 32 }, 4 /*ICONONLY*/, out var hbm) != 0) return null;
        try { var b = Imaging.CreateBitmapSourceFromHBitmap(hbm, 0, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions()); b.Freeze(); return b; } finally { N.DeleteObject(hbm); }
    }
    static List<Zone> Build(int perMonitor, bool blur, bool layered)
    {
        var l = new List<Zone>();
        foreach (var m in Wall.Monitors(blur))
            for (int i = 0; i < perMonitor; i++)
            {
                int w = 480, h = 320, x = m.R.L + 40 + (i % 4) * (w + 24), y = m.R.T + 60 + (i / 4) * (h + 24);
                var r = new RECT { L = x, T = y, R = x + w, B = y + h };
                l.Add(new Zone($"Zone {l.Count + 1}", r, Wall.Slice(m, r), layered));
            }
        return l;
    }

    /// Coût au repos : 10 zones, éléments pris dans un faux bureau.
    [DllImport("kernel32")] static extern bool QueryProcessCycleTime(IntPtr h, out ulong c);
    public static int Perf(string root, int seconds, bool layered, string? png, bool gc = false, bool soft = false)
    {
        string label = $"{(layered ? "transparent" : "opaque")}{(gc ? " +gc" : "")}{(soft ? " +logiciel" : "")}"; if (soft) RenderOptions.ProcessRenderMode = RenderMode.SoftwareOnly;
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; var me = Process.GetCurrentProcess();
        double Up() => (DateTime.Now - me.StartTime).TotalMilliseconds;
        var zones = Build(4, true, layered).Take(10).ToList(); zones.ForEach(z => z.Show()); var anchor = new Anchor(zones);
        app.Dispatcher.InvokeAsync(() => Console.WriteLine($"zones dessinées à {Up():F0} ms"), DispatcherPriority.ContextIdle);
        var files = Directory.GetFiles(Path.GetFullPath(root));
        var t = new Thread(() =>
        {
            foreach (var chunk in files.Select((f, i) => (f, i)).Chunk(20))
            {
                var done = chunk.Select(c => (zone: zones[c.i % zones.Count], name: Path.GetFileName(c.f), icon: Icon(c.f))).ToList();
                app.Dispatcher.InvokeAsync(() => done.ForEach(d => d.zone.Add(d.name, d.icon)));
            }
            app.Dispatcher.Invoke(() => Console.WriteLine($"{files.Length} éléments affichés à {Up():F0} ms"), DispatcherPriority.ContextIdle);
            if (png != null) app.Dispatcher.Invoke(() =>
            {
                var z = zones[^1]; var rt = new RenderTargetBitmap(z.Px.W, z.Px.H, 96, 96, PixelFormats.Pbgra32); rt.Render((Visual)z.Content);
                var e = new PngBitmapEncoder(); e.Frames.Add(BitmapFrame.Create(rt)); using var fs = File.Create(png); e.Save(fs);
            });
            Thread.Sleep(3000); if (gc) { System.Runtime.GCSettings.LargeObjectHeapCompactionMode = System.Runtime.GCLargeObjectHeapCompactionMode.CompactOnce; GC.Collect(2, GCCollectionMode.Aggressive, true, true); GC.WaitForPendingFinalizers(); GC.Collect(2, GCCollectionMode.Aggressive, true, true); }
            Thread.Sleep(4000); me.Refresh(); var c0 = me.TotalProcessorTime; int k0 = anchor.Checks; var sw = Stopwatch.StartNew(); QueryProcessCycleTime(-1, out ulong y0);
            Thread.Sleep(seconds * 1000); me.Refresh(); QueryProcessCycleTime(-1, out ulong y1);
            Console.WriteLine($"[{label}] cycles/s {(y1 - y0) / sw.Elapsed.TotalSeconds / 1e6:F2} M, soit {(y1 - y0) / sw.Elapsed.TotalSeconds / 3.4e9 * 100:F3} % d'un coeur à 3,4 GHz; tas .NET {GC.GetTotalMemory(false) / 1048576} Mo, réservé GC {GC.GetGCMemoryInfo().TotalCommittedBytes / 1048576} Mo");
            Console.WriteLine($"repos {seconds} s: processeur {(me.TotalProcessorTime - c0).TotalMilliseconds / sw.ElapsedMilliseconds * 100:F3} % d'un coeur, {(me.TotalProcessorTime - c0).TotalMilliseconds / sw.ElapsedMilliseconds * 100 / Environment.ProcessorCount:F4} % du total; mémoire privée {me.PrivateMemorySize64 / 1048576} Mo, résidente {me.WorkingSet64 / 1048576} Mo; contrôles d'ancrage {anchor.Checks - k0}");
            app.Dispatcher.Invoke(app.Shutdown);
        }); t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); app.Run(); return 0;
    }
}
