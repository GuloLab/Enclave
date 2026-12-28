using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;
using Enclave.Core;
using Monitor = Enclave.Core.Monitor;
namespace Enclave.Shell;

static class Screens
{
    public static List<Monitor> Read()
    {
        var l = new List<Monitor>();
        Native.EnumDisplayMonitors(0, 0, (IntPtr h, IntPtr _, ref RECT _, IntPtr _) =>
        {
            var i = new Native.MONITORINFOEX { Size = Marshal.SizeOf<Native.MONITORINFOEX>() }; if (!Native.GetMonitorInfo(h, ref i)) return true;
            var d = new Native.DISPLAY_DEVICE { Size = Marshal.SizeOf<Native.DISPLAY_DEVICE>() };
            var id = Native.EnumDisplayDevices(i.Device, 0, ref d, 1) && d.Id.Length > 0 ? d.Id : i.Device;
            while (l.Any(m => m.Id == id)) id += "+"; // écrans dupliqués
            if (Native.GetDpiForMonitor(h, 0, out var dpi, out _) != 0) dpi = 96;
            l.Add(new(id, i.Monitor.ToBox(), i.Work.ToBox(), dpi / 96.0, (i.Flags & 1) != 0)); return true;
        }, 0);
        return l;
    }
}

/// <summary>Copie réduite et floutée du fond d'écran, une par écran.</summary>
static class Wallpaper
{
    const int K = 8;
    /// <summary>À appeler hors du thread d'interface.</summary>
    public static Dictionary<string, BitmapSource> Read(IReadOnlyList<Monitor> monitors)
    {
        var result = new Dictionary<string, BitmapSource>();
        IDesktopWallpaper w; int pos; uint color;
        try { w = Clsid.New<IDesktopWallpaper>("C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD"); w.GetPosition(out pos); w.GetBackgroundColor(out color); } catch (COMException) { return result; }
        var back = Color.FromRgb((byte)color, (byte)(color >> 8), (byte)(color >> 16));
        foreach (var m in monitors)
        {
            w.GetWallpaper(m.Id, out var path); if (string.IsNullOrEmpty(path)) w.GetWallpaper(null, out path);
            try { result[m.Id] = Blur(path, m, pos, back); }
            catch (Exception e) when (e is IOException or NotSupportedException or FileFormatException or UnauthorizedAccessException or ArgumentException or COMException) { result[m.Id] = Blur(null, m, pos, back); }
        }
        return result;
    }
    static BitmapSource Blur(string? path, Monitor m, int pos, Color back)
    {
        double w = Math.Ceiling(m.Bounds.W / K), h = Math.Ceiling(m.Bounds.H / K); Brush fill = new SolidColorBrush(back);
        if (!string.IsNullOrEmpty(path) && File.Exists(path))
        {
            var img = new BitmapImage(); img.BeginInit(); img.CacheOption = BitmapCacheOption.OnLoad; img.CreateOptions = BitmapCreateOptions.IgnoreColorProfile; img.DecodePixelWidth = (int)w * 2; img.UriSource = new Uri(path); img.EndInit(); img.Freeze();
            // ponytail: mosaïque et « centré » sont traités comme « remplir » ; sous un voile à 68 %, l'écart ne se voit pas.
            fill = new ImageBrush(img) { Stretch = pos switch { 2 => Stretch.Fill, 3 => Stretch.Uniform, _ => Stretch.UniformToFill } };
        }
        const double pad = 16;
        var g = new System.Windows.Controls.Grid { Width = w + 2 * pad, Height = h + 2 * pad, Background = new SolidColorBrush(back), Effect = new BlurEffect { Radius = 5, RenderingBias = RenderingBias.Quality } };
        g.Children.Add(new System.Windows.Shapes.Rectangle { Fill = fill }); g.Measure(new Size(g.Width, g.Height)); g.Arrange(new Rect(-pad, -pad, g.Width, g.Height));
        var rt = new RenderTargetBitmap((int)w, (int)h, 96, 96, PixelFormats.Pbgra32); rt.Render(g);
        var copy = new WriteableBitmap(new FormatConvertedBitmap(rt, PixelFormats.Bgr32, null, 0)); copy.Freeze(); return copy;
    }
    public static Brush Slice(BitmapSource? img, Monitor m, Box z, Color fallback)
    {
        if (img is null) { var c = new SolidColorBrush(fallback); c.Freeze(); return c; }
        var b = new ImageBrush(img) { ViewboxUnits = BrushMappingMode.Absolute, Viewbox = new((z.X - m.Bounds.X) / K, (z.Y - m.Bounds.Y) / K, z.W / K, z.H / K), Stretch = Stretch.Fill }; b.Freeze(); return b;
    }
}
