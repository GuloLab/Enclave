using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Threading;
using Enclave.Shell;
using Monitor = Enclave.Core.Monitor;
namespace Enclave.UI;

/// <summary>Carte flottante : une phrase, et au besoin une ou deux actions.</summary>
sealed class Note : Window
{
    static Note? _open; bool _closing; public static bool Shown => _open != null;
    /// <param name="at">Point de l'écran, en pixels, près duquel l'ouvrir.</param>
    /// <param name="secret">Vient d'une zone discrète : la carte non plus n'apparaît pas dans les captures.</param>
    /// <param name="offer">Proposition : ne prend pas le clavier, et s'en va seule au bout de 20 s.</param>
    public Note(string text, Point at, Monitor m, bool secret, bool offer, params (string Label, Action Do)[] actions)
    {
        _open?.Close(); _open = this; Title = text; WindowStyle = WindowStyle.None; ResizeMode = ResizeMode.NoResize; ShowInTaskbar = false; Topmost = true; ShowActivated = !offer; SizeToContent = SizeToContent.WidthAndHeight; WindowStartupLocation = WindowStartupLocation.Manual; UseLayoutRounding = true;
        SetResourceReference(BackgroundProperty, "CardBrush"); SetResourceReference(FontFamilyProperty, "Font.Text"); SetResourceReference(FontSizeProperty, "FontSize.Body");
        var h = new WindowInteropHelper(this).EnsureHandle(); Native.SetWindowLongPtr(h, Native.EXSTYLE, Native.GetWindowLongPtr(h, Native.EXSTYLE) | Native.EX_TOOLWINDOW); int round = 2; Native.DwmSetWindowAttribute(h, 33, ref round, 4); if (secret) Native.Guard(h, true);

        var icon = new TextBlock { Text = "\uE946", FontSize = 16, Margin = new(0, 1, 10, 0) }; icon.SetResourceReference(TextBlock.FontFamilyProperty, "Font.Icons"); icon.SetResourceReference(TextBlock.ForegroundProperty, "AccentTextBrush"); DockPanel.SetDock(icon, Dock.Left);
        var body = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, MaxWidth = 320 }; body.SetResourceReference(TextBlock.ForegroundProperty, "TextBrush"); System.Windows.Automation.AutomationProperties.SetLiveSetting(body, System.Windows.Automation.AutomationLiveSetting.Assertive);
        var buttons = new WrapPanel { Margin = new(0, 12, 0, 0), Visibility = actions.Length > 0 ? Visibility.Visible : Visibility.Collapsed };
        foreach (var (label, act) in actions) { var b = new Button { Content = label, Margin = new(0, 0, 8, 0) }; if (offer && buttons.Children.Count == 0) b.SetResourceReference(StyleProperty, "Primary"); b.Click += (_, _) => { Close(); act(); }; buttons.Children.Add(b); }
        var right = new StackPanel(); right.Children.Add(body); right.Children.Add(buttons); var row = new DockPanel { Margin = new(14, 12, 14, 14) }; row.Children.Add(icon); row.Children.Add(right);
        var edge = new Border { CornerRadius = new(8), Child = row }; edge.SetResourceReference(Border.BorderBrushProperty, "ControlBorderBrush"); edge.SetResourceReference(Border.BorderThicknessProperty, "ZoneLine"); Content = edge;

        Native.SetWindowPos(h, 0, (int)at.X, (int)at.Y, 0, 0, Native.NOSIZE | Native.NOZORDER | Native.NOACTIVATE); // sur le bon écran avant de mesurer
        SizeChanged += (_, _) => { double w = ActualWidth * m.Scale, t = ActualHeight * m.Scale, gap = 8 * m.Scale; Native.SetWindowPos(h, 0, (int)Math.Clamp(at.X + gap, m.Work.X, Math.Max(m.Work.X, m.Work.Right - w)), (int)Math.Clamp(at.Y + gap, m.Work.Y, Math.Max(m.Work.Y, m.Work.Bottom - t)), 0, 0, Native.NOSIZE | Native.NOZORDER | Native.NOACTIVATE); };
        PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) { e.Handled = true; Close(); } }; Closing += (_, _) => _closing = true; Closed += (_, _) => { if (_open == this) _open = null; };
        if (!offer) { Deactivated += (_, _) => { if (!_closing) Close(); }; ContentRendered += (_, _) => { Native.SetForegroundWindow(h); Activate(); (buttons.Children.Count > 0 ? buttons.Children[0] : this).Focus(); }; return; } // « Loaded » arrive ici avant la fin de Show : la fenêtre prend sa taille en s'affichant
        var late = new DispatcherTimer { Interval = TimeSpan.FromSeconds(20) }; late.Tick += (_, _) => { if (!IsMouseOver && !IsKeyboardFocusWithin) Close(); }; late.Start(); Closed += (_, _) => late.Stop();
    }
}
