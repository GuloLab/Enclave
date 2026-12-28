using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.WindowsRuntime;
using System.Windows;
using System.Windows.Media;
using System.Windows.Threading;
using Windows.Graphics.Capture;
using Windows.Graphics.DirectX;
using Windows.Graphics.DirectX.Direct3D11;
using Windows.Graphics.Imaging;
using WinRT;
namespace Spike;

[ComImport, Guid("3628E81B-3CAC-4C60-B7F4-23CE0E0C3356"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IGraphicsCaptureItemInterop { IntPtr CreateForWindow(IntPtr h, ref Guid iid); IntPtr CreateForMonitor(IntPtr m, ref Guid iid); }

static class Capture
{
    [DllImport("d3d11")] static extern int D3D11CreateDevice(IntPtr a, int type, IntPtr sw, uint flags, IntPtr lv, uint n, uint sdk, out IntPtr dev, out int fl, out IntPtr ctx);
    [DllImport("d3d11", ExactSpelling = true)] static extern int CreateDirect3D11DeviceFromDXGIDevice(IntPtr dxgi, out IntPtr dev);
    [DllImport("user32")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("gdi32")] static extern uint GetPixel(IntPtr dc, int x, int y);
    [DllImport("user32")] static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);

    static (int r, int g, int b) Gdi(int x, int y) { var dc = GetDC(0); uint c = GetPixel(dc, x, y); ReleaseDC(0, dc); return ((int)(c & 255), (int)(c >> 8 & 255), (int)(c >> 16 & 255)); }
    static (int r, int g, int b) Wgc(int x, int y, RECT mon)
    {
        Marshal.ThrowExceptionForHR(D3D11CreateDevice(0, 1, 0, 0x20, 0, 0, 7, out var d, out _, out _));
        var dx = new Guid("54EC77FA-1377-44E6-8C32-88FD5F44C84C"); Marshal.ThrowExceptionForHR(Marshal.QueryInterface(d, in dx, out var dxgi));
        Marshal.ThrowExceptionForHR(CreateDirect3D11DeviceFromDXGIDevice(dxgi, out var insp)); var dev = MarshalInterface<IDirect3DDevice>.FromAbi(insp);
        var interop = GraphicsCaptureItem.As<IGraphicsCaptureItemInterop>(); var iid = new Guid("79C3F95B-31F7-4EC2-A464-632EF5D30760");
        var item = GraphicsCaptureItem.FromAbi(interop.CreateForMonitor(N.MonitorFromPoint(new POINT { X = x, Y = y }, 2), ref iid));
        using var pool = Direct3D11CaptureFramePool.CreateFreeThreaded(dev, DirectXPixelFormat.B8G8R8A8UIntNormalized, 1, item.Size);
        using var ses = pool.CreateCaptureSession(item); using var got = new AutoResetEvent(false); pool.FrameArrived += (_, _) => got.Set(); ses.StartCapture();
        if (!got.WaitOne(3000)) throw new TimeoutException("aucune image reçue"); using var frame = pool.TryGetNextFrame();
        using var bmp = SoftwareBitmap.CreateCopyFromSurfaceAsync(frame.Surface).AsTask().Result;
        var buf = new byte[bmp.PixelWidth * bmp.PixelHeight * 4]; bmp.CopyToBuffer(buf.AsBuffer()); int o = ((y - mon.T) * bmp.PixelWidth + (x - mon.L)) * 4; return (buf[o + 2], buf[o + 1], buf[o]);
    }

    public static int Run()
    {
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; int code = 1; var mon = Wall.Monitors(false).First(m => m.R.L == 0 && m.R.T == 0).R;
        var r = new RECT { L = mon.R - 260, T = mon.T + 120, R = mon.R - 60, B = mon.T + 220 }; var z = new Zone("Test capture", r, Brushes.Magenta); z.Show(); z.Content = new System.Windows.Controls.Border { Background = Brushes.Magenta };
        N.SetWindowPos(z.H, N.TOPMOST, 0, 0, 0, 0, N.NOSIZE | N.NOMOVE | N.NOACTIVATE); int x = r.L + 100, y = r.T + 50;
        var t = new Thread(() =>
        {
            try
            {
                bool Mag((int r, int g, int b) c) => c is ( > 240, < 15, > 240); bool ok = true;
                foreach (uint aff in new uint[] { 0, 0x11, 0, 0x11 })
                {
                    bool set = app.Dispatcher.Invoke(() => N.SetWindowDisplayAffinity(z.H, aff)); Thread.Sleep(400); GetWindowDisplayAffinity(z.H, out var read);
                    bool gdi = Mag(Gdi(x, y)), wgc = Mag(Wgc(x, y, mon)); bool there = N.GetAncestor(N.WindowFromPoint(new POINT { X = x, Y = y }), 2) == z.H;
                    ok &= set && read == aff && gdi == (aff == 0) && wgc == (aff == 0) && there;
                    Console.WriteLine($"affinité 0x{aff:X2}: accepté={set}, relu=0x{read:X2}; zone vue par capture GDI={gdi}, par Windows.Graphics.Capture={wgc}; fenêtre présente à l'écran={there}");
                }
                code = ok ? 0 : 1;
            }
            catch (Exception e) { Console.WriteLine(e.GetType().Name + ": " + e.Message); }
            finally { app.Dispatcher.Invoke(app.Shutdown); }
        }); t.SetApartmentState(ApartmentState.MTA); t.Start(); app.Run(); return code;
    }

    /// Combien de temps l'Explorateur déclare-t-il un nombre d'icônes faux autour du masquage ?
    public static int Count()
    {
        int C() { Icons.View().ItemCount(2, out int n); return n; } int full = C();
        try
        {
            for (int i = 0; i < 3; i++)
            {
                Icons.Flags(true); Icons.WaitShown(false); int h0 = C(); Thread.Sleep(1000); int h1 = C();
                Icons.Flags(false); Icons.WaitShown(true); var sw = Stopwatch.StartNew(); int s0 = C(); while (C() != full && sw.ElapsedMilliseconds < 5000) Thread.Sleep(5);
                Console.WriteLine($"total {full}; masqué: {h0} puis {h1} après 1 s; réaffiché: {s0} puis {C()} après {sw.ElapsedMilliseconds} ms"); Thread.Sleep(300);
            }
        }
        finally { Icons.ForceShow(); }
        return 0;
    }
}
