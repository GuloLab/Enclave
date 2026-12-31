using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using Enclave.Core;
namespace Enclave.UI;

/// <summary>Champs communs aux règles et aux recherches.</summary>
static class Fields
{
    /// <summary>Bouton qui ouvre un menu de choix, dans le même style que les autres menus.</summary>
    public static Button Choice<T>(string name, IReadOnlyList<(T Value, string Text)> options, T now, Action<T> pick)
    {
        var text = new TextBlock { TextTrimming = TextTrimming.CharacterEllipsis }; var arrow = new TextBlock { Text = (string)Application.Current.FindResource("Glyph.ChevronDown"), FontSize = 10, VerticalAlignment = VerticalAlignment.Center, Margin = new(8, 1, 0, 0) }; arrow.SetResourceReference(TextBlock.FontFamilyProperty, "Font.Icons"); DockPanel.SetDock(arrow, Dock.Right);
        var face = new DockPanel(); face.Children.Add(arrow); face.Children.Add(text); var b = new Button { HorizontalContentAlignment = HorizontalAlignment.Stretch, Padding = new(10, 0, 10, 0), Content = face };
        void Set(T v) { var t = options.FirstOrDefault(o => Equals(o.Value, v)).Text ?? $"{v}"; text.Text = t; System.Windows.Automation.AutomationProperties.SetName(b, $"{name} : {t}"); }
        Set(now); b.Click += (_, _) =>
        {
            var m = new ContextMenu { PlacementTarget = b, Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom, MaxHeight = 380, IsTextSearchEnabled = true };
            foreach (var (value, label) in options) { var i = new MenuItem { Header = label, IsChecked = Equals(value, now) }; i.Click += (_, _) => { now = value; Set(value); pick(value); }; m.Items.Add(i); }
            m.Opened += (_, _) => m.Items.OfType<MenuItem>().FirstOrDefault(i => i.IsChecked)?.Focus(); m.IsOpen = true; // une longue liste s'ouvre sur le choix en cours
        };
        return b;
    }
    /// <summary>Champ de texte, validé par Entrée ou en le quittant.</summary>
    public static TextBox Text(string name, string value, string hint, Action<string> commit)
    {
        var t = new TextBox { Text = value, MaxLength = 200, Height = 32, ToolTip = hint.Length > 0 ? hint : null }; System.Windows.Automation.AutomationProperties.SetName(t, name); void Done() { if (t.Text.Trim() == value) return; value = t.Text.Trim(); commit(value); }
        t.LostKeyboardFocus += (_, _) => Done(); t.KeyDown += (_, e) => { if (e.Key == Key.Enter) { e.Handled = true; Done(); } }; return t;
    }
    public static FrameworkElement Labelled(string name, FrameworkElement field)
    {
        var l = new TextBlock { Text = name, Margin = new(0, 0, 0, 4) }; l.SetResourceReference(FrameworkElement.StyleProperty, "Hint"); var p = new StackPanel { Width = 182, Margin = new(0, 0, 12, 10) }; p.Children.Add(l); p.Children.Add(field); return p;
    }
    /// <param name="target">Montre le critère « cible du raccourci », réservé aux règles.</param>
    /// <param name="edit">Applique un changement au filtre, de façon annulable.</param>
    public static Panel Filter(Filter f, bool target, Action<Action> edit)
    {
        var p = new WrapPanel(); void Add(string name, FrameworkElement field) => p.Children.Add(Labelled(name, field));
        List<(int, string)> With(int now, List<(int, string)> known) { if (known.All(k => k.Item1 != now)) known.Add((now, $"{now}")); return known; } // valeur écrite à la main dans le fichier
        Add(L.T("IfKind"), Choice(L.T("IfKind"), Enum.GetValues<Kind>().Select(k => (k, L.Kind(k))).ToList(), f.Kind, v => edit(() => f.Kind = v)));
        Add(L.T("IfExtensions"), Text(L.T("IfExtensions"), f.Extensions, L.T("IfExtensionsHint"), v => edit(() => f.Extensions = v)));
        Add(L.T("IfName"), Text(L.T("IfName"), f.Name, L.T("IfNameHint"), v => edit(() => f.Name = v)));
        Add(L.T("IfDate"), Choice(L.T("IfDate"), With(f.Days, [(0, L.T("AnyDate")), (1, L.T("SinceDay")), (7, L.T("Since", 7)), (30, L.T("Since", 30)), (-30, L.T("Before", 30)), (-90, L.T("Before", 90)), (-365, L.T("Before", 365))]), f.Days, v => edit(() => f.Days = v)));
        Add(L.T("IfSize"), Choice(L.T("IfSize"), With(f.Megabytes, [(0, L.T("AnySize")), (-1, L.T("Under", 1)), (10, L.T("Over", 10)), (100, L.T("Over", 100)), (1000, L.T("Over", 1000))]), f.Megabytes, v => edit(() => f.Megabytes = v)));
        if (target) Add(L.T("IfTarget"), Text(L.T("IfTarget"), f.Target, L.T("IfTargetHint"), v => edit(() => f.Target = v)));
        return p;
    }
}

/// <summary>Modifie la recherche d'une zone intelligente. Le résultat se voit en direct dans la zone.</summary>
sealed class QueryWindow : Window
{
    readonly Session _s; readonly Guid _id;
    public QueryWindow(Session s, Guid zone)
    {
        _s = s; _id = zone; Width = 620; SizeToContent = SizeToContent.Height; ResizeMode = ResizeMode.NoResize; WindowStartupLocation = WindowStartupLocation.CenterScreen; UseLayoutRounding = true; Topmost = false;
        SetResourceReference(BackgroundProperty, "WindowBrush"); SetResourceReference(FontFamilyProperty, "Font.Text"); SetResourceReference(FontSizeProperty, "FontSize.Body"); Theme.Frame(this);
        s.Reloaded += Build; Closing += (_, _) => Keyboard.ClearFocus(); Closed += (_, _) => s.Reloaded -= Build; PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) Close(); }; Build();
    }
    Zone? Zone => _s.Config.Zones.Find(z => z.Id == _id && z.Query != null);
    /// <summary>Le titre d'une zone discrète reste tu : la barre des tâches le montrerait dans une capture.</summary>
    public void Retitle() { if (Zone is { } z) Title = z.Private ? L.T("MenuQuery") : L.T("QueryTitle", z.Title); }
    void Build()
    {
        if (Zone is not { } z) { Close(); return; }
        _s.Protect(this); var p = new StackPanel { Margin = new(24, 20, 12, 14) }; void Edit(Action a) => _s.Modify(L.T("DoQuery", z.Title), a);
        var path = new TextBlock { Text = z.Query!.Folder, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center }; path.SetResourceReference(TextBlock.ForegroundProperty, "TextBrush");
        var pick = new Button { Content = L.T("Choose"), Margin = new(12, 0, 12, 0) }; pick.Click += (_, _) => { if (Session.AskFolder(z.Query.Folder) is { } d) { Edit(() => z.Query.Folder = d); path.Text = d; } }; DockPanel.SetDock(pick, Dock.Right);
        var row = new DockPanel { Margin = new(0, 0, 0, 12) }; row.Children.Add(pick); row.Children.Add(path); p.Children.Add(row);
        var deep = new CheckBox { Content = L.T("QueryDeep"), IsChecked = z.Query.Deep, Margin = new(0, 0, 0, 16) }; deep.Checked += (_, _) => Edit(() => z.Query.Deep = true); deep.Unchecked += (_, _) => Edit(() => z.Query.Deep = false); p.Children.Add(deep);
        p.Children.Add(Fields.Filter(z.Query.If, false, Edit)); var hint = new TextBlock { Text = L.T("QueryHint") }; hint.SetResourceReference(StyleProperty, "Hint"); p.Children.Add(hint); Content = p;
    }
}
