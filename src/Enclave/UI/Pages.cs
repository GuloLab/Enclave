using System.Text.Json;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Enclave.Core;
using Enclave.Shell;
namespace Enclave.UI;

/// <summary>Une disposition passée, dans la frise.</summary>
sealed class Past(Snapshot snapshot, Session s)
{
    bool _drawn; ImageSource? _picture;
    public Snapshot Snapshot => snapshot; public Config? Config { get; private set; }
    public string Name => snapshot.Name.Length > 0 ? snapshot.Name : L.T("SnapshotBackup");
    public string Date => snapshot.Date.ToString("d MMMM, HH:mm", L.French);
    public string Full => $"{Name}, {Date}";
    /// <summary>Lue et dessinée quand elle devient visible. Nulle si le fichier est illisible.</summary>
    public ImageSource? Picture { get { if (!_drawn) { _drawn = true; try { Config = s.Store.LoadSnapshot(snapshot); _picture = Draw(160, 100); } catch (Exception e) when (e is System.Text.Json.JsonException or IOException) { } } return _picture; } }
    public ImageSource? Draw(double w, double h)
    {
        if (Config is not { } c) return null;
        var fronts = c.Fronts(); var at = Layout.Place(fronts, s.Monitors);
        return Miniature.Draw(s.Monitors.Select(m => (m.Bounds, s.Wall(m.Id))).ToList(), fronts.Select(z => (z, Layout.Visible(z, at[z.Id].Box, s.MonitorOf(at[z.Id].Box).Scale, z.Collapsed || at[z.Id].ForcedCollapsed), "")), w, h);
    }
}

/// <summary>Pages Règles, Contextes, Dispositions et Ménage.</summary>
sealed partial class SettingsWindow
{
    static TextBlock Hinted(string text) { var t = new TextBlock { Text = text }; t.SetResourceReference(StyleProperty, "Hint"); return t; }
    static Border Card(UIElement child) { var c = new Border { Child = child }; c.SetResourceReference(StyleProperty, "Card"); KeyboardNavigation.SetTabNavigation(c, KeyboardNavigationMode.Local); return c; } // l'ordre de tabulation reste propre à chaque carte

    // ---- Règles ----

    /// <summary>Règles en cours de modification : rien ne change sur le bureau avant « Appliquer ».</summary>
    readonly Dictionary<Guid, Rule> _drafts = [];
    static Rule Copy(Rule r) => JsonSerializer.Deserialize<Rule>(JsonSerializer.Serialize(r))!;
    List<Zone> Targets => _s.Config.Zones.Where(z => !z.IsFeed).ToList();
    /// <summary>Ouvre une nouvelle règle à compléter.</summary>
    public void Draft(Rule r) { _drafts[r.Id] = r; if (NavRules.IsChecked == true) ListRules(); else NavRules.IsChecked = true; Point(r); }
    /// <summary>Montre une règle et y met le clavier.</summary>
    public void Point(Rule r)
    {
        NavRules.IsChecked = true;
        Dispatcher.BeginInvoke(DispatcherPriority.Loaded, () => { if (RuleRows.Children.OfType<Border>().FirstOrDefault(b => Equals(b.Tag, r.Id)) is { } card) { card.BringIntoView(); card.MoveFocus(new(FocusNavigationDirection.First)); } });
    }
    void AddRuleClick(object s, RoutedEventArgs e) => Draft(new() { Zone = (Targets.Find(z => !z.IsInbox) ?? Targets[0]).Id });
    void ListRules()
    {
        RuleRows.Children.Clear(); var c = _s.Config; AddRule.IsEnabled = Targets.Count > 0; var all = c.Rules.Concat(_drafts.Values.Where(d => c.Rules.All(r => r.Id != d.Id))).ToList();
        if (all.Count == 0) RuleRows.Children.Add(Hinted(L.T(Targets.Count > 0 ? "NoRule" : "NoRuleZone")));
        foreach (var saved in all)
        {
            int at = all.IndexOf(saved); bool fresh = !c.Rules.Contains(saved); var r = _drafts.GetValueOrDefault(saved.Id) ?? Copy(saved); var reach = Hinted(""); reach.VerticalAlignment = VerticalAlignment.Center; var also = new Button { Content = L.T("RuleAlso"), Margin = new(12, 0, 0, 0) };
            var preview = new TextBlock { TextWrapping = TextWrapping.Wrap, Margin = new(0, 12, 0, 10) }; preview.SetResourceReference(TextBlock.ForegroundProperty, "TextBrush"); AutomationProperties.SetLiveSetting(preview, AutomationLiveSetting.Polite);
            var apply = new Button { Content = L.T("RuleApply"), Margin = new(0, 0, 8, 0) }; apply.SetResourceReference(StyleProperty, "Primary"); AutomationProperties.SetName(apply, $"{L.T("RuleApply")} {at + 1}"); var drop = new Button { Content = L.T("RuleDrop") }; AutomationProperties.SetName(drop, $"{L.T("RuleDrop")} {at + 1}");
            var choice = new WrapPanel(); choice.Children.Add(apply); choice.Children.Add(drop); var pending = new StackPanel(); pending.Children.Add(preview); pending.Children.Add(choice);
            List<Rule> Next() => fresh ? [.. c.Rules, r] : c.Rules.Select(o => o.Id == r.Id ? r : o).ToList();
            void Count()
            {
                bool draft = _drafts.ContainsKey(r.Id); var (hits, kept) = _s.Reach(r); reach.Text = r.If.IsEmpty ? L.T("RuleEmpty") : kept.Count == 0 ? L.T("RuleReach", hits) : L.T("RuleReachKept", hits, kept.Count);
                also.Visibility = !draft && kept.Count > 0 ? Visibility.Visible : Visibility.Collapsed; pending.Visibility = draft ? Visibility.Visible : Visibility.Collapsed; if (!draft) return;
                apply.IsEnabled = c.Zones.Exists(z => z.Id == r.Zone) && !(fresh && r.If.IsEmpty); var moves = apply.IsEnabled ? c.Effect(Next(), _s.DesktopItems, DateTime.Now) : [];
                preview.Text = moves.Count == 0 ? L.T("EffectNone") : string.Join("\n", moves.Take(6).Select(m => L.T("EffectLine", m.Item.Name, m.From.Title, m.To.Title)).Prepend(L.T(moves.Count == 1 ? "EffectOne" : "Effect", moves.Count)).Concat(moves.Count > 6 ? [L.T("EffectMore", moves.Count - 6)] : []));
            }
            void Edit(Action a) { a(); if (!fresh && JsonSerializer.Serialize(r) == JsonSerializer.Serialize(saved)) _drafts.Remove(r.Id); else _drafts[r.Id] = r; Count(); }
            apply.Click += (_, _) => { var rules = Next(); _drafts.Remove(r.Id); _s.Modify(L.T("DoRule"), () => c.Rules = rules); ListRules(); Point(r); }; drop.Click += (_, _) => { _drafts.Remove(r.Id); ListRules(); };
            Button Tool(string glyph, string name, bool on, Action a) { var b = new Button { Content = glyph, Width = 28, Height = 28, IsEnabled = on, Opacity = on ? 1 : 0.35, ToolTip = name }; b.SetResourceReference(StyleProperty, "Glyph"); AutomationProperties.SetName(b, $"{name} {at + 1}"); b.Click += (_, _) => { _s.Modify(L.T("DoRule"), a); ListRules(); }; DockPanel.SetDock(b, Dock.Right); return b; }
            var head = new DockPanel { Margin = new(0, 0, 0, 12) }; var into = new TextBlock { Text = L.T("RuleInto", at + 1), VerticalAlignment = VerticalAlignment.Center, Margin = new(0, 0, 12, 0) }; into.SetResourceReference(TextBlock.ForegroundProperty, "TextBrush");
            if (!fresh) { head.Children.Add(Tool("\uE74D", L.T("RuleDelete"), true, () => { c.Rules.Remove(saved); _drafts.Remove(r.Id); })); head.Children.Add(Tool("\uE70D", L.T("RuleDown"), at < c.Rules.Count - 1, () => (c.Rules[at], c.Rules[at + 1]) = (c.Rules[at + 1], c.Rules[at]))); head.Children.Add(Tool("\uE70E", L.T("RuleUp"), at > 0, () => (c.Rules[at], c.Rules[at - 1]) = (c.Rules[at - 1], c.Rules[at]))); }
            head.Children.Add(into); var zone = Fields.Choice(L.T("RuleZone"), Targets.Select(z => (z.Id, z.Title)).ToList(), r.Zone, v => Edit(() => r.Zone = v)); zone.HorizontalAlignment = HorizontalAlignment.Left; zone.TabIndex = 0; /* avant « Supprimer », que l'alignement à droite place en premier */ head.Children.Add(zone);
            also.Click += (_, _) => { var kept = _s.Reach(r).Kept; _s.Modify(L.T("DoRule"), () => { foreach (var z in c.Zones) z.Items.RemoveAll(k => kept.Contains(k, StringComparer.OrdinalIgnoreCase)); }, mass: true); Count(); };
            var foot = new DockPanel(); DockPanel.SetDock(also, Dock.Right); foot.Children.Add(also); foot.Children.Add(reach);
            var body = new StackPanel(); body.Children.Add(head); body.Children.Add(Fields.Filter(r.If, true, Edit)); body.Children.Add(foot); body.Children.Add(pending); var card = Card(body); card.Tag = r.Id; RuleRows.Children.Add(card); Count();
        }
    }

    // ---- Contextes ----

    void AddContextClick(object s, RoutedEventArgs e) { _s.Modify(L.T("DoContext"), () => _s.Config.Contexts.Add(new() { Title = L.T("CtxNew", _s.Config.Contexts.Count + 1) })); ListContexts(); }
    void ListContexts()
    {
        ContextRows.Children.Clear(); var c = _s.Config; AddContext.IsEnabled = c.Zones.Count > 0; var now = _s.Sense(); var desks = VirtualDesktops.All();
        string Desk(Guid id) => desks.FindIndex(d => d.Id == id) is >= 0 and var n ? desks[n].Name ?? L.T("CtxDesk", n + 1) : L.T("CtxDeskGone");
        NowText.Text = L.T("CtxNow", now.App.Length > 0 ? now.App : L.T("CtxNoApp"), now.Screens.Count);
        if (c.Contexts.Count == 0) ContextRows.Children.Add(Hinted(L.T("NoContext")));
        foreach (var x in c.Contexts)
        {
            var status = Hinted(""); void Status() => status.Text = L.T(x.IsEmpty ? "CtxEmpty" : !x.On ? "CtxOff" : x.Matches(_s.Sense()) ? "CtxActive" : "CtxIdle"); void Edit(Action a) { _s.Modify(L.T("DoContext"), a); Status(); }
            var on = new CheckBox { Content = L.T("CtxOn"), IsChecked = x.On, VerticalAlignment = VerticalAlignment.Center, Margin = new(0, 0, 16, 0) }; AutomationProperties.SetName(on, $"{L.T("CtxOn")} : {x.Title}"); on.Checked += (_, _) => Edit(() => x.On = true); on.Unchecked += (_, _) => Edit(() => x.On = false);
            var delete = new Button { Content = "\uE74D", Width = 28, Height = 28, ToolTip = L.T("CtxDelete") }; delete.SetResourceReference(StyleProperty, "Glyph"); AutomationProperties.SetName(delete, $"{L.T("CtxDelete")} {x.Title}"); delete.Click += (_, _) => { _s.Modify(L.T("DoContext"), () => _s.Config.Contexts.Remove(x)); ListContexts(); }; DockPanel.SetDock(delete, Dock.Right);
            var head = new DockPanel { Margin = new(0, 0, 0, 12) }; head.Children.Add(delete); DockPanel.SetDock(on, Dock.Right); head.Children.Add(on); var title = Fields.Text(L.T("CtxTitle"), x.Title, "", v => Edit(() => x.Title = v)); title.Margin = new(0, 0, 16, 0); title.TabIndex = 0; head.Children.Add(title);
            var when = new WrapPanel(); void When(string name, FrameworkElement field) => when.Children.Add(Fields.Labelled(name, field));
            When(L.T("CtxApp"), Fields.Text(L.T("CtxApp"), x.App, L.T("CtxAppHint"), v => Edit(() => x.App = v)));
            When(L.T("CtxOpen"), Fields.Choice(L.T("CtxOpen"), FrontApp.Open().Select(a => (a, a)).Prepend(("", L.T("CtxPick"))).ToList(), "", v => { if (v.Length == 0) return; Edit(() => x.App = x.App.Length == 0 ? v : $"{x.App}, {v}"); ListContexts(); }));
            When(L.T("CtxDesktop"), Fields.Choice(L.T("CtxDesktop"), desks.Select(d => d.Id).Append(x.Desktop).Where(d => d != default).Distinct().Select(d => (d, Desk(d))).Prepend((default, L.T("AnyDate"))).ToList(), x.Desktop, v => Edit(() => x.Desktop = v)));
            When(L.T("CtxScreen"), Fields.Choice(L.T("CtxScreen"), new[] { "", Context.OneScreen, Context.ManyScreens }.Concat(now.Screens).Append(x.Screen).Distinct().Select(v => (v, Screen(v))).ToList(), x.Screen, v => Edit(() => x.Screen = v)));
            var then = new WrapPanel(); foreach (var z in c.Zones) then.Children.Add(Fields.Labelled(z.Title, Fields.Choice<Act?>(z.Title, new (Act?, string)[] { (null, L.T("ActNone")), (Act.Show, L.T("ActShow")), (Act.Hide, L.T("ActHide")), (Act.Roll, L.T("ActRoll")) }.Where(a => !z.IsInbox || a.Item1 is null or Act.Roll).ToList(), x.Zones.TryGetValue(z.Id, out var act) ? act : null, v => Edit(() => { if (v is { } a) x.Zones[z.Id] = a; else x.Zones.Remove(z.Id); }))));
            var body = new StackPanel(); body.Children.Add(head); body.Children.Add(Hinted(L.T("CtxWhen"))); body.Children.Add(when); body.Children.Add(Hinted(L.T("CtxThen"))); body.Children.Add(then); body.Children.Add(status); when.Margin = then.Margin = new(0, 8, 0, 4); ContextRows.Children.Add(Card(body)); Status();
        }
        static string Screen(string v) => v switch { "" => L.T("AnyDate"), Context.OneScreen => L.T("CtxOneScreen"), Context.ManyScreens => L.T("CtxManyScreens"), _ => L.T("CtxThisScreen", v.Split('#') is { Length: > 1 } p ? p[1] : v) }; // « \\?\DISPLAY#DEL40F5#… » : le modèle de l'écran
    }

    // ---- Dispositions ----

    bool _again;
    void ListPast() { SnapshotName.Text = L.T("SnapshotManual", DateTime.Now); var all = _s.Store.Snapshots().Take(100).Select(p => new Past(p, _s)).ToList(); Film.ItemsSource = all; Film.Visibility = all.Count > 0 ? Visibility.Visible : Visibility.Collapsed; NoPast.Visibility = all.Count > 0 ? Visibility.Collapsed : Visibility.Visible; ShowPast(null, null); }
    void SaveClick(object s, RoutedEventArgs e) { _s.SaveSnapshot(SnapshotName.Text); ListPast(); }
    void ShowPast(object? s, SelectionChangedEventArgs? e)
    {
        var p = Film.SelectedItem as Past; Look.Visibility = p is null ? Visibility.Collapsed : Visibility.Visible; if (p is null) return;
        Big.Source = p.Picture is null ? null : p.Draw(520, 300); LookName.Text = p.Full; RestoreButton.IsEnabled = p.Config != null; AutomationProperties.SetName(RestoreButton, $"{L.T("Restore")} {p.Name}");
        BringButton.Visibility = Visibility.Collapsed; if (p.Config is not { } then) { LookText.Text = L.T("SnapshotBad"); return; }
        var now = _s.Config.Zones; string Names(IEnumerable<Zone> z) => string.Join(", ", z.Select(x => x.Title)); var back = _s.Config.Missing(then); var gone = now.Where(z => then.Zones.All(o => o.Id != z.Id)).ToList();
        BringButton.Visibility = back.Count > 0 && now.Count > 0 ? Visibility.Visible : Visibility.Collapsed; BringButton.Content = back.Count == 1 ? L.T("BringOne") : L.T("BringMany", back.Count); AutomationProperties.SetName(BringButton, $"{BringButton.Content} : {Names(back)}");
        int moved = then.Zones.Count(z => now.Find(o => o.Id == z.Id) is { } o && (o.MonitorId, o.Corner, o.Dx, o.Dy, o.W, o.H, o.Collapsed) != (z.MonitorId, z.Corner, z.Dx, z.Dy, z.W, z.H, z.Collapsed));
        LookText.Text = string.Join(" ", new[] { L.T("PastCount", then.Zones.Count, then.Zones.Sum(z => z.Items.Count)), back.Count > 0 ? L.T("PastBack", Names(back)) : "", gone.Count > 0 ? L.T("PastGone", Names(gone)) : "", moved > 0 ? L.T("PastMoved", moved) : "", back.Count + gone.Count + moved == 0 ? L.T("PastSame") : "" }.Where(t => t.Length > 0));
    }
    /// <summary>Un clic montre l'aperçu. Un second sur la même carte restaure.</summary>
    void FilmDown(object s, MouseButtonEventArgs e) => _again = Film.SelectedItem != null && Under(e) == Film.SelectedItem;
    void FilmUp(object s, MouseButtonEventArgs e) { if (_again && Under(e) == Film.SelectedItem) Restore(); _again = false; }
    static object? Under(MouseButtonEventArgs e) => (e.OriginalSource as FrameworkElement)?.DataContext as Past;
    void FilmWheel(object s, MouseWheelEventArgs e) { e.Handled = true; var v = (ScrollViewer)VisualTreeHelper.GetChild(Film, 0); v.ScrollToHorizontalOffset(v.HorizontalOffset - e.Delta); }
    void FilmKey(object s, KeyEventArgs e) { if (e.Key == Key.Enter && Film.SelectedItem != null) { e.Handled = true; Restore(); } }
    void RestoreClick(object s, RoutedEventArgs e) => Restore();
    void BringClick(object s, RoutedEventArgs e) { if (Film.SelectedItem is Past { Config: not null } p) _s.Bring(p.Snapshot); }
    void Restore() { if (Film.SelectedItem is Past { Config: not null } p) _s.Restore(p.Snapshot); } // la page se relit ensuite, comme après toute configuration remplacée

    // ---- Ménage ----

    CancellationTokenSource? _scan; readonly List<(CheckBox Box, Item Item)> _picks = [];
    async void Scan()
    {
        _scan?.Cancel(); var stop = _scan = new(); _picks.Clear(); CleanRows.Children.Clear(); CleanRows.Children.Add(Hinted(L.T("CleanScan"))); Picked(); List<Finding> found;
        try
        {
            await Task.Delay(600, stop.Token); // le temps que le bureau soit relu après une suppression ou une annulation
            var items = _s.DesktopItems; found = await Task.Run(() => Cleanup.Scan(items.Where(i => i.Virtual || Path.Exists(i.Key)).ToList(), DateTime.Now, TimeSpan.FromSeconds(5), stop.Token), stop.Token);
        }
        catch (OperationCanceledException) { return; }
        if (stop.IsCancellationRequested) return;
        CleanRows.Children.Clear(); if (found.Count == 0) CleanRows.Children.Add(Hinted(L.T("CleanNone")));
        foreach (var g in found.GroupBy(f => f.Flaw).OrderBy(g => g.Key switch { Flaw.Broken => 0, Flaw.Unreachable => 1, _ => 2 }).ThenBy(g => g.Key))
        {
            var (title, hint, line) = g.Key switch { Flaw.Broken => ("CleanBroken", "CleanBrokenHint", "CleanBrokenLine"), Flaw.Unreachable => ("CleanLost", "CleanLostHint", "CleanLostLine"), Flaw.Twin => ("CleanTwin", "CleanTwinHint", "CleanTwinLine"), _ => ("CleanOld", "CleanOldHint", "CleanOldLine") };
            var name = new TextBlock { Text = $"{L.T(title, Cleanup.Days)} ({g.Count()})", VerticalAlignment = VerticalAlignment.Center }; name.SetResourceReference(TextBlock.ForegroundProperty, "TextBrush"); name.SetResourceReference(TextBlock.FontFamilyProperty, "Font.TextSemibold"); var boxes = new List<CheckBox>();
            var all = new Button { Content = L.T("CleanAll") }; AutomationProperties.SetName(all, $"{L.T("CleanAll")} : {L.T(title, Cleanup.Days)}"); all.Click += (_, _) => { bool on = boxes.Exists(b => b.IsChecked != true); boxes.ForEach(b => b.IsChecked = on); }; DockPanel.SetDock(all, Dock.Right);
            var head = new DockPanel(); head.Children.Add(all); head.Children.Add(name); var body = new StackPanel(); body.Children.Add(head); var about = Hinted(L.T(hint, Cleanup.Days)); about.Margin = new(0, 2, 0, 8); body.Children.Add(about);
            foreach (var f in g)
            {
                var text = new StackPanel(); var file = new TextBlock { Text = f.Item.Name, TextTrimming = TextTrimming.CharacterEllipsis }; file.SetResourceReference(TextBlock.ForegroundProperty, "TextBrush"); text.Children.Add(file); var why = Hinted(L.T(line, f.Flaw == Flaw.Old ? f.Item.Modified : f.Detail)); text.Children.Add(why);
                var box = new CheckBox { Content = text, Margin = new(0, 4, 0, 4) }; AutomationProperties.SetName(box, $"{f.Item.Name}, {why.Text}"); box.Checked += (_, _) => Picked(); box.Unchecked += (_, _) => Picked(); boxes.Add(box); _picks.Add((box, f.Item)); body.Children.Add(box);
            }
            CleanRows.Children.Add(Card(body));
        }
    }
    void Picked() { int n = _picks.Count(p => p.Box.IsChecked == true); CleanButton.IsEnabled = n > 0; CleanButton.Content = n > 0 ? L.T("CleanGo", n) : L.T("DoRecycle"); }
    async void CleanClick(object s, RoutedEventArgs e) { CleanButton.IsEnabled = false; await _s.Recycle(_picks.Where(p => p.Box.IsChecked == true).Select(p => p.Item.Key).ToList(), new WindowInteropHelper(this).Handle); Scan(); }
}
