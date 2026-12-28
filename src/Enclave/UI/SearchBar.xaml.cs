using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using Enclave.Core;
using Enclave.Shell;
using Monitor = Enclave.Core.Monitor;
namespace Enclave.UI;

/// <summary>Un résultat de la recherche sur toutes les zones.</summary>
sealed record Found(ItemVm Item, Zone Zone);

/// <summary>Barre de recherche de Peek, au-dessus des zones appelées devant les applications.</summary>
sealed partial class SearchBar : Window
{
    readonly Session _s; public IntPtr Handle { get; }
    public SearchBar(Session s, Monitor m)
    {
        _s = s; InitializeComponent(); Handle = new WindowInteropHelper(this).EnsureHandle();
        Native.SetWindowLongPtr(Handle, Native.EXSTYLE, Native.GetWindowLongPtr(Handle, Native.EXSTYLE) | Native.EX_TOOLWINDOW); int round = 2; Native.DwmSetWindowAttribute(Handle, 33, ref round, 4);
        Native.SetWindowPos(Handle, Native.TOPMOST, (int)(m.Bounds.X + (m.Bounds.W - 560 * m.Scale) / 2), (int)(m.Bounds.Y + m.Bounds.H * 0.12), 0, 0, Native.NOSIZE | Native.NOACTIVATE);
        if (s.Config.Zones.Exists(z => z.Private)) Native.Guard(Handle, true); // ses résultats nomment aussi le contenu des zones discrètes
        Loaded += (_, _) => Query.Focus(); PreviewKeyDown += Key; Deactivated += (_, _) => Dispatcher.BeginInvoke(() => { if (_s.IsVeil(Native.GetForegroundWindow())) _s.EndPeek(true); }); // clic à côté des zones
    }
    void Typed(object s, TextChangedEventArgs e) => Search();
    /// <summary>Relance la recherche : le texte ou le contenu des zones a changé.</summary>
    public void Search()
    {
        var found = _s.Find(Query.Text).Select(f => new Found(f.Item, f.Zone)).ToList(); bool typed = Query.Text.Trim().Length > 0; Placeholder.Visibility = Query.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        Below.Visibility = typed ? Visibility.Visible : Visibility.Collapsed; None.Visibility = typed && found.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        if (Results.ItemsSource is List<Found> old && old.SequenceEqual(found)) return;
        Results.ItemsSource = found; Results.SelectedIndex = found.Count > 0 ? 0 : -1;
    }
    void Key(object s, KeyEventArgs e)
    {
        int n = Results.Items.Count;
        switch (e.Key)
        {
            case System.Windows.Input.Key.Escape: e.Handled = true; _s.EndPeek(true); break;
            case System.Windows.Input.Key.Enter: e.Handled = true; Open(); break;
            case System.Windows.Input.Key.Down when n > 0: e.Handled = true; Results.SelectedIndex = (Results.SelectedIndex + 1) % n; break;
            case System.Windows.Input.Key.Up when n > 0: e.Handled = true; Results.SelectedIndex = (Results.SelectedIndex + n - 1) % n; break;
        }
    }
    void Picked(object s, MouseButtonEventArgs e) => Open();
    void Open() { if (Results.SelectedItem is Found f) _s.Open([f.Item]); }
}
