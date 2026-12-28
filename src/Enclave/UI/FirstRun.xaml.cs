using System.Windows;
using System.Windows.Controls;
using Enclave.Core;
using Enclave.Shell;
using Monitor = Enclave.Core.Monitor;
namespace Enclave.UI;

/// <summary>Premier lancement : montre la proposition, ne change rien avant une réponse. Fermer la fenêtre ne décide rien.</summary>
sealed partial class FirstRun : Window
{
    sealed class Choice(Zone z) { public Zone Zone => z; public bool On { get; set; } = true; }
    readonly Session _s; readonly List<Choice> _choices; readonly Monitor _m; readonly int _total; 

    public FirstRun(Session s, IReadOnlyList<Item> items)
    {
        _s = s; _total = items.Count; _m = s.Monitors.First(m => m.Primary); InitializeComponent(); Theme.Frame(this);
        _choices = Starter.Propose(items, _m, k => L.T(k)).Select(z => new Choice(z)).ToList();
        foreach (var c in _choices.Where(c => !c.Zone.IsInbox))
        {
            var box = new CheckBox { IsChecked = true, VerticalAlignment = VerticalAlignment.Center }; var name = new TextBox { Text = c.Zone.Title, Width = 170, Height = 28, MaxLength = 80, Margin = new(8, 0, 24, 8) };
            System.Windows.Automation.AutomationProperties.SetName(box, c.Zone.Title); System.Windows.Automation.AutomationProperties.SetName(name, c.Zone.Title);
            RoutedEventHandler toggle = (_, _) => { c.On = box.IsChecked == true; Draw(); }; box.Checked += toggle; box.Unchecked += toggle; name.TextChanged += (_, _) => { if (name.Text.Trim().Length > 0) c.Zone.Title = name.Text.Trim(); Draw(); };
            var row = new StackPanel { Orientation = Orientation.Horizontal }; row.Children.Add(box); row.Children.Add(name); Choices.Children.Add(row);
        }
        Draw();
    }
    List<Zone> Kept() => _choices.Where(c => c.On).Select(c => c.Zone).ToList();
    public void Draw()
    {
        var zones = Kept(); int inbox = _total - zones.Sum(z => z.Items.Count); Starter.Arrange(zones, inbox, _m);
        Preview.Source = Miniature.Draw([(_m.Bounds, _s.Wall(_m.Id))], zones.Select(z => (z, Layout.Wanted(z, _m), (z.IsInbox ? inbox : z.Items.Count) is 1 ? L.T("FirstCountOne") : L.T("FirstCount", z.IsInbox ? inbox : z.Items.Count))), 776, 380);
    }
    void ShowAdjust(object s, RoutedEventArgs e) { Adjust.Visibility = Visibility.Visible; AdjustButton.Visibility = Visibility.Collapsed; }
    void Accept(object s, RoutedEventArgs e) { var zones = Kept(); _s.Modify(L.T("DoFirst"), () => { _s.Config.Zones = zones; _s.Config.Welcomed = true; }); Close(); }
    void None(object s, RoutedEventArgs e) { _s.Config.Welcomed = true; _s.SaveNow(); Close(); }
}
