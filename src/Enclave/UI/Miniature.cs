using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Enclave.Core;
namespace Enclave.UI;

/// <summary>Image réduite d'une disposition, sur le vrai fond d'écran.</summary>
static class Miniature
{
    public static ImageSource Draw(IReadOnlyList<(Box Box, BitmapSource? Wall)> screens, IEnumerable<(Zone Zone, Box Box, string Note)> zones, double w, double h)
    {
        double x = screens.Min(s => s.Box.X), y = screens.Min(s => s.Box.Y), k = Math.Min(w / (screens.Max(s => s.Box.Right) - x), h / (screens.Max(s => s.Box.Bottom) - y));
        Rect R(Box b) => new((b.X - x) * k, (b.Y - y) * k, Math.Max(4, b.W * k), Math.Max(3, b.H * k)); T Res<T>(string name) => (T)Application.Current.FindResource(name);
        var picture = new DrawingGroup(); using var d = picture.Open();
        foreach (var (box, wall) in screens) d.DrawRectangle(wall is null ? Res<Brush>("NavBrush") : new ImageBrush(wall) { Stretch = Stretch.UniformToFill }, null, R(box));
        foreach (var (z, box, note) in zones)
        {
            var r = R(box); d.DrawRoundedRectangle(Res<Brush>("ZoneHeaderScrimBrush"), new(Res<Brush>(z.IsInbox ? "WarningBrush" : "ZoneActiveBorderBrush"), 1), r, 4, 4); if (r.Width < 40 || r.Height < 18) continue;
            void Write(string text, string font, string brush, double top) { if (top + 15 <= r.Height) d.DrawText(new(text, L.French, FlowDirection.LeftToRight, new(Res<FontFamily>(font), FontStyles.Normal, FontWeights.SemiBold, FontStretches.Normal), 11, Res<Brush>(brush), 1) { MaxTextWidth = r.Width - 12, MaxLineCount = 1, Trimming = TextTrimming.CharacterEllipsis }, new(r.X + 6, r.Y + top)); }
            if (z.Private) Write(Res<string>("Glyph.PrivateZone"), "Font.Icons", "ZoneMutedBrush", 4); else Write(z.Title, "Font.Text", "TextBrush", 2); Write(note, "Font.Text", "ZoneMutedBrush", 17); // le nom d'une zone discrète ne s'affiche pas ici
        }
        d.Close(); return new DrawingImage(picture);
    }
}
