using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Threading;
using Enclave.Core;
using Enclave.Shell;
namespace Enclave.UI;

/// <summary>Rectangle tracé sur le bureau. Rien n'est créé tant que l'utilisateur ne clique pas sur « Créer une zone ici ».</summary>
sealed class Draft
{
    readonly Session _s; readonly Window _w; readonly StackPanel _create; readonly IntPtr _h; readonly DispatcherTimer _gone; Box _box; bool _drawing;
    public Draft(Session s)
    {
        _s = s; _create = new() { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center }; var row = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center, Margin = new(0, 6, 0, 0) };
        Button Make(string text, string? tip, Action<Box> make) { var b = new Button { Content = text, ToolTip = tip, Focusable = false }; System.Windows.Automation.AutomationProperties.SetName(b, tip ?? text); b.Click += (_, _) => { var box = _box; Dismiss(); make(box); }; return b; }
        var plain = Make(L.T("CreateHere"), null, x => s.CreateZone(x)); plain.SetResourceReference(FrameworkElement.StyleProperty, "Primary"); _create.Children.Add(plain); _create.Children.Add(row);
        foreach (var (glyph, tip, make) in new (string, string, Action<Box>)[] { ("\uE8B7", L.T("MenuNewFolder"), x => s.CreateFolderZone(x)), ("\uE721", L.T("MenuNewSmart"), x => s.CreateSmartZone(x)), (ZoneWindow.BasketGlyph, L.T("MenuNewBasket"), x => s.CreateBasket(x)) }) { var g = Make(glyph, tip, make); g.SetResourceReference(Control.FontFamilyProperty, "Font.Icons"); g.Margin = new(3, 0, 3, 0); row.Children.Add(g); }
        var b = new Border { BorderThickness = new(1), CornerRadius = new(8), Child = _create }; b.SetResourceReference(Border.BackgroundProperty, "ZoneDropFillBrush"); b.SetResourceReference(Border.BorderBrushProperty, "ZoneSnapGuideBrush");
        _w = new Window { WindowStyle = WindowStyle.None, AllowsTransparency = true, Background = null, ResizeMode = ResizeMode.NoResize, ShowInTaskbar = false, ShowActivated = false, Topmost = true, Title = L.T("CreateHere"), Content = b };
        _h = new WindowInteropHelper(_w).EnsureHandle(); Native.SetWindowLongPtr(_h, Native.EXSTYLE, Native.GetWindowLongPtr(_h, Native.EXSTYLE) | Native.EX_TOOLWINDOW | Native.EX_NOACTIVATE);
        _gone = new() { Interval = TimeSpan.FromSeconds(6) }; _gone.Tick += (_, _) => Dismiss();
    }
    public void Follow(Box b)
    {
        if (b.W < 12 && b.H < 12 && !_drawing) return;
        _drawing = true; Through(true); _create.Visibility = Visibility.Hidden; Place(b); if (!_w.IsVisible) _w.Show();
    }
    public void Propose(Box b)
    {
        if (!_drawing) return;
        _drawing = false; double s = _s.MonitorOf(b).Scale; if (b.W < Layout.MinW * s || b.H < Layout.MinH * s) { Dismiss(); return; }
        Place(b); _create.Visibility = Visibility.Visible; Through(false); _gone.Start();
    }
    public void Dismiss() { _gone.Stop(); _drawing = false; if (_w.IsVisible) _w.Hide(); }
    void Place(Box b) { _box = b; Native.SetWindowPos(_h, Native.TOPMOST, (int)b.X, (int)b.Y, Math.Max(1, (int)b.W), Math.Max(1, (int)b.H), Native.NOACTIVATE); }
    void Through(bool on) { long s = Native.GetWindowLongPtr(_h, Native.EXSTYLE); Native.SetWindowLongPtr(_h, Native.EXSTYLE, (IntPtr)(on ? s | 0x20 : s & ~0x20L)); }
}
