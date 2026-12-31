using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Enclave.Core;
using Enclave.Shell;
using Monitor = Enclave.Core.Monitor;
namespace Enclave.UI;

/// <summary>Une zone à l'écran.</summary>
sealed partial class ZoneWindow : Window
{
    readonly Session _s; readonly DispatcherTimer _pointer; Zone _z = new(); Placement _p; Monitor _m = null!; BitmapSource? _wall; System.Collections.ObjectModel.ObservableCollection<ItemVm> _items = []; List<ItemVm> _all = []; int _limit; (Guid, string?, string) _shown; List<Zone> _tabs = []; Feed? _feed;
    /// <summary>Au-delà, une zone montre le nombre des autres et un lien vers le dossier : dessiner des milliers d'icônes figerait l'interface.</summary>
    const int Max = 300, Batch = 40; public const string BasketGlyph = "\uE7BF";
    Box _now; bool _peek, _busy, _moved; int _grip; Box _start; double _startScale; POINT _from; long _since; Point _press; ItemVm? _pressed, _clicked; int _clickedAt; bool _pressedSelected; Stopwatch? _roll; Box _rollFrom, _rollTo;
    string _filter = "", _head = ""; Config? _headOf; View? _view; bool _tearing; ZoneWindow? _aim; Zone? _hoverTab; long _hoverSince, _ctrlUp; bool _secret, _guarded; Point? _corner; HashSet<ItemVm> _before = []; ItemVm? _over; string? _into;
    /// <summary>Un contexte cache toute la fenêtre.</summary>
    public bool Away { get; set; }
    public IntPtr Handle { get; } public Zone Zone => _z;

    public ZoneWindow(Session s)
    {
        _s = s; InitializeComponent(); Handle = new WindowInteropHelper(this).EnsureHandle(); HwndSource.FromHwnd(Handle).AddHook(Hook);
        Native.SetWindowLongPtr(Handle, Native.EXSTYLE, Native.GetWindowLongPtr(Handle, Native.EXSTYLE) | Native.EX_TOOLWINDOW);
        int round = 2; Native.DwmSetWindowAttribute(Handle, 33, ref round, 4); // coins arrondis de Windows 11
        _pointer = new() { Interval = TimeSpan.FromMilliseconds(80) }; _pointer.Tick += (_, _) => Pointer();
        MouseMove += (_, _) => Watch(); DpiChanged += (_, _) => { if (_grip == 0) _s.DisplaySoon(); }; // WPF applique la taille suggérée par Windows, la disposition la corrige ensuite
        AddHandler(LostKeyboardFocusEvent, new KeyboardFocusChangedEventHandler((_, e) => { if (e.OriginalSource is TextBox { DataContext: ItemVm vm } t && vm.Editing) Commit(vm, t.Text); }), true);
        // Le corps de la zone garde la souris, pas la liste : sinon celle-ci sélectionne les voisins survolés et un glisser rapide emporte le mauvais fichier.
        List.AddHandler(MouseLeftButtonDownEvent, new MouseButtonEventHandler((_, _) => { if (_pressed != null) Mouse.Capture(Body); }), true);
        List.ItemsSource = _items; List.AddHandler(ScrollViewer.ScrollChangedEvent, new ScrollChangedEventHandler((_, e) => { if (_items.Count == _limit && _limit < Max && e.ExtentHeight - e.VerticalOffset < 2 * e.ViewportHeight) { _limit += Batch; Fill(); } }));
        PreviewKeyDown += Shortcuts; Roll.Opacity = 0; TitleText.LayoutUpdated += (_, _) => CenterTitle();
        PreviewTextInput += (_, e) => { if (e.OriginalSource is TextBox || e.Text.Length == 0 || char.IsControl(e.Text[0]) || char.IsWhiteSpace(e.Text[0]) || _all.Count == 0) return; e.Handled = true; StartFilter(e.Text); }; // taper dans une zone filtre son contenu
        Deactivated += (_, _) => { if (!_busy) EndFilter(); }; MouseDown += (_, e) => { if (e.ChangedButton == MouseButton.XButton1) { e.Handled = true; Up(); } };
    }

    bool Collapsed => (_z.Collapsed || _p.ForcedCollapsed) && !_peek;
    public Box VisibleBox => Layout.Visible(_z, _p.Box, _m.Scale, _z.Collapsed || _p.ForcedCollapsed);
    public Box HeaderBox => _now with { H = Layout.TitleHeight * _m.Scale };
    List<ItemVm> Selected => List.SelectedItems.Cast<ItemVm>().OrderBy(_items.IndexOf).ToList();

    public void Update(Zone z, List<Zone> tabs, Placement p, Monitor m, BitmapSource? wall)
    {
        Protect(tabs.Exists(t => t.Private)); // avant de montrer quoi que ce soit
        bool same = ReferenceEquals(z, _z) || z.Id == _z.Id || tabs.Any(t => t.Id == _z.Id); if (z.Id != _z.Id && _filter.Length > 0) EndFilter(); _z = z; _tabs = tabs; _p = p; _m = m; _wall = wall;
        Title = z.Title; TitleText.Text = z.Title; System.Windows.Automation.AutomationProperties.SetName(this, z.Title);
        var inbox = z.IsInbox ? Visibility.Visible : Visibility.Collapsed; InboxGlyph.Visibility = InboxBar.Visibility = Pill.Visibility = inbox; LockGlyph.Visibility = z.Locked ? Visibility.Visible : Visibility.Collapsed;
        bool rolled = z.Collapsed || p.ForcedCollapsed; Roll.Content = Application.Current.Resources.MergedDictionaries[0][rolled ? "Glyph.ChevronDown" : "Glyph.ChevronUp"]; Roll.ToolTip = L.T(rolled ? "ZoneUnroll" : "ZoneRoll"); System.Windows.Automation.AutomationProperties.SetName(Roll, (string)Roll.ToolTip); if (rolled) Roll.Opacity = 1;
        if (!rolled) _peek = false;
        Dress(); Head(); Body.Height = Math.Max(0, p.Box.H / m.Scale - Layout.TitleHeight);
        if (_grip == 0) Go(same && IsVisible && _now.W > 0);
    }
    /// <summary>Une infobulle est une autre fenêtre : visible dans les captures d'une zone discrète, et posée sur la carte ouverte. L'événement ne remonte pas, d'où l'écoute sur toute la classe.</summary>
    static ZoneWindow()
    {
        EventManager.RegisterClassHandler(typeof(ToolTip), System.Windows.Controls.ToolTip.OpenedEvent, new RoutedEventHandler((s, _) => _tip = (ToolTip)s));
        EventManager.RegisterClassHandler(typeof(FrameworkElement), ToolTipService.ToolTipOpeningEvent, new ToolTipEventHandler((s, e) => { if (GetWindow((DependencyObject)s) is ZoneWindow w && (((w._busy || Fresh) && s is not MenuItem) || Note.Shown || (w._secret && s != w.PrivateGlyph))) e.Handled = true; }));
    }
    static ToolTip? _tip;
    /// <summary>Lancement tout récent. Ouvrir une fenêtre fige alors parfois l'interface de 200 à 900 ms, le temps que Windows réponde : pas d'infobulle, le pointeur était là par hasard.</summary>
    static bool Fresh => Environment.TickCount64 - Born < 5000;
    static readonly long Born = Environment.TickCount64;
    /// <summary>Un seul onglet discret rend toute la fenêtre discrète : la barre d'onglets montre les noms.</summary>
    void Protect(bool on)
    {
        if (on == _secret) return;
        if (on) _tip?.IsOpen = false; // ouverte avant, elle resterait dans les captures
        _secret = on; if (on) _guarded = Native.Guard(Handle, true); else { var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(300) }; t.Tick += (_, _) => { t.Stop(); if (!_secret) Native.Guard(Handle, false); }; t.Start(); } // attendre que l'ancien contenu ait quitté l'écran
        PrivateGlyph.Visibility = Dashes.Visibility = on ? Visibility.Visible : Visibility.Collapsed; if (!on) return;
        PrivateGlyph.Text = _guarded ? (string)FindResource("Glyph.PrivateZone") : "\uE7BA"; PrivateGlyph.SetResourceReference(TextBlock.ForegroundProperty, _guarded ? "ZoneMutedBrush" : "WarningBrush"); var hint = L.T(_guarded ? "PrivateHint" : "PrivateFailed"); PrivateGlyph.ToolTip = hint; System.Windows.Automation.AutomationProperties.SetName(PrivateGlyph, hint);
    }
    public void Say(string text, Point at, bool offer, params (string, Action)[] actions) => new Note(text, at, _m, _secret, offer, actions).Show();
    public void SetItems(List<ItemVm> items, Feed? feed)
    {
        _all = items; _feed = feed;
        if (Fresh && _items.Count == 0 && items.Count > 0) Dispatcher.BeginInvoke(DispatcherPriority.Background, Fill); else Fill(); // au lancement, une zone après l'autre : toutes ensemble, elles figent l'interface 200 à 370 ms
    }
    /// <summary>Montre ce qui correspond au filtre, dans la limite de <see cref="Max"/>. Les cellules, coûteuses, sont créées par tranches de <see cref="Batch"/> quand le défilement s'en approche.</summary>
    void Fill()
    {
        if ((_z.Id, _s.PathOf(_z), _filter) is var now && now != _shown) { _shown = now; _limit = Batch; }
        var found = _filter.Length == 0 ? _all : _all.Where(i => Search.Match(i.Name, _filter)).ToList(); int more = found.Count - Max; var items = found.Take(_limit).ToList();
        Count.Text = _all.Count.ToString(); Pill.Visibility = _z.IsInbox && _all.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        Info.Visibility = _z.Query is null ? Visibility.Collapsed : Visibility.Visible; if (_z.Query is { } q) Info.Text = q.If.Days > 0 ? L.T("SmartInfo", q.If.Days, _all.Count) : $"{_all.Count}";
        Take.Visibility = _z.Basket != null && _all.Count > 0 ? Visibility.Visible : Visibility.Collapsed; if (_z.Basket is { } b) { Take.Content = L.T("BasketTake", _all.Count); int lost = _feed is { Read: true } ? b.Count - _all.Count : 0; if (lost > 0) { Info.Visibility = Visibility.Visible; Info.Text = L.T("BasketLost", lost); } }
        More.Visibility = more > 0 ? Visibility.Visible : Visibility.Collapsed; if (more > 0) More.Content = L.T(_z.IsFeed ? "MoreOpen" : "More", more);
        Hint.Visibility = items.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        Hint.Text = L.T(_filter.Length > 0 && _all.Count > 0 ? "NoMatch" : _feed is { Read: false } ? "Reading" : _feed is { Missing: true } ? "FolderMissing" : _z.IsInbox ? "InboxEmpty" : _z.Query != null ? "SmartEmpty" : _z.Basket != null ? "BasketHint" : _z.Folder != null ? "FolderEmpty" : "Empty");
        if (_filter.Length > 0) foreach (var i in items) i.Match = _filter;
        if (items.Take(_items.Count).SequenceEqual(_items)) { foreach (var i in items.Skip(_items.Count)) _items.Add(i); return; }
        var keep = Selected; bool focus = List.IsKeyboardFocusWithin; List.ItemsSource = _items = new(items); foreach (var i in keep.Where(items.Contains)) List.SelectedItems.Add(i);
        if (focus) List.Focus();
    }

    // ---- Apparence ----

    /// <param name="live">Opacité montrée sans être enregistrée, pendant que le curseur bouge.</param>
    void Dress(double? live = null)
    {
        bool plain = SystemParameters.HighContrast, dark = ((Color)FindResource("WindowColor")).R < 128;
        Color? tint = !plain && _z.Tint != null && TryFindResource($"ZoneTint.{(dark ? "Dark" : "Light")}.{_z.Tint}") is Color t ? t : null; var paint = tint is { } c ? new SolidColorBrush(c) : null;
        Wash.Fill = TintBar.Fill = paint; Wash.Visibility = TintBar.Visibility = paint is null ? Visibility.Collapsed : Visibility.Visible;
        if ((live ?? _z.Opacity) is { } o && !plain) { var s = (Color)FindResource("ZoneBodyScrimColor"); s.A = (byte)(Math.Clamp(o, 0.62, 1) * 255); Scrim.Fill = new SolidColorBrush(s); } else Scrim.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, "ZoneBodyScrimBrush");
        if (_z.TintIcons && !plain) { Resources["IconTintBrush"] = new SolidColorBrush(tint ?? (Color)FindResource("AccentColor")) { Opacity = 0.55 }; Resources["IconTintShown"] = Visibility.Visible; } else { Resources.Remove("IconTintBrush"); Resources.Remove("IconTintShown"); }
        Columns.Visibility = _z.View == View.Details ? Visibility.Visible : Visibility.Collapsed;
        foreach (Button b in Columns.Children) b.FontWeight = _z.Order.ToString() == (string)b.Tag ? FontWeights.SemiBold : FontWeights.Normal;
        if (_view == _z.View) return;
        _view = _z.View; List.ItemsPanel = (ItemsPanelTemplate)FindResource($"Panel.{_view}"); List.ItemContainerStyle = (Style)FindResource($"Cell.{_view}"); List.ItemTemplate = (DataTemplate)FindResource($"Content.{_view}");
    }
    void SortClick(object s, RoutedEventArgs e) => SortBy(Enum.Parse<Sort>((string)((Button)s).Tag));
    void SortBy(Sort by) => _s.Modify(L.T("DoLook", _z.Title), () => _z.Sort = by);
    void MoreClick(object s, RoutedEventArgs e) { if ((_s.PathOf(_z) ?? _z.Query?.Folder) is { } dir) Files.Open(dir); else StartFilter(""); }

    // ---- Barre de titre : onglets, fil d'Ariane ----

    void Head()
    {
        var path = _s.PathOf(_z); bool deep = path != _z.Folder, tabbed = _tabs.Count > 1; int inbox = _tabs.Find(t => t.IsInbox) is { } i ? _s.CountOf(i) : 0;
        var head = string.Join("|", _tabs.Select(t => $"{t.Id}{t.Title}{t.Tint}{t == _z}")) + path + inbox + _z.Tint + FindResource("WindowColor"); if (head == _head && _headOf == _s.Config) return; // une annulation remplace toutes les zones : les onglets garderaient les anciennes
        _head = head; _headOf = _s.Config; Back.Visibility = deep ? Visibility.Visible : Visibility.Collapsed; TitleText.Visibility = tabbed || deep ? Visibility.Collapsed : Visibility.Visible;
        KindGlyph.Visibility = _z.IsFeed && !deep ? Visibility.Visible : Visibility.Collapsed; KindGlyph.Text = _z.Basket != null ? BasketGlyph : (string)FindResource(_z.Query != null ? "Glyph.SmartZone" : "Glyph.FolderZone"); TitleText.ToolTip = path ?? _z.Query?.Folder;
        Crumbs.Children.Clear(); Crumbs.Visibility = deep && !tabbed ? Visibility.Visible : Visibility.Collapsed; TabBar.Children.Clear(); TabBar.ColumnDefinitions.Clear(); TabBar.Visibility = tabbed ? Visibility.Visible : Visibility.Collapsed;
        if (tabbed)
            foreach (var t in _tabs)
            {
                bool on = t == _z; var b = new Button { Content = on && deep ? Path.GetFileName(path) : t.IsInbox && inbox > 0 ? $"{t.Title} · {inbox}" : t.Title, Tag = t, Style = (Style)FindResource("Tab"), ToolTip = on && deep ? path : t.Title };
                System.Windows.Automation.AutomationProperties.SetName(b, t.Title); b.BorderBrush = Brushes.Transparent; if (on) { b.SetResourceReference(ForegroundProperty, "ZoneAccentTextBrush"); if (TintBar.Fill is { } f) b.BorderBrush = f; else b.SetResourceReference(BorderBrushProperty, "ZoneActiveBorderBrush"); }
                b.Click += (_, _) => { _s.Show(t); List.Focus(); if (Collapsed) Peek(true); }; b.PreviewMouseLeftButtonDown += (_, _) => _from = Native.Cursor(); b.PreviewMouseMove += (_, e) => Tear(b, t, e); b.PreviewMouseLeftButtonUp += (_, e) => { if (_tearing) { e.Handled = true; EndTear(b, t, true); } }; b.LostMouseCapture += (_, _) => { if (_tearing) EndTear(b, t, false); };
                TabBar.ColumnDefinitions.Add(new() { MaxWidth = 150 }); Grid.SetColumn(b, TabBar.ColumnDefinitions.Count - 1); TabBar.Children.Add(b);
            }
        else if (deep)
        {
            var parts = Path.GetRelativePath(_z.Folder!, path!).Split('\\'); var up = Path.GetDirectoryName(path!)!;
            Crumb(_z.Title, _z.Folder!, false); if (parts.Length > 2) Crumb("…", Path.GetDirectoryName(up)!, false); if (parts.Length > 1) Crumb(parts[^2], up, false); Crumb(parts[^1], path!, true);
        }
        void Crumb(string text, string to, bool last)
        {
            if (Crumbs.Children.Count > 0) { var sep = new TextBlock { Text = "›", VerticalAlignment = VerticalAlignment.Center }; sep.SetResourceReference(TextBlock.ForegroundProperty, "ZoneMutedBrush"); Crumbs.Children.Add(sep); }
            var b = new Button { Content = text, Style = (Style)FindResource("Crumb"), ToolTip = to }; System.Windows.Automation.AutomationProperties.SetName(b, text); if (last) b.SetResourceReference(ForegroundProperty, "TextBrush"); b.Click += (_, _) => { _s.Go(_z, to); List.Focus(); }; Crumbs.Children.Add(b);
        }
    }
    /// <summary>Centre le titre sur la zone, et non sur la place que lui laissent les icônes de la barre, tant qu'il ne les touche pas.</summary>
    void CenterTitle()
    {
        double x = 0;
        if (TitleText.TextAlignment == TextAlignment.Center && TitleText.IsVisible) { double room = TitleArea.ActualWidth, slack = Math.Max(0, (room - TitleText.DesiredSize.Width) / 2); x = Math.Round(Math.Clamp((Header.ActualWidth - room) / 2 - TitleArea.TranslatePoint(default, Header).X, -slack, slack) * _m.Scale) / _m.Scale; }
        if (x != TitleShift.X) TitleShift.X = x;
    }
    void BackClick(object s, RoutedEventArgs e) { Up(); List.Focus(); }
    /// <summary>Dossier parent, sans sortir de celui de la zone.</summary>
    void Up() { if (_s.PathOf(_z) is { } p && p != _z.Folder) { EndFilter(); _s.Go(_z, Path.GetDirectoryName(p)!); } }
    void HeaderMenu(object s, MouseButtonEventArgs e)
    {
        for (var d = e.OriginalSource as DependencyObject; d != null && d != Header; d = VisualTreeHelper.GetParent(d)) if (d is Button { Tag: Zone t }) _s.Show(t);
        e.Handled = true; ZoneMenu(PlacementOf(Native.Cursor()));
    }
    void NextTab(int step) { if (_tabs.Count > 1) { _s.Show(_tabs[(_tabs.IndexOf(_z) + step + _tabs.Count) % _tabs.Count]); List.Focus(); } }

    void SlideTab(int step) { int i = _tabs.IndexOf(_z) + step; if (i >= 0 && i < _tabs.Count) _s.Order(_z, step < 0 ? _tabs[i] : _tabs.ElementAtOrDefault(i + 1)); }

    // Un onglet tiré hors de la barre devient une zone ; lâché sur une autre barre, il la rejoint ; tiré dans sa barre, il change de rang.
    void Tear(Button b, Zone t, MouseEventArgs e)
    {
        var c = Native.Cursor(); if (!_tearing && (e.LeftButton != MouseButtonState.Pressed || !b.IsMouseCaptured || (Math.Abs(c.X - _from.X) < 8 * _m.Scale && Math.Abs(c.Y - _from.Y) < 8 * _m.Scale))) return;
        _tearing = true; Aim(_s.HeaderAt(c, this)); bool home = HeaderBox.Contains(c.X, c.Y); _s.Ghost(home || _aim != null ? null : TornBox(c)); if (!home || _aim != null) return;
        // Dans sa barre, l'onglet change de rang. On déplace les colonnes sans recréer la barre : l'onglet tenu perdrait la souris.
        int to = Math.Clamp((int)(TabBar.PointFromScreen(new(c.X, c.Y)).X / Math.Max(1, TabBar.ColumnDefinitions[0].ActualWidth)), 0, _tabs.Count - 1); var row = TabRow(); row.Remove(b); row.Insert(to, b); for (int i = 0; i < row.Count; i++) Grid.SetColumn(row[i], i);
    }
    List<Button> TabRow() => TabBar.Children.Cast<Button>().OrderBy(Grid.GetColumn).ToList();
    Box TornBox(POINT c) { var m = _s.MonitorOf(new(c.X, c.Y, 1, 1)); return new(c.X - 60 * m.Scale, c.Y - 16 * m.Scale, Math.Round(_z.W * m.Scale), Math.Round(_z.H * m.Scale)); }
    void EndTear(Button b, Zone t, bool keep)
    {
        var into = _aim; var c = Native.Cursor(); _tearing = false; Aim(null); _s.Ghost(null); b.ReleaseMouseCapture(); if (!keep) { _head = ""; Head(); return; }
        if (into is null && HeaderBox.Contains(c.X, c.Y)) { _s.Order(t, TabRow().ElementAtOrDefault(Grid.GetColumn(b) + 1)?.Tag as Zone); return; }
        if (into is null) { var box = TornBox(c); _s.Split(t, box); } else _s.Modify(L.T("DoMerge", t.Title, into.Zone.Title), () => { _s.Config.Split(t); _s.Config.Merge(t, into.Zone); });
    }
    /// <summary>Signale la zone que l'on s'apprête à rejoindre, et la passe devant pour qu'elle se voie.</summary>
    void Aim(ZoneWindow? at)
    {
        if (at == _aim) return;
        if (_aim != null) _aim.DropMark.Visibility = Visibility.Collapsed; _aim = at; if (at != null) { at.DropMark.Visibility = Visibility.Visible; at.Front(); } else Front();
    }

    // ---- Filtre à la frappe ----

    void StartFilter(string text) { FilterBar.Visibility = Visibility.Visible; FilterText.Text = text; FilterText.CaretIndex = text.Length; FilterText.Focus(); }
    void FilterChanged(object s, TextChangedEventArgs e)
    {
        foreach (var i in _all) i.Match = ""; _filter = FilterText.Text.Trim(); Fill(); if (_filter.Length > 0 && _items.Count > 0) { List.UnselectAll(); List.SelectedIndex = 0; } // Entrée ouvre le premier
    }
    void EndFilter() { if (FilterBar.Visibility != Visibility.Visible) return; bool back = FilterText.IsKeyboardFocused; FilterBar.Visibility = Visibility.Collapsed; FilterText.Text = ""; if (back) List.Focus(); }

    // ---- Position ----

    void Go(bool animate)
    {
        var to = Layout.Visible(_z, _p.Box, _m.Scale, Collapsed); if (to == _now && _roll is null) { Paint(); return; }
        bool roll = animate && Theme.Animations && to.X == _now.X && to.W == _now.W && to.H != _now.H;
        if (!roll) { Stop(); Set(to); return; }
        _rollFrom = _now; _rollTo = to; if (_roll is null) CompositionTarget.Rendering += Step; _roll = Stopwatch.StartNew();
    }
    void Step(object? s, EventArgs e)
    {
        double t = Math.Min(1, _roll!.Elapsed.TotalMilliseconds / 140), k = 1 - (1 - t) * (1 - t);
        if (t >= 1) { Stop(); Set(_rollTo); return; }
        double Mid(double a, double b) => Math.Round(a + (b - a) * k); double y = Mid(_rollFrom.Y, _rollTo.Y); Set(new(_rollTo.X, y, _rollTo.W, Mid(_rollFrom.Bottom, _rollTo.Bottom) - y));
    }
    void Stop() { if (_roll != null) { CompositionTarget.Rendering -= Step; _roll = null; } }
    void Set(Box b) { _now = b; Paint(); Native.SetWindowPos(Handle, 0, (int)b.X, (int)b.Y, (int)b.W, (int)b.H, Native.NOZORDER | Native.NOACTIVATE); }
    void Paint() => Wall.Fill = SystemParameters.HighContrast ? SystemColors.WindowBrush : Wallpaper.Slice(_wall, _m, _now, (Color)FindResource("WindowColor"));

    // ---- Pointeur : chevron au survol, ouverture temporaire d'une zone enroulée ----

    void Watch() { if (_pointer.IsEnabled) return; Roll.Opacity = 1; _since = Environment.TickCount64; _pointer.Start(); }
    void Pointer()
    {
        if (_corner != null) { Stretch(true); return; }
        var p = Native.Cursor(); bool over = _now.Contains(p.X, p.Y), rolled = _z.Collapsed || _p.ForcedCollapsed; long now = Environment.TickCount64;
        if (over) { if (_peek) _since = now; else if (rolled && _s.Config.Settings.OpenOnHover && now - _since > 200 && Native.GetAsyncKeyState(1) >= 0) Peek(true); return; }
        if (_peek && (_busy || _filter.Length > 0 || now - _since < 350 || Native.GetAsyncKeyState(1) < 0)) return; // menu, renommage ou glisser en cours
        _pointer.Stop(); Roll.Opacity = rolled ? 1 : 0; if (_peek) Peek(false);
    }
    void Peek(bool on)
    {
        if (_peek == on || (on && !_z.Collapsed && !_p.ForcedCollapsed)) return;
        _peek = on; _since = Environment.TickCount64; if (on) { Watch(); Front(); }
        Go(true);
    }
    /// <summary>Passe devant les autres zones, sans quitter le niveau du bureau.</summary>
    void Front()
    {
        if (_s.Raised) Order(Native.TOPMOST); else if (_s.TopZone(this) is var top && top != 0) Order(Native.GetWindow(top, 3)); // GW_HWNDPREV : juste au-dessus de la zone la plus haute
    }
    static bool _ordering;
    void Order(IntPtr after) => Ordered(() => Native.SetWindowPos(Handle, after, 0, 0, 0, 0, Native.ORDER));
    public static void Ordered(Action a) { _ordering = true; try { a(); } finally { _ordering = false; } }

    // ---- Messages de Windows ----

    unsafe IntPtr Hook(IntPtr h, int msg, IntPtr w, IntPtr l, ref bool handled)
    {
        const int posChanging = 0x46, hitTest = 0x84, ncMove = 0xA0, ncDown = 0xA1, ncDouble = 0xA3, ncRight = 0xA5, mouseMove = 0x200, leftUp = 0x202, lost = 0x215;
        switch (msg)
        {
            case posChanging: if (!_ordering) ((WINDOWPOS*)l)->Flags |= Native.NOZORDER; break; // un clic n'amène jamais une zone devant les fenêtres
            case hitTest: if (HitTest((short)(long)l, (short)((long)l >> 16)) is var hit && hit != 1) { handled = true; return hit; } break;
            case ncMove: Watch(); break;
            case ncDown when w == 2 || w is >= 10 and <= 17: handled = true; Grab((int)w); break;
            case ncDouble when w == 2: handled = true; ToggleRoll(); break;
            case ncRight when w == 2: handled = true; ZoneMenu(PlacementOf(Native.Cursor())); break;
            case mouseMove when _grip != 0: handled = true; Drag(); break;
            case leftUp when _grip != 0: handled = true; Drag(); Release(true); break;
            case lost when _grip != 0: Release(false); break; // une autre fenêtre a pris la souris
        }
        return 0;
    }
    int HitTest(int x, int y)
    {
        if (TitleEdit.IsVisible) return 1;
        double s = _m.Scale, e = 6 * s, dx = x - _now.X, dy = y - _now.Y;
        if (!_z.Locked && !_z.Collapsed && !_p.ForcedCollapsed)
        {
            bool l = dx < e, r = dx >= _now.W - e, t = dy < e / 2, b = dy >= _now.H - e;
            if (l || r || t || b) return t ? l ? 13 : r ? 14 : 12 : b ? l ? 16 : r ? 17 : 15 : l ? 10 : 11;
        }
        if (dy >= Layout.TitleHeight * s) return 1;
        for (var d = Header.InputHitTest(new(dx / s, dy / s)) as DependencyObject; d != null && d != Header; d = VisualTreeHelper.GetParent(d)) if (d is Button) return 1;
        return 2; // les boutons du titre restent cliquables, le reste sert de poignée
    }
    void Grab(int hit)
    {
        bool rolled = Collapsed; Activate(); List.Focus(); if (_z.Locked) { if (rolled) Peek(true); return; }
        Stop(); _grip = hit; _moved = false; _start = _now; _startScale = _m.Scale; _from = Native.Cursor(); Native.SetCapture(Handle);
    }
    Box Resized(double dx, double dy) // codes de WM_NCHITTEST : 10 gauche, 11 droite, 12 haut, 13 et 14 ses coins, 15 bas, 16 et 17 ses coins
    {
        double minW = Layout.MinW * _m.Scale, minH = Layout.MinH * _m.Scale, x = _start.X, y = _start.Y, w = _start.W, h = _start.H;
        if (_grip is 10 or 13 or 16) { double n = Math.Max(minW, w - dx); x += w - n; w = n; } else if (_grip is 11 or 14 or 17) w = Math.Max(minW, w + dx);
        if (_grip is 12 or 13 or 14) { double n = Math.Max(minH, h - dy); y += h - n; h = n; } else if (_grip is 15 or 16 or 17) h = Math.Max(minH, h + dy);
        return new(x, y, w, h);
    }
    void Drag()
    {
        var c = Native.Cursor(); double dx = c.X - _from.X, dy = c.Y - _from.Y;
        if (!_moved && Math.Abs(dx) < SystemParameters.MinimumHorizontalDragDistance && Math.Abs(dy) < SystemParameters.MinimumVerticalDragDistance) return; // un clic qui tremble n'est pas un déplacement
        _moved = true; bool move = _grip == 2; var b = move ? _start with { X = _start.X + dx, Y = _start.Y + dy } : Resized(dx, dy);
        var m = _s.MonitorOf(b); if (move) b = b with { W = _start.W * m.Scale / _startScale, H = _start.H * m.Scale / _startScale }; // même taille apparente sur un écran d'une autre échelle
        double reach = 10 * m.Scale, gap = Math.Round(Layout.Gap * m.Scale);
        Aim(move && (Keyboard.Modifiers & ModifierKeys.Alt) == 0 ? _s.HeaderAt(c, this) : null); // lâcher une zone sur la barre de titre d'une autre les réunit
        if (_aim is null && _s.Config.Settings.Snap && (Keyboard.Modifiers & ModifierKeys.Alt) == 0)
        {
            var others = _s.OtherBoxes(this); if (move) b = Layout.SnapMove(b, others, m.Work, gap, reach); else if (_grip is 11 or 15 or 17) b = Layout.SnapSize(b, others, m.Work, gap, reach);
        }
        b = new(Math.Round(b.X), Math.Round(b.Y), Math.Round(b.W), Math.Round(b.H)); if (m.Id != _m.Id) _wall = _s.Wall(m.Id);
        _m = m; if (!move) Body.Height = Math.Max(0, b.H / m.Scale - Layout.TitleHeight); Set(b);
    }
    void Release(bool keep)
    {
        bool click = !_moved && keep; _grip = 0; Native.ReleaseCapture(); var b = _now; var into = keep ? _aim : null; Aim(null); if (into != null) { _s.Merge(_z, into.Zone); return; }
        if (click && Collapsed) { Peek(true); return; }
        if (!keep || b == _start) { Set(_start); _s.Refresh(); return; }
        bool rolled = Collapsed, resized = b.W != _start.W || b.H != _start.H; var open = rolled ? _p.Box with { X = b.X, Y = _z.Corner is Corner.BottomLeft or Corner.BottomRight ? b.Bottom - _p.Box.H : b.Y } : b; var m = _s.MonitorOf(b);
        _s.Modify(L.T(resized ? "DoSize" : "DoMove", _z.Title), () => { Layout.Remember(_z, open, m); _s.Config.Share(_z); });
    }

    // ---- Actions de zone ----

    Point PlacementOf(POINT p) => new(p.X, p.Y);
    void RollClick(object s, RoutedEventArgs e) => ToggleRoll();
    void ToggleRoll()
    {
        if (_p.ForcedCollapsed && !_z.Collapsed) { Peek(!_peek); return; } // enroulée par un contexte ou faute de place : l'ouvrir un moment, sans rien enregistrer
        bool rolled = _z.Collapsed; _peek = false; _s.Modify(L.T(rolled ? "DoUnroll" : "DoRoll", _z.Title), () => { _z.Collapsed = !rolled; _s.Config.Share(_z); });
        if (!rolled) { _pointer.Stop(); _since = Environment.TickCount64 + 700; } // ne pas rouvrir aussitôt sous le pointeur
    }
    static MenuItem Item(string text, Action a, bool on = true, string key = "", bool check = false) { var i = new MenuItem { Header = text, IsEnabled = on, InputGestureText = key, IsChecked = check }; i.Click += (_, _) => a(); return i; }

    // Panier : tout sortir en un geste, en tirant le bouton ou par son menu.
    IEnumerable<MenuItem> TakeMenu()
    {
        async void To(bool copy) { if (Session.AskFolder(_s.DesktopFolder) is { } dir) await _s.Put(_all.Select(i => i.Key).ToList(), dir, Path.GetFileName(dir) is { Length: > 0 } n ? n : dir, copy, Handle, _z); }
        bool any = _all.Count > 0; return [Item(L.T("BasketCopyTo"), () => To(true), any), Item(L.T("BasketMoveTo"), () => To(false), any), Item(L.T("BasketEmptyAll"), () => _s.Release(null, _z), _z.Basket!.Count > 0)];
    }
    void TakeClick(object s, RoutedEventArgs e) { var m = new ContextMenu { PlacementTarget = Take, Placement = System.Windows.Controls.Primitives.PlacementMode.Top }; foreach (var i in TakeMenu()) m.Items.Add(i); _busy = true; m.Closed += (_, _) => _busy = false; m.IsOpen = true; }
    void TakeDown(object s, MouseButtonEventArgs e) => _press = e.GetPosition(List);
    void TakeMove(object s, MouseEventArgs e)
    {
        var d = e.GetPosition(List) - _press; if (!Take.IsPressed && !Take.IsMouseCaptured || e.LeftButton != MouseButtonState.Pressed || (Math.Abs(d.X) < SystemParameters.MinimumHorizontalDragDistance && Math.Abs(d.Y) < SystemParameters.MinimumVerticalDragDistance)) return;
        Take.ReleaseMouseCapture(); Send(_all);
    }
    /// <summary>Glisser vers une zone, l'Explorateur ou un autre logiciel.</summary>
    void Send(List<ItemVm> items)
    {
        _busy = true; _s.Source = _z;
        try { DragDrop.DoDragDrop(List, Session.Data(items), DragDropEffects.Copy | DragDropEffects.Move | DragDropEffects.Link); if (_z.Basket != null) _s.Leaving(items.Select(i => i.Key), _z); } finally { _busy = false; _s.Source = null; }
    }
    /// <summary>Curseur d'opacité, au pour cent près : à la souris, ou avec les flèches gauche et droite.</summary>
    MenuItem OpacityBar(Action<double> moved)
    {
        var bar = new Slider { Minimum = (double)FindResource("Size.ZoneMinOpacity") * 100, Maximum = 100, TickFrequency = 1, IsSnapToTickEnabled = true, IsMoveToPointEnabled = true, Focusable = false, Width = 128, Value = Math.Round((_z.Opacity ?? ((Color)FindResource("ZoneBodyScrimColor")).A / 255.0) * 100) };
        var text = new TextBlock { Width = 44, TextAlignment = TextAlignment.Right, VerticalAlignment = VerticalAlignment.Center }; var row = new StackPanel { Orientation = Orientation.Horizontal }; row.Children.Add(bar); row.Children.Add(text);
        var i = new MenuItem { Header = row, StaysOpenOnClick = true }; System.Windows.Automation.AutomationProperties.SetName(bar, L.T("MenuOpacity"));
        void Tell() { text.Text = L.T("Percent", bar.Value); System.Windows.Automation.AutomationProperties.SetName(i, $"{L.T("MenuOpacity")} {text.Text}"); }
        Tell(); bar.ValueChanged += (_, _) => { Tell(); moved(bar.Value / 100); };
        i.PreviewKeyDown += (_, e) => { if (e.Key is Key.Left or Key.Right) { e.Handled = true; bar.Value += e.Key == Key.Left ? -1 : 1; } };
        return i;
    }
    void ZoneMenu(Point px)
    {
        MenuItem Sub(string text, IEnumerable<MenuItem> items) { var i = new MenuItem { Header = text }; foreach (var x in items) i.Items.Add(x); i.IsEnabled = i.Items.Count > 0; return i; }
        void Look(Action a) => _s.Modify(L.T("DoLook", _z.Title), a);
        var m = new ContextMenu { PlacementTarget = this, Placement = System.Windows.Controls.Primitives.PlacementMode.AbsolutePoint, HorizontalOffset = px.X / _m.Scale, VerticalOffset = px.Y / _m.Scale };
        m.Items.Add(Item(L.T("ZoneRename"), EditTitle)); m.Items.Add(Item(L.T(_z.Collapsed ? "ZoneUnroll" : "ZoneRoll"), ToggleRoll));
        m.Items.Add(Item(L.T(_z.Locked ? "ZoneUnlock" : "ZoneLock"), () => { bool on = !_z.Locked; _s.Modify(L.T(on ? "DoLock" : "DoUnlock", _z.Title), () => { _z.Locked = on; _s.Config.Share(_z); }); }));
        var hide = Item(L.T("ZonePrivate"), () => { bool on = !_z.Private; _s.Modify(L.T("DoPrivate", _z.Title), () => _z.Private = on); if (on) Say(L.T(_guarded ? "PrivateHint" : "PrivateFailed"), px, false); }, check: _z.Private); hide.ToolTip = L.T("PrivateHint"); m.Items.Add(hide);
        m.Items.Add(new Separator());
        m.Items.Add(Sub(L.T("MenuView"), new[] { (View.Icons, "ViewIcons"), (View.List, "ViewList"), (View.Details, "ViewDetails") }.Select(v => Item(L.T(v.Item2), () => Look(() => _z.View = v.Item1), check: _z.View == v.Item1))));
        m.Items.Add(Sub(L.T("MenuSort"), new[] { (Sort.Auto, "ByHand"), (Sort.Name, "ByName"), (Sort.Date, "ByDate"), (Sort.Size, "BySize") }.Where(o => o.Item1 != Sort.Auto || !_z.IsFeed || _z.Basket != null).Select(o => Item(L.T(o.Item2), () => SortBy(o.Item1), check: _z.Order == o.Item1))));
        var tints = new[] { (null, "TintNone"), ("Graphite", "TintGraphite"), ("Indigo", "TintIndigo"), ("Teal", "TintTeal"), ("SlateBlue", "TintSlateBlue"), ("Emerald", "TintEmerald"), ("Amber", "TintAmber"), ("Plum", "TintPlum"), ("Terracotta", "TintTerracotta") }.Select(t =>
        {
            var i = Item(L.T(t.Item2), () => Look(() => _z.Tint = t.Item1), check: _z.Tint == t.Item1); if (TryFindResource($"ZoneTint.{(((Color)FindResource("WindowColor")).R < 128 ? "Dark" : "Light")}.{t.Item1}") is Color c) i.Icon = new System.Windows.Shapes.Rectangle { Width = 12, Height = 12, RadiusX = 3, RadiusY = 3, Fill = new SolidColorBrush(c) }; return i;
        });
        m.Items.Add(Sub(L.T("MenuTint"), tints.Append(Item(L.T("TintIcons"), () => Look(() => _z.TintIcons = !_z.TintIcons), check: _z.TintIcons))));
        double? free = null; // posée par le curseur, enregistrée à la fermeture du menu : un seul Ctrl+Z pour tout le réglage
        var opacity = Sub(L.T("MenuOpacity"), new double?[] { null, 0.62, 0.75, 0.9, 1 }.Select(o => Item(o is { } v ? L.T("Percent", v * 100) : L.T("OpacityAuto"), () => { free = null; Dress(); Look(() => _z.Opacity = o); }, check: _z.Opacity == o)));
        opacity.Items.Add(OpacityBar(v => { free = v; Dress(v); foreach (MenuItem i in opacity.Items) i.IsChecked = false; }));
        m.Items.Add(opacity); m.Closed += (_, _) => { if (free is { } v) Look(() => _z.Opacity = v); };
        m.Items.Add(new Separator());
        m.Items.Add(Sub(L.T("MenuMerge"), _s.Config.Fronts().Where(z => !_tabs.Contains(z)).Select(z => Item(z.Title, () => _s.Merge(_z, z)))));
        if (_tabs.Count > 1) m.Items.Add(Item(L.T("MenuSplit"), () => _s.Split(_z, null)));
        if (_z.Folder != null) { m.Items.Add(Item(L.T("MenuExplore"), () => Files.Open(_s.PathOf(_z)!))); m.Items.Add(Item(L.T("MenuFolder"), () => { if (Session.AskFolder(_z.Folder) is { } d) _s.Modify(L.T("DoFolder", _z.Title), () => _z.Folder = d); })); }
        else if (_z.Basket != null) foreach (var i in TakeMenu()) m.Items.Add(i);
        else if (_z.Query != null) m.Items.Add(Item(L.T("MenuQuery"), () => _s.EditQuery(_z)));
        else m.Items.Add(Item(L.T("MenuRule"), () => _s.OpenRules(_z)));
        m.Items.Add(new Separator());
        bool files = false; try { files = Clipboard.ContainsFileDropList(); } catch (COMException) { }
        if (_z.Query is null) m.Items.Add(Item(L.T("ZonePaste"), async () => await _s.Paste(_z, Handle), files, "Ctrl+V"));
        m.Items.Add(Item(_s.NextUndo is { } u ? L.T("MenuUndo", u) : L.T("MenuUndoNone"), _s.Undo, _s.NextUndo != null, "Ctrl+Z"));
        var del = Item(L.T("ZoneDelete"), () => _s.Modify(L.T("DoDeleteZone", _z.Title), () => _s.Config.Remove(_z), mass: true), !_z.IsInbox); del.ToolTip = L.T(_z.IsInbox ? "InboxDeleteHint" : _z.IsFeed ? "FeedDeleteHint" : "ZoneDeleteHint"); ToolTipService.SetShowOnDisabled(del, true); m.Items.Add(del);
        m.Items.Add(Item(L.T("MenuSettings"), _s.OpenSettings));
        _busy = true; m.Closed += (_, _) => _busy = TitleEdit.IsVisible; Activate(); m.IsOpen = true;
    }
    public void EditTitle()
    {
        _busy = true; if (_z.Collapsed) Peek(true); TitleEdit.Text = _z.Title; TitleText.Opacity = Crumbs.Opacity = TabBar.Opacity = 0; TitleEdit.Visibility = Visibility.Visible; Activate(); Native.SetForegroundWindow(Handle);
        Dispatcher.BeginInvoke(DispatcherPriority.Input, () => { TitleEdit.Focus(); TitleEdit.SelectAll(); });
    }
    void TitleKey(object s, KeyEventArgs e) { if (e.Key is Key.Enter or Key.Escape) { e.Handled = true; EndTitle(e.Key == Key.Enter); List.Focus(); } }
    void TitleLost(object s, KeyboardFocusChangedEventArgs e) => EndTitle(true);
    void EndTitle(bool keep)
    {
        if (!TitleEdit.IsVisible) return;
        _busy = false; TitleEdit.Visibility = Visibility.Collapsed; TitleText.Opacity = Crumbs.Opacity = TabBar.Opacity = 1; var name = TitleEdit.Text.Trim();
        if (keep && name.Length > 0 && name != _z.Title) _s.Modify(L.T("DoRenameZone", _z.Title), () => _z.Title = name);
    }

    // ---- Éléments : clavier, souris, menu ----

    async void Shortcuts(object s, KeyEventArgs e)
    {
        if (_grip != 0) { e.Handled = true; if (e.Key == Key.Escape) Release(false); return; }
        if (e.OriginalSource is TextBox { DataContext: ItemVm vm } edit)
        {
            if (e.Key == Key.Enter) { e.Handled = true; Commit(vm, edit.Text); List.Focus(); } else if (e.Key == Key.Escape) { e.Handled = true; vm.Editing = _busy = false; List.Focus(); }
            return;
        }
        if (e.OriginalSource == FilterText)
        {
            if (e.Key == Key.Enter) { e.Handled = true; if (List.SelectedItems.Count > 0) { var chosen = Selected; EndFilter(); _s.Open(chosen, _z); } }
            else if (e.Key == Key.Escape || (e.Key == Key.Back && FilterText.Text.Length == 0)) { e.Handled = true; EndFilter(); }
            else if (e.Key is Key.Down && _items.Count > 0) { e.Handled = true; ((UIElement?)List.ItemContainerGenerator.ContainerFromIndex(Math.Max(0, List.SelectedIndex)) ?? List).Focus(); }
            return;
        }
        if (e.OriginalSource is TextBox) return;
        if (e.Key == Key.Escape) { if (_corner != null) { e.Handled = true; List.UnselectAll(); foreach (var i in _before) List.SelectedItems.Add(i); Let(); } else if (FilterBar.IsVisible) { e.Handled = true; EndFilter(); } else if (_tearing) { e.Handled = true; Mouse.Capture(null); } else if (_s.Peeking) { e.Handled = true; _s.EndPeek(true); } return; }
        if ((e.Key == Key.Back && Keyboard.Modifiers == 0) || (Keyboard.Modifiers == ModifierKeys.Alt && e.SystemKey is Key.Left or Key.Up)) { e.Handled = true; Up(); return; }
        if (e.Key == Key.Tab && (Keyboard.Modifiers & ModifierKeys.Control) != 0) { e.Handled = true; NextTab((Keyboard.Modifiers & ModifierKeys.Shift) != 0 ? -1 : 1); return; }
        if (e.Key is Key.PageUp or Key.PageDown && Keyboard.Modifiers == (ModifierKeys.Control | ModifierKeys.Shift)) { e.Handled = true; SlideTab(e.Key == Key.PageUp ? -1 : 1); return; } // comme dans un navigateur
        if (_limit < Max && (e.Key == Key.End || (e.Key == Key.A && Keyboard.Modifiers == ModifierKeys.Control))) { _limit = Max; Fill(); List.UpdateLayout(); }
        if (Keyboard.Modifiers != ModifierKeys.Control) return;
        switch (e.Key)
        {
            case Key.Z: e.Handled = true; _s.Undo(); break;
            case Key.C or Key.X when List.SelectedItems.Count > 0: e.Handled = true; _s.Copy(Selected, e.Key == Key.X); if (e.Key == Key.X && _z.Basket != null) _s.Leaving(Selected.Select(i => i.Key), _z); break;
            case Key.F: e.Handled = true; StartFilter(""); break;
            case Key.V: e.Handled = true; await _s.Paste(_z, Handle); break;
        }
    }
    async void ListKey(object s, KeyEventArgs e)
    {
        if (e.OriginalSource is TextBox || List.SelectedItems.Count == 0) return;
        switch (e.Key)
        {
            case Key.Enter: e.Handled = true; _s.Open(Selected, _z); break;
            case Key.F2: e.Handled = true; EditItem((ItemVm)List.SelectedItem); break;
            case Key.Delete when _z.Basket != null: e.Handled = true; _s.Release(Selected.Select(i => i.Key).ToList(), _z); break;
            case Key.Delete: e.Handled = true; await _s.Recycle(Selected.Select(i => i.Key), Handle); break;
        }
    }
    void EditItem(ItemVm vm) { if (vm.Item.Virtual || !vm.Item.CanRename) return; _busy = true; Activate(); vm.Editing = true; }
    async void Commit(ItemVm vm, string text) { if (!vm.Editing) return; vm.Editing = _busy = false; await _s.RenameItem(vm, text, Handle); }

    /// <summary>Posé sur le champ de renommage : prend le clavier à l'ouverture et sélectionne le nom sans son extension.</summary>
    public static readonly DependencyProperty IsItemEditorProperty = DependencyProperty.RegisterAttached("IsItemEditor", typeof(bool), typeof(ZoneWindow), new(false, (d, _) => ((TextBox)d).Loaded += (o, _) => // le champ n'existe que pendant un renommage
    {
        var t = (TextBox)o;
        t.Dispatcher.BeginInvoke(DispatcherPriority.Input, () => { t.Text = ((ItemVm)t.DataContext).Name; t.Focus(); t.Select(0, ((ItemVm)t.DataContext).Item.Folder ? t.Text.Length : Path.GetFileNameWithoutExtension(t.Text).Length); });
    }));
    public static void SetIsItemEditor(DependencyObject d, bool v) => d.SetValue(IsItemEditorProperty, v);
    public static bool GetIsItemEditor(DependencyObject d) => (bool)d.GetValue(IsItemEditorProperty);

    static T? Around<T>(object? source) where T : class { for (var d = source as DependencyObject; d != null; d = d is Visual ? VisualTreeHelper.GetParent(d) : LogicalTreeHelper.GetParent(d)) if (d is T t) return t; return null; }
    static ItemVm? Under(object? source) => Around<ListBoxItem>(source)?.DataContext as ItemVm;
    static bool InText(object source) => Around<TextBox>(source) != null;
    void PressItem(object s, MouseButtonEventArgs e)
    {
        Let(); if (InText(e.OriginalSource)) return;
        if (Under(e.OriginalSource) is not { } vm) 
        {
            if (Around<System.Windows.Controls.Primitives.ScrollBar>(e.OriginalSource) != null) return;
            if (Keyboard.Modifiers == 0) List.UnselectAll();
            List.Focus(); _before = [.. Selected]; _press = e.GetPosition(List); _corner = _press + new Vector(0, Scroller.VerticalOffset); Body.CaptureMouse(); return;
        }
        // WPF compte 1, 2, 3 puis repart à 1 : ouvrir vite deux dossiers imbriqués, l'un sous l'autre, manquerait le second.
        bool twice = _clicked == vm && e.Timestamp - _clickedAt < Native.GetDoubleClickTime(); _clicked = twice ? null : vm; _clickedAt = e.Timestamp;
        if (twice) { e.Handled = true; _s.Open([vm], _z); return; }
        _press = e.GetPosition(List); _pressed = vm; _pressedSelected = List.SelectedItems.Contains(vm) && (Keyboard.Modifiers == ModifierKeys.Control || (Keyboard.Modifiers == 0 && List.SelectedItems.Count > 1));
        if (_pressedSelected) { e.Handled = true; Activate(); Body.CaptureMouse(); } // garde la sélection tant qu'on ne sait pas si c'est un glisser : Ctrl la copie, ou retire cet élément au relâchement
    }
    void ReleaseItem(object s, MouseButtonEventArgs e) { if (_pressedSelected && _pressed is { } vm) { if (Keyboard.Modifiers == ModifierKeys.Control) List.SelectedItems.Remove(vm); else { List.UnselectAll(); List.SelectedItem = vm; } } Let(); }
    void Let() { _pressed = null; _pressedSelected = false; _corner = null; Frame.Visibility = Visibility.Collapsed; if (Body.IsMouseCaptured) Body.ReleaseMouseCapture(); }
    ScrollViewer Scroller => (ScrollViewer)VisualTreeHelper.GetChild(List, 0);
    /// <summary>Sélection au rectangle, depuis un endroit vide. Le coin de départ suit le contenu qui défile.</summary>
    /// <param name="scroll">Fait défiler si la souris a dépassé un bord.</param>
    void Stretch(bool scroll)
    {
        if (_corner is not { } from) return;
        if (Mouse.LeftButton != MouseButtonState.Pressed) { Let(); return; }
        var to = Mouse.GetPosition(List); if (!Frame.IsVisible && Math.Abs(to.X - _press.X) < SystemParameters.MinimumHorizontalDragDistance && Math.Abs(to.Y - _press.Y) < SystemParameters.MinimumVerticalDragDistance) return;
        double past = to.Y - Math.Clamp(to.Y, 0, List.ActualHeight); if (scroll && past != 0) { Scroller.ScrollToVerticalOffset(Scroller.VerticalOffset + Math.Clamp(past, -60, 60)); List.UpdateLayout(); }
        from.Y -= Scroller.VerticalOffset; var box = new Rect(from, new Point(Math.Clamp(to.X, 0, List.ActualWidth), Math.Clamp(to.Y, 0, List.ActualHeight)));
        Frame.Visibility = Visibility.Visible; Frame.Width = box.Width; Frame.Height = box.Height; Canvas.SetLeft(Frame, box.X); Canvas.SetTop(Frame, box.Y);
        bool ctrl = (Keyboard.Modifiers & ModifierKeys.Control) != 0, shift = (Keyboard.Modifiers & ModifierKeys.Shift) != 0;
        foreach (var i in _items)
            if (List.ItemContainerGenerator.ContainerFromItem(i) is ListBoxItem c) // une ligne sortie de l'écran n'a plus de cellule : elle garde son état
            {
                var r = c.TransformToAncestor(List).TransformBounds(new Rect(c.RenderSize)); r.Inflate(-3, -3); bool was = _before.Contains(i), on = box.IntersectsWith(r) ^ (ctrl && was) || (shift && was); if (c.IsSelected != on) c.IsSelected = on;
            }
    }
    void DragItems(object s, MouseEventArgs e)
    {
        if (_corner != null) { Stretch(false); return; }
        if (_pressed is null || e.LeftButton != MouseButtonState.Pressed || List.SelectedItems.Count == 0) return;
        var d = e.GetPosition(List) - _press; if (Math.Abs(d.X) < SystemParameters.MinimumHorizontalDragDistance && Math.Abs(d.Y) < SystemParameters.MinimumVerticalDragDistance) return;
        var items = Selected; Let(); Send(items);
    }
    async void ListMenu(object s, ContextMenuEventArgs e)
    {
        if (InText(e.OriginalSource)) return;
        e.Handled = true; var vm = Under(e.OriginalSource); bool mouse = e.CursorLeft >= 0; if (!mouse) vm ??= List.SelectedItem as ItemVm;
        if (vm is null) { ZoneMenu(mouse ? PlacementOf(Native.Cursor()) : List.PointToScreen(new(20, 20))); return; }
        if (!List.SelectedItems.Contains(vm)) { List.UnselectAll(); List.SelectedItem = vm; }
        var at = mouse ? PlacementOf(Native.Cursor()) : ((FrameworkElement)List.ItemContainerGenerator.ContainerFromItem(vm)).PointToScreen(new(44, 44)); var chosen = Selected;
        _busy = true; string verb; try { verb = await _s.ItemMenu(chosen, at, _z.Basket != null); } finally { _busy = false; }
        if (verb == "why") { var (text, rule) = _s.Why(vm.Item, _z); Say(text, at, false, rule is null ? [] : [(L.T("WhySee"), () => _s.ShowRule(rule))]); }
        else if (verb == "zone") _s.ShowFolder(vm.Key); else if (verb == "out") _s.Release(chosen.Select(i => i.Key).ToList(), _z); else if (verb == "rename") EditItem(vm); else if (verb == "delete") await _s.Recycle(chosen.Select(i => i.Key), Handle);
    }

    // ---- Glisser-déposer entrant ----

    (string[] Keys, bool Own, bool Copy)? Incoming(DragEventArgs e)
    {
        bool ctrl = (e.KeyStates & DragDropKeyStates.ControlKey) != 0, shift = (e.KeyStates & DragDropKeyStates.ShiftKey) != 0; long now = Environment.TickCount64;
        if (ctrl) _ctrlUp = long.MaxValue; else if (_ctrlUp == long.MaxValue) _ctrlUp = now;
        ctrl |= now - _ctrlUp < 100; // si l'interface était occupée au lâcher, Windows ne lit Ctrl qu'ensuite, déjà relevé : la copie annoncée deviendrait un déplacement
        if (_z.Query != null) return null; // une recherche ne reçoit rien
        if (_z.Basket != null) return (e.AllowedEffects & DragDropEffects.Link) != 0 && e.Data.GetData(DataFormats.FileDrop) is string[] { Length: > 0 } refs ? (refs, false, false) : null; // sans lien permis, le fichier est temporaire : sorti d'une archive, par exemple
        if (_into is null && _z.Folder is null && !ctrl && e.Data.GetData(Session.KeysFormat) is string[] own && own.All(_s.OnDesktop)) return (own, true, false);
        if (e.Data.GetData(DataFormats.FileDrop) is not string[] { Length: > 0 } files) return null;
        if (_into == Session.Bin) return (e.AllowedEffects & DragDropEffects.Move) != 0 ? (files, false, false) : null;
        bool move = (e.AllowedEffects & DragDropEffects.Move) != 0 && (shift || (!ctrl && files.All(f => Session.SameVolume(f, _into ?? _s.PathOf(_z) ?? _s.DesktopFolder)))); // comme l'Explorateur : déplacer sur le même disque, copier ailleurs
        return (files, false, !move);
    }
    /// <summary>Repère le dossier ou la Corbeille sous un glisser. Dans une zone classique, les bords de la cellule servent encore à ranger à côté.</summary>
    void HoverItem(DragEventArgs? e)
    {
        var cell = e is null || _z.Query != null || _z.Basket != null ? null : Around<ListBoxItem>(List.InputHitTest(e.GetPosition(List)));
        if (cell != null && !_z.IsFeed) { var p = e!.GetPosition(cell); double at = _z.View == View.Icons ? p.X / cell.ActualWidth : p.Y / cell.ActualHeight; if (at is < 0.2 or > 0.8) cell = null; }
        var vm = cell?.DataContext as ItemVm; if (vm == _over) return;
        if (_over != null) _over.Over = false; _over = vm; _into = vm != null && e!.Data.GetData(DataFormats.FileDrop) is string[] files && !files.Contains(vm.Key, StringComparer.OrdinalIgnoreCase) ? Session.Inside(vm.Item) : null; if (_into != null) vm!.Over = true;
    }
    protected override void OnDragOver(DragEventArgs e)
    {
        base.OnDragOver(e); e.Handled = true; HoverTab(e); HoverItem(e); if (Incoming(e) is not { } i) { e.Effects = DragDropEffects.None; return; }
        e.Effects = _z.Basket != null ? DragDropEffects.Link : i.Copy ? DragDropEffects.Copy : DragDropEffects.Move; DropMark.Visibility = _into is null ? Visibility.Visible : Visibility.Collapsed; if (Collapsed) Peek(true); Watch();
    }
    /// <summary>Rester sur un onglet pendant un glisser l'ouvre.</summary>
    void HoverTab(DragEventArgs e)
    {
        Zone? at = null; for (var d = Header.InputHitTest(e.GetPosition(Header)) as DependencyObject; d is Visual && at is null; d = VisualTreeHelper.GetParent(d)) if (d is Button { Tag: Zone t }) at = t;
        long now = Environment.TickCount64; if (at != _hoverTab) { _hoverTab = at; _hoverSince = now; } else if (at != null && at != _z && now - _hoverSince > 400) _s.Show(at);
    }
    protected override void OnDragLeave(DragEventArgs e) { base.OnDragLeave(e); DropMark.Visibility = Visibility.Collapsed; HoverItem(null); }
    protected override void OnDrop(DragEventArgs e)
    {
        base.OnDrop(e); e.Handled = true; DropMark.Visibility = Visibility.Collapsed; HoverItem(e); var (into, name, todo) = (_into, _over?.Name, Incoming(e)); HoverItem(null); _ctrlUp = 0; if (todo is not { } i) { e.Effects = DragDropEffects.None; return; }
        int at = IndexAt(e.GetPosition(List)); var from = _s.Source; e.Effects = _z.Basket != null ? DragDropEffects.Link : i.Copy ? DragDropEffects.Copy : DragDropEffects.None; // « Move » demanderait à la source d'effacer le fichier qu'Enclave déplace déjà
        Dispatcher.BeginInvoke(async () => { if (into != null) await _s.Put(i.Keys, into, name!, i.Copy, Handle, from); else if (i.Own) _s.Assign(i.Keys, _z, at, from); else await _s.Bring(i.Keys, _z, at, i.Copy, Handle, from); }); // après la fin du glisser : la source n'attend pas la copie
    }
    /// <summary>Place dans la liste enregistrée, d'après l'élément affiché sous le pointeur.</summary>
    int IndexAt(Point p)
    {
        foreach (var vm in _items)
            if (List.ItemContainerGenerator.ContainerFromItem(vm) is FrameworkElement f && f.TransformToAncestor(List).TransformBounds(new Rect(f.RenderSize)) is var r && (p.Y < r.Top || (_z.View == View.Icons ? p.Y < r.Bottom && p.X < r.Left + r.Width / 2 : p.Y < r.Top + r.Height / 2)))
                return (_z.Basket ?? _z.Items).FindIndex(k => string.Equals(k, vm.Key, StringComparison.OrdinalIgnoreCase)) is >= 0 and var n ? n : int.MaxValue;
        return int.MaxValue;
    }
}
