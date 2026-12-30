using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using Enclave.Core;
using Enclave.Shell;
using Microsoft.Win32;
namespace Enclave.UI;

sealed partial class SettingsWindow : Window
{
    const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run"; readonly Session _s; readonly bool _ready; // les valeurs lues au départ ne sont pas des choix
    public SettingsWindow(Session s)
    {
        _s = s; InitializeComponent(); Theme.Frame(this); var c = s.Config.Settings;
        (c.Theme switch { ThemeChoice.Dark => Dark, ThemeChoice.Light => Light, _ => Auto }).IsChecked = true; (c.TitleAlign switch { TitleAlign.Center => TitleCenter, TitleAlign.Right => TitleRight, _ => TitleLeft }).IsChecked = true; TitleBold.IsChecked = c.TitleBold; TitleItalic.IsChecked = c.TitleItalic;
        TitleFont.Content = Fields.Choice(L.T("TitleFont"), System.Windows.Media.Fonts.SystemFontFamilies.Select(f => f.Source).Order(StringComparer.CurrentCultureIgnoreCase).Select(n => ((string?)n, n)).Prepend((null, L.T("TitleFontDefault"))).ToList(), c.TitleFont, v => { _s.Config.Settings.TitleFont = v; _s.SettingsChanged(); });
        Hover.IsChecked = c.OpenOnHover; Snap.IsChecked = c.Snap; Dialogs.IsChecked = c.Dialogs;
        using var k = Registry.CurrentUser.OpenSubKey(RunKey); AutoStart.IsChecked = k?.GetValue("Enclave") is string; PeekKey.Text = L.Keys(c.Peek); _ready = true;
        s.Reloaded += Refresh; Closing += (_, _) => Keyboard.ClearFocus(); Closed += (_, _) => { s.Reloaded -= Refresh; _scan?.Cancel(); }; Refresh(); // quitter un champ le valide
        PreviewKeyDown += (_, e) => { if (e.Key == Key.Z && Keyboard.Modifiers == ModifierKeys.Control && e.OriginalSource is not TextBox { IsReadOnly: false }) { e.Handled = true; s.Undo(); } };
    }
    void Changed(object s, RoutedEventArgs e)
    {
        if (!_ready) return;
        var c = _s.Config.Settings; c.Theme = Dark.IsChecked == true ? ThemeChoice.Dark : Light.IsChecked == true ? ThemeChoice.Light : ThemeChoice.Auto; c.TitleAlign = TitleCenter.IsChecked == true ? TitleAlign.Center : TitleRight.IsChecked == true ? TitleAlign.Right : TitleAlign.Left; c.TitleBold = TitleBold.IsChecked == true; c.TitleItalic = TitleItalic.IsChecked == true; c.OpenOnHover = Hover.IsChecked == true; c.Snap = Snap.IsChecked == true; c.Dialogs = Dialogs.IsChecked == true; _s.SettingsChanged();
    }
    void AutoStartClick(object s, RoutedEventArgs e)
    {
        if (!_ready) return;
        using var k = Registry.CurrentUser.CreateSubKey(RunKey);
        if (AutoStart.IsChecked == true) k.SetValue("Enclave", $"\"{Environment.ProcessPath}\""); else k.DeleteValue("Enclave", false);
    }
    void Navigate(object s, RoutedEventArgs e)
    {
        if (Clean is null) return; // pendant la construction
        foreach (var (nav, page) in new[] { (NavOptions, Options), (NavRules, Rules), (NavContexts, Contexts), (NavHistory, Snapshots), (NavClean, Clean) }) page.Visibility = s == nav ? Visibility.Visible : Visibility.Collapsed;
        Refresh();
    }
    /// <summary>Relit la page affichée.</summary>
    void Refresh()
    {
        Native.Guard(new WindowInteropHelper(this).EnsureHandle(), _s.Config.Zones.Exists(z => z.Private)); // ces pages nomment les zones discrètes et leur contenu
        if (NavRules.IsChecked == true) ListRules(); else if (NavContexts.IsChecked == true) ListContexts(); else if (NavHistory.IsChecked == true) ListPast(); else if (NavClean.IsChecked == true) Scan();
    }

    // ---- Raccourci de Peek ----

    void PeekTyped(object s, KeyEventArgs e)
    {
        var k = e.Key == Key.System ? e.SystemKey : e.Key; if (k == Key.Tab) return;
        e.Handled = true; if (k is Key.LeftCtrl or Key.RightCtrl or Key.LeftAlt or Key.RightAlt or Key.LeftShift or Key.RightShift or Key.LWin or Key.RWin) return;
        var m = Keyboard.Modifiers; var cut = k is Key.Escape or Key.Back or Key.Delete ? default : new Shortcut((m.HasFlag(ModifierKeys.Alt) ? Shortcut.Alt : 0) | (m.HasFlag(ModifierKeys.Control) ? Shortcut.Ctrl : 0) | (m.HasFlag(ModifierKeys.Shift) ? Shortcut.Shift : 0) | (m.HasFlag(ModifierKeys.Windows) ? Shortcut.Win : 0), KeyInterop.VirtualKeyFromKey(k));
        PeekHint.Text = cut.Key != 0 && !cut.Allowed ? L.T("PeekRefused") : _s.SetPeek(cut) ? L.T("PeekSettingHint") : L.T("PeekTaken", L.Keys(cut)); PeekKey.Text = L.Keys(_s.Config.Settings.Peek);
    }
}
