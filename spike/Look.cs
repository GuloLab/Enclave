using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
namespace Spike;
static class Look
{
    static void Png(Visual v, int w, int h, string f) { var rt = new RenderTargetBitmap(w, h, 96, 96, PixelFormats.Pbgra32); rt.Render(v); var e = new PngBitmapEncoder(); e.Frames.Add(BitmapFrame.Create(rt)); using var s = File.Create(f); e.Save(s); }
    /// Zone dessinée sur un fond d'écran synthétique coloré, pour juger le flou et la lisibilité.
    public static int Run(string f)
    {
        var src = Path.GetFullPath("fond-test.png"); var dv = new DrawingVisual(); var rnd = new Random(3);
        using (var dc = dv.RenderOpen())
        {
            dc.DrawRectangle(new LinearGradientBrush(Colors.SkyBlue, Colors.OrangeRed, 40), null, new(0, 0, 1720, 720));
            for (int i = 0; i < 90; i++) dc.DrawEllipse(new SolidColorBrush(Color.FromRgb((byte)rnd.Next(256), (byte)rnd.Next(256), (byte)rnd.Next(256))), null, new(rnd.Next(1720), rnd.Next(720)), 40, 40);
        }
        Png(dv, 1720, 720, src);
        var r = new RECT { L = 0, T = 0, R = 1720, B = 720 }; var m = new Mon("test", r, Wall.Blurred(src, r)); var z = new RECT { L = 200, T = 120, R = 680, B = 440 };
        var c = new Canvas { Width = 1720, Height = 720, Background = new ImageBrush(new BitmapImage(new Uri(src))) };
        var win = new Zone("Factures", z, Wall.Slice(m, z)); for (int i = 1; i < 9; i++) win.Add($"Document {i}", null);
        var body = (Border)win.Content; win.Content = null; body.Width = z.W; body.Height = z.H; Canvas.SetLeft(body, z.L); Canvas.SetTop(body, z.T); c.Children.Add(body);
        c.Measure(new(1720, 720)); c.Arrange(new(0, 0, 1720, 720)); c.UpdateLayout(); Png(c, 900, 560, f); return 0;
    }
}
