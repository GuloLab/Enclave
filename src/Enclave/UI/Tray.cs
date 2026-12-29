using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Enclave.Shell;
namespace Enclave.UI;

/// <summary>Icône de la zone de notification et son menu.</summary>
sealed class Tray : IDisposable
{
    public const string Mark = "M 18 6 L 51 6 A 5 5 0 0 1 56 11 L 56 19 A 3 3 0 0 1 53 22 L 49 22 A 3 3 0 0 1 46 19 A 2 2 0 0 0 44 17 L 21 17 A 2 2 0 0 0 19 19 L 19 45 A 2 2 0 0 0 21 47 L 44 47 A 2 2 0 0 0 46 45 A 3 3 0 0 1 49 42 L 53 42 A 3 3 0 0 1 56 45 L 56 53 A 5 5 0 0 1 51 58 L 18 58 A 10 10 0 0 1 8 48 L 8 16 A 10 10 0 0 1 18 6 Z";
    readonly Session _s; readonly HwndSource _w; readonly uint _restarted = Native.RegisterWindowMessage("TaskbarCreated"); IntPtr _icon; ContextMenu? _menu;
    const int Callback = 0x8001;

    public Tray(Session s)
    {
        _s = s; _w = new(new HwndSourceParameters("Enclave.Notification") { WindowStyle = unchecked((int)0x80000000), ExtendedWindowStyle = Native.EX_TOOLWINDOW, Width = 1, Height = 1, PositionX = -32000, PositionY = -32000 });
        _w.AddHook(Hook); Refresh();
    }
    Native.NOTIFYICONDATA Data(uint flags) => new() { Size = Marshal.SizeOf<Native.NOTIFYICONDATA>(), Hwnd = _w.Handle, Id = 1, Flags = flags, Callback = Callback, Icon = _icon, Tip = "Enclave", Info = "", Title = "" };
    public void Refresh()
    {
        var old = _icon; _icon = Render(Native.GetSystemMetrics(49), Theme.LightTaskbar ? Color.FromRgb(0x11, 0x13, 0x15) : Colors.White, _s.Hidden ? 0.45 : 1);
        var d = Data(7); if (!Native.Shell_NotifyIcon(1, ref d)) Native.Shell_NotifyIcon(0, ref d); if (old != 0) Native.DestroyIcon(old);
    }
    public void Notify(string text) { var d = Data(0x10); d.Title = "Enclave"; d.Info = text.Length > 255 ? text[..255] : text; d.InfoFlags = 0x10; Native.Shell_NotifyIcon(1, ref d); } // 0x10 : sans son
    static IntPtr Render(int size, Color c, double opacity)
    {
        var v = new DrawingVisual(); Brush B(double o) => new SolidColorBrush(c) { Opacity = o * opacity };
        using (var d = v.RenderOpen()) { d.PushTransform(new ScaleTransform(size / 64.0, size / 64.0)); d.DrawGeometry(B(1), null, Geometry.Parse(Mark)); d.DrawRoundedRectangle(B(0.74), null, new(25, 27, 16, 10), 3, 3); d.DrawRoundedRectangle(B(0.46), null, new(46, 27, 10, 10), 3, 3); }
        var t = new RenderTargetBitmap(size, size, 96, 96, PixelFormats.Pbgra32); t.Render(v); var e = new PngBitmapEncoder(); e.Frames.Add(BitmapFrame.Create(t)); using var m = new MemoryStream(); e.Save(m);
        return Native.CreateIconFromResourceEx(m.ToArray(), (uint)m.Length, true, 0x30000, size, size, 0);
    }
    IntPtr Hook(IntPtr h, int msg, IntPtr w, IntPtr l, ref bool handled)
    {
        if (msg == _restarted) Refresh();
        else if (msg == Callback && (int)l == 0x202 && _s.Config.Zones.Count > 0) _s.SetHidden(!_s.Hidden);
        else if (msg == Callback && (int)l == 0x205) Menu();
        return 0;
    }
    void Menu()
    {
        if (_menu is { IsOpen: true }) return;
        MenuItem Item(string text, Action a, bool on = true, string key = "") { var i = new MenuItem { Header = text, IsEnabled = on, InputGestureText = key }; i.Click += (_, _) => a(); return i; }
        _menu = new() { Placement = System.Windows.Controls.Primitives.PlacementMode.MousePoint };
        _menu.Items.Add(Item(L.T(_s.Hidden ? "MenuShow" : "MenuHide"), () => _s.SetHidden(!_s.Hidden), _s.Config.Zones.Count > 0));
        _menu.Items.Add(Item(L.T("PeekTitle"), _s.TogglePeek, _s.Config.Zones.Count > 0, _s.Config.Settings.Peek.Key == 0 ? "" : L.Keys(_s.Config.Settings.Peek)));
        _menu.Items.Add(new Separator()); _menu.Items.Add(Item(L.T("MenuNew"), () => _s.CreateZone(null))); _menu.Items.Add(Item(L.T("MenuNewFolder"), () => _s.CreateFolderZone(null))); _menu.Items.Add(Item(L.T("MenuNewSmart"), () => _s.CreateSmartZone(null))); _menu.Items.Add(Item(L.T("MenuNewBasket"), () => _s.CreateBasket(null))); _menu.Items.Add(new Separator());
        _menu.Items.Add(Item(_s.NextUndo is { } u ? L.T("MenuUndo", u) : L.T("MenuUndoNone"), _s.Undo, _s.NextUndo != null));
        _menu.Items.Add(Item(L.T("MenuSnapshot"), () => _s.SaveSnapshot(L.T("SnapshotManual", DateTime.Now)), _s.Config.Zones.Count > 0));
        _menu.Items.Add(Item(L.T("MenuSettings"), _s.OpenSettings)); _menu.Items.Add(Item(L.T("MenuQuit"), Application.Current.Shutdown));
        Native.SetForegroundWindow(_w.Handle); _menu.IsOpen = true; // au premier plan, sinon un clic ailleurs ne le ferme pas
    }
    public void Dispose() { var d = Data(0); Native.Shell_NotifyIcon(2, ref d); if (_icon != 0) Native.DestroyIcon(_icon); _w.Dispose(); }
}
