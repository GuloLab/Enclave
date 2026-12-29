using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using Enclave.Core;
using Enclave.Shell;
namespace Enclave.UI;

/// <summary>Barre collée à une boîte Ouvrir ou Enregistrer d'un autre logiciel : un bouton par dossier montré dans une zone.</summary>
sealed class DialogBar : Window
{
    readonly Session _s; readonly WrapPanel _row = new() { Margin = new(8, 6, 2, 0) }; readonly Native.WinEventProc _moved; readonly IntPtr _hook;
    public IntPtr Dialog { get; } public IntPtr Handle { get; }

    public DialogBar(Session s, IntPtr dialog, IReadOnlyList<(string Title, string Path, bool Smart)> places, bool secret)
    {
        _s = s; Dialog = dialog; Title = L.T("DialogBar"); WindowStyle = WindowStyle.None; ResizeMode = ResizeMode.NoResize; ShowInTaskbar = false; ShowActivated = false; Topmost = true; SizeToContent = SizeToContent.WidthAndHeight; WindowStartupLocation = WindowStartupLocation.Manual; UseLayoutRounding = true;
        SetResourceReference(BackgroundProperty, "CardBrush"); SetResourceReference(FontFamilyProperty, "Font.Text"); SetResourceReference(FontSizeProperty, "FontSize.Body");
        Handle = new WindowInteropHelper(this).EnsureHandle(); Native.SetWindowLongPtr(Handle, Native.EXSTYLE, Native.GetWindowLongPtr(Handle, Native.EXSTYLE) | Native.EX_TOOLWINDOW | Native.EX_NOACTIVATE); int round = 2; Native.DwmSetWindowAttribute(Handle, 33, ref round, 4); if (secret) Native.Guard(Handle, true);
        HwndSource.FromHwnd(Handle).AddHook((IntPtr h, int m, IntPtr w, IntPtr l, ref bool handled) => { if (m != 0x21) return 0; handled = true; return 3; }); // un clic laisse la boîte active

        foreach (var (title, path, smart) in places)
        {
            var glyph = new TextBlock { FontSize = 14, Margin = new(0, 0, 8, 0), VerticalAlignment = VerticalAlignment.Center }; glyph.SetResourceReference(TextBlock.FontFamilyProperty, "Font.Icons"); glyph.SetResourceReference(TextBlock.TextProperty, smart ? "Glyph.SmartZone" : "Glyph.FolderZone");
            var text = new StackPanel { Orientation = Orientation.Horizontal }; text.Children.Add(glyph); text.Children.Add(new TextBlock { Text = title, MaxWidth = 180, TextTrimming = TextTrimming.CharacterEllipsis });
            var b = new Button { Content = text, ToolTip = secret ? null : path, Padding = new(10, 0, 10, 0), Margin = new(0, 0, 6, 6), Focusable = false }; AutomationProperties.SetName(b, L.T("DialogGo", title)); AutomationProperties.SetHelpText(b, path); b.Click += (_, _) => Go(path);
            b.GotKeyboardFocus += (_, _) => { b.SetResourceReference(BackgroundProperty, "NavSelectedBrush"); b.SetResourceReference(ForegroundProperty, "SelectedTextBrush"); b.SetResourceReference(BorderBrushProperty, "AccentTextBrush"); }; b.LostKeyboardFocus += (_, _) => { b.ClearValue(BackgroundProperty); b.ClearValue(ForegroundProperty); b.ClearValue(BorderBrushProperty); }; // WPF ne montre son cadre qu'après une première touche
            _row.Children.Add(b);
        }
        if (s.Config.Settings.Peek is { Key: not 0 } key)
        {
            var hint = new TextBlock { Text = L.Keys(key) }; hint.SetResourceReference(StyleProperty, "KbdText"); var box = new Border { Child = hint, Margin = new(2, 0, 6, 6), ToolTip = L.T("DialogKeys") }; box.SetResourceReference(StyleProperty, "Kbd"); _row.Children.Add(box);
        }
        KeyboardNavigation.SetDirectionalNavigation(_row, KeyboardNavigationMode.Cycle); KeyboardNavigation.SetTabNavigation(_row, KeyboardNavigationMode.Cycle);
        var edge = new Border { CornerRadius = new(8), Child = new ScrollViewer { Content = _row, MaxHeight = 128, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Focusable = false } }; edge.SetResourceReference(Border.BorderBrushProperty, "ControlBorderBrush"); edge.SetResourceReference(Border.BorderThicknessProperty, "ZoneLine"); Content = edge;

        _moved = (_, _, h, obj, _, _, _) => { if (h == Dialog && obj == 0) Place(); }; _hook = Native.SetWinEventHook(0x800B, 0x800B, 0, _moved, Native.Pid(dialog), 0, 0);
        SizeChanged += (_, _) => Place(); PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) { e.Handled = true; Back(); } }; Closed += (_, _) => Native.UnhookWinEvent(_hook); Place();
    }
    /// <summary>Sous la boîte ; au-dessus s'il n'y a pas la place ; sur sa barre de titre si elle remplit l'écran.</summary>
    void Place()
    {
        if (Native.DwmGetWindowAttribute(Dialog, 9, out var r, 16) != 0) return; // 9 : cadre visible, sans l'ombre
        var d = r.ToBox(); var m = _s.MonitorOf(d); MaxWidth = Math.Max(320, d.W / m.Scale); double w = ActualWidth * m.Scale, h = ActualHeight * m.Scale, gap = 6 * m.Scale;
        double y = d.Bottom + gap + h <= m.Work.Bottom ? d.Bottom + gap : d.Y - gap - h >= m.Work.Y ? d.Y - gap - h : Math.Max(d.Y, m.Work.Y);
        Native.SetWindowPos(Handle, Native.TOPMOST, (int)Math.Clamp(d.X + (d.W - w) / 2, m.Work.X, Math.Max(m.Work.X, m.Work.Right - w)), (int)y, 0, 0, Native.NOSIZE | Native.NOACTIVATE);
    }
    /// <summary>Donne le clavier à la barre.</summary>
    public void Take() { Keys(true); Native.SetForegroundWindow(Handle); Activate(); _row.Children[0].Focus(); }
    void Back() { Keys(false); Native.SetForegroundWindow(Dialog); }
    void Keys(bool on) { foreach (var b in _row.Children.OfType<Button>()) b.Focusable = on; } // sinon, un clic prendrait le clavier à la boîte
    async void Go(string path)
    {
        if (Native.GetForegroundWindow() == Handle) Back();
        FileBox.Forget(Dialog, path); _row.IsEnabled = false; if (!await Task.Run(() => FileBox.Go(Dialog, path))) _s.Notify(L.T("DialogFailed", path)); _row.IsEnabled = true;
    }
}
