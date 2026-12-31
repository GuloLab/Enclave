using System.Collections.Specialized;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Enclave.Core;
using Enclave.Shell;
using Microsoft.Win32;
using Monitor = Enclave.Core.Monitor;
namespace Enclave.UI;

/// <summary>Un élément affiché dans une zone. Son icône n'est lue que si elle devient visible.</summary>
/// <param name="far">Vient de n'importe quel dossier : l'infobulle dit lequel.</param>
sealed class ItemVm(Item item, Action<ItemVm> load, bool far = false) : INotifyPropertyChanged
{
    ImageSource? _icon; bool _editing, _dim, _over; string _match = "";
    public Item Item { get; private set; } = item;
    public string Key => Item.Key; public string Name => Item.Name;
    public string Tip => far ? $"{Name}\n{Path.GetDirectoryName(Key)}" : Name;
    public string Modified => Item.Modified == default ? "" : Item.Modified.ToString("g", L.French);
    public string Size => Item.Folder || Item.Virtual ? "" : L.Size(Item.Size);
    public bool Loaded { get; private set; }
    public ImageSource? Icon { get { if (!Loaded) { Loaded = true; load(this); } return _icon; } set { _icon = value; Raise(nameof(Icon)); } }
    public bool Editing { get => _editing; set { _editing = value; Raise(nameof(Editing)); } }
    /// <summary>Texte cherché, surligné dans le nom.</summary>
    public string Match { get => _match; set { if (_match == value) return; _match = value; Raise(nameof(Label)); } }
    public LabelText Label => new(Name, Match);
    public bool Dim { get => _dim; set { if (_dim == value) return; _dim = value; Raise(nameof(Dim)); } }
    /// <summary>Dossier survolé par un glisser, prêt à recevoir.</summary>
    public bool Over { get => _over; set { if (_over == value) return; _over = value; Raise(nameof(Over)); } }
    public void Update(Item i) { if (i == Item) return; Item = i; Raise(""); }
    public event PropertyChangedEventHandler? PropertyChanged;
    void Raise(string n) => PropertyChanged?.Invoke(this, new(n));
}

/// <summary>Contenu vivant d'une zone-dossier ou d'une zone intelligente.</summary>
sealed class Feed(string source, Reader reader) : IDisposable
{
    public string Source => source; public Reader Reader => reader; public Dictionary<string, ItemVm> Items { get; } = new(StringComparer.OrdinalIgnoreCase);
    public bool Read { get; set; } public bool Missing { get; set; }
    public void Dispose() => reader.Dispose();
}

/// <summary>L'application en marche : le modèle, les fenêtres, et toute action qui les change.</summary>
sealed class Session : IDisposable
{
    public const string KeysFormat = "Enclave.Keys", Bin = "::{645FF040-5081-101B-9F08-00AA002F954E}";
    readonly Store _store; readonly bool _realDesktop; readonly Task<History> _past; readonly Reader _reader; readonly IconLoader _icons = new(); readonly MenuClient _menu = new();
    readonly Dictionary<string, ItemVm> _items = new(StringComparer.OrdinalIgnoreCase); List<ZoneWindow> _windows = []; readonly Dictionary<Guid, Feed> _feeds = []; readonly Dictionary<Guid, string> _paths = []; Dictionary<Guid, List<ItemVm>> _content = []; readonly Hotkey _hotkey = new(); readonly FrontApp _front = new(); Situation _now = new("", default, []); SearchBar? _peek; DialogBar? _bar; IntPtr _plain; Backdrop? _veil; IntPtr _before; bool _peekSeen; readonly Anchor _anchor; readonly DesktopMouse _mouse = new(); Draft? _draft;
    readonly DispatcherTimer _save, _display, _dates; readonly Tray _tray; Dictionary<string, BitmapSource> _walls = []; List<Monitor> _monitors; Task _saving = Task.CompletedTask; bool _hidden, _undoing; FirstRun? _first; int _iconPx; SettingsWindow? _settings;

    /// <summary>Créée au premier tracé : 60 à 170 ms de moins au démarrage.</summary>
    Draft Draft => _draft ??= new(this);
    public Config Config { get; private set; }
    public IReadOnlyList<Monitor> Monitors => _monitors;
    public Store Store => _store;
    public bool Hidden => _hidden;
    /// <summary>Zone d'où part le glisser en cours.</summary>
    public Zone? Source { get; set; }
    /// <summary>Lu à côté pendant le démarrage, sans le retarder.</summary>
    History History => _past.Result;
    public string? NextUndo => History.NextLabel;
    string Marker => Path.Combine(_store.Dir, "icones-masquees");

    public Session(Store store, Task<(Config?, DateTime?)> load, string? desktopRoot)
    {
        _store = store; _past = Task.Run(() => new History(store.LoadHistory())); _realDesktop = desktopRoot is null; var (config, restored) = load.GetAwaiter().GetResult(); Config = config ?? new(); Theme.Apply(Config.Settings);
        _monitors = Screens.Read(); _iconPx = IconPx();
        _anchor = new(() => _windows.Select(w => w.Handle)); _tray = new(this);
        _save = new() { Interval = TimeSpan.FromSeconds(0.5) }; _save.Tick += (_, _) => SaveNow();
        _display = new() { Interval = TimeSpan.FromSeconds(0.6) }; _display.Tick += (_, _) => { _display.Stop(); DisplayChanged(); };
        _dates = new(DispatcherPriority.Background) { Interval = TimeSpan.FromMinutes(30) }; _dates.Tick += (_, _) => { foreach (var f in _feeds.Where(f => Config.Zones.Any(z => z.Id == f.Key && z.Query != null))) f.Value.Reader.Refresh(); if (Config.Rules.Any(r => r.If.Days != 0)) Render(); }; _dates.Start(); // « depuis moins de 7 jours » change avec l'heure
        if (File.Exists(Marker) && Config.Zones.Count == 0) ShowNative(true); // arrêt brutal d'une session précédente
        if (Config.Zones.Count > 0) ShowNative(false);
        _reader = new(desktopRoot); _reader.Changed += l => ItemsChanged(l ?? []); _reader.Renamed += ExternalRename; _reader.Touched += k => { if (_items.TryGetValue(k, out var vm) && vm.Loaded) LoadIcon(vm); };
        Render(); LoadWalls(); _reader.Refresh();
        _anchor.Foreground += _ => Dialogs(); _anchor.Foreground += pid => { if (pid == Environment.ProcessId) _peekSeen = true; else if (_peekSeen && pid != _menu.HostId) EndPeek(false); if (Shaped) { var was = Config.Zones.Select(ShapeOf).ToList(); Sense(); if (!Config.Zones.Select(ShapeOf).SequenceEqual(was)) Render(); } }; // l'ancienne application est encore devant pendant l'ouverture
        _hotkey.Pressed += TogglePeek; if (!_hotkey.Set(Config.Settings.Peek)) _tray.Notify(L.T("PeekTaken", L.Keys(Config.Settings.Peek)));
        _anchor.HostChanged += () => { if (Config.Zones.Count > 0) ShowNative(false); _reader.Soon(); };
        _mouse.DoubleClick += () => { if (Config.Zones.Count > 0) SetHidden(!_hidden); }; _mouse.Drawing += b => { if (CanDraw()) Draft.Follow(b); }; _mouse.Drawn += b => _draft?.Propose(b); _mouse.Pressed += () => _draft?.Dismiss();
        SystemEvents.DisplaySettingsChanged += Display; SystemEvents.UserPreferenceChanged += Preference;
        if (restored is { } d) _tray.Notify(L.T("Restored", d));
    }

    // ---- Modèle ----

    /// <summary>Seul chemin pour changer les zones : l'état d'avant va dans l'historique d'annulation, puis tout est redessiné.</summary>
    /// <param name="mass">Action de masse : un instantané est aussi enregistré sur le disque.</param>
    public void Modify(string label, Action action, Outcome? files = null, bool mass = false)
    {
        var before = Store.Write(Config);
        if (mass && Config.Zones.Count > 0) Try(() => _store.SaveSnapshot(Config, L.T("SnapshotAuto", label)));
        action(); if (files is null && Store.Write(Config) == before) return;
        History.Push(new(label, before, files?.Undo, files?.Done)); Changed();
    }
    void Changed() { _save.Stop(); _save.Start(); ShowNativeIfNeeded(); foreach (Window w in Application.Current.Windows) if (w is SettingsWindow or SearchBar or QueryWindow) Protect(w); Render(); }
    /// <summary>Cache des captures une fenêtre qui nomme les zones ou leur contenu, tant qu'une zone discrète existe.</summary>
    public void Protect(Window w) { Native.Guard(new WindowInteropHelper(w).EnsureHandle(), Config.Zones.Exists(z => z.Private)); (w as QueryWindow)?.Retitle(); }
    void ShowNativeIfNeeded() { bool want = Config.Zones.Count == 0; if (want == File.Exists(Marker)) ShowNative(want); }

    public async void Undo()
    {
        if (_undoing || History.Pop() is not { } s) return;
        _undoing = true;
        try
        {
            if (s.UndoFiles != null && !await Task.Run(() => { try { return s.UndoFiles(); } catch (Exception e) when (e is COMException or IOException or UnauthorizedAccessException or ArgumentException) { return false; } })) _tray.Notify(L.T("UndoPartial", s.Label));
            var settings = Config.Settings; Config = Store.Read(s.Before); Config.Settings = settings;
            foreach (var (old, now) in s.Moved ?? []) if (now != null) Config.Rename(now, old);
            Changed(); Reread(); Reloaded?.Invoke();
        }
        finally { _undoing = false; }
    }

    public void SaveNow()
    {
        _save.Stop(); var copy = Store.Read(Store.Write(Config)); var past = History.Kept();
        void Keep(Action a) { try { a(); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { _save.Dispatcher.BeginInvoke(() => _tray.Notify(L.T("SaveFailed", e.Message))); } }
        _saving = _saving.ContinueWith(_ => { Keep(() => _store.SaveHistory(past)); Keep(() => _store.Save(copy)); }, TaskScheduler.Default); // dans cet ordre : une coupure entre les deux laisse au pire une annulation sans effet
    }
    public void SettingsChanged() { SaveNow(); Theme.Apply(Config.Settings); Render(); }
    /// <returns>Faux si le raccourci est refusé ou déjà pris ; l'ancien reste alors en place.</returns>
    public bool SetPeek(Shortcut s) { if (!_hotkey.Set(s)) { _hotkey.Set(Config.Settings.Peek); return false; } Config.Settings.Peek = s; SaveNow(); return true; }
    /// <summary>La configuration a été remplacée : une fenêtre de réglages ouverte doit se relire.</summary>
    public event Action? Reloaded;
    void Try(Action a) { try { a(); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { _tray.Notify(L.T("SaveFailed", e.Message)); } }

    /// <param name="setup">Prépare une zone-dossier ou intelligente ; nul pour une zone classique, dont le nom se tape aussitôt.</param>
    public Zone CreateZone(Box? px, Action<Zone>? setup = null)
    {
        var m = _monitors.FirstOrDefault(x => px is { } p && x.Bounds.Contains(p.X + p.W / 2, p.Y + p.H / 2)) ?? _monitors.First(x => x.Primary);
        var z = new Zone { Title = L.T("NewZone") }; setup?.Invoke(z);
        Modify(L.T("DoCreate"), () =>
        {
            if (Config.Zones.Count == 0) { Config.Zones.AddRange(Starter.Propose([], m, k => L.T(k))); Starter.Arrange(Config.Zones, _items.Count, m); } // « À trier » accompagne la première zone
            if (px is { } p) Layout.Remember(z, p, m);
            else { z.MonitorId = ""; Config.Zones.Add(z); var spot = Layout.Place(Config.Fronts(), _monitors)[z.Id].Box; Config.Zones.Remove(z); Layout.Remember(z, spot, m); }
            Config.Zones.Add(z); Config.Welcomed = true;
        });
        if (_hidden) SetHidden(false);
        if (setup is null) WindowOf(z)?.EditTitle(); return z;
    }
    /// <summary>Demande un dossier, puis crée la zone qui le montre.</summary>
    public void CreateFolderZone(Box? px) { if (AskFolder(DesktopFolder) is { } dir) ShowFolder(dir, px); }
    public void ShowFolder(string dir, Box? px = null) => CreateZone(px, z => { z.Folder = dir; z.Title = Path.GetFileName(dir) is { Length: > 0 } n ? n : dir; });
    public void CreateSmartZone(Box? px)
    {
        Native.SHGetKnownFolderPath(new("374DE290-123F-4565-9164-39C4925E467B"), 0, 0, out var downloads);
        CreateZone(px, z => { z.Title = L.T("SmartTitle"); z.Query = new() { Folder = downloads, If = new() { Days = 7 } }; });
    }
    public void CreateBasket(Box? px) => CreateZone(px, z => { z.Title = L.T("BasketTitle"); z.Basket = []; });
    public static string? AskFolder(string start) { var d = new OpenFolderDialog { Title = L.T("PickFolder"), InitialDirectory = start }; return d.ShowDialog() == true ? d.FolderName : null; }

    public void SaveSnapshot(string name) => Try(() => { _store.SaveSnapshot(Config, name); _tray.Notify(L.T("SnapshotSaved")); });
    public void Restore(Snapshot s)
    {
        Config c; try { c = _store.LoadSnapshot(s); } catch (Exception e) when (e is System.Text.Json.JsonException or IOException) { _tray.Notify(L.T("SnapshotBad")); return; }
        Modify(L.T("DoRestore", s.Name), () => { c.Settings = Config.Settings; Config = c; }, mass: true); Reloaded?.Invoke();
    }
    /// <summary>Remet les zones disparues depuis cette disposition ; les autres ne changent pas.</summary>
    public void Bring(Snapshot s)
    {
        Config c; try { c = _store.LoadSnapshot(s); } catch (Exception e) when (e is System.Text.Json.JsonException or IOException) { _tray.Notify(L.T("SnapshotBad")); return; }
        Modify(L.T("DoBring", string.Join(", ", Config.Missing(c).Select(z => z.Title))), () => Config.Bring(c)); Reloaded?.Invoke();
    }

    // ---- Affichage ----

    void Render()
    {
        if (Shaped) Sense(); var fronts = Config.Fronts(); var layout = Layout.Place(fronts, _monitors); var mine = Config.Zones.Count > 0 ? Config.Distribute(_items.Values.Select(v => v.Item), DateTime.Now) : [];
        foreach (var id in _feeds.Keys.Where(id => Config.Zones.All(z => z.Id != id || !z.IsFeed)).ToList()) { _feeds[id].Dispose(); _feeds.Remove(id); _paths.Remove(id); }
        _content = Config.Zones.ToDictionary(z => z.Id, z => z.IsFeed && FeedOf(z) is var f ? z.Basket is { } b ? Sorting.Apply(b.Where(f.Items.ContainsKey).Select(k => f.Items[k].Item), z.Order).Select(i => f.Items[i.Key]).ToList() : Sorting.Apply(f.Items.Values.Select(v => v.Item), z.Order).Select(i => f.Items[i.Key]).ToList() : mine[z.Id].Select(i => _items[i.Key]).ToList());
        var free = _windows.ToList(); var used = new List<ZoneWindow>(); bool added = false;
        foreach (var z in fronts)
        {
            if (!layout.TryGetValue(z.Id, out var p)) continue;
            var tabs = Config.Tabs(z); var w = free.FirstOrDefault(w => w.Zone.Id == z.Id) ?? free.FirstOrDefault(w => tabs.Any(t => t.Id == w.Zone.Id) && fronts.All(f => f.Id != w.Zone.Id)); bool made = w is null; w ??= new(this); free.Remove(w); used.Add(w); added |= made;
            // Un contexte ne change que ce qu'on voit : la place de toutes les zones est calculée comme s'il n'existait pas.
            var seen = tabs.Where(t => !ShapeOf(t).Away).ToList(); w.Away = seen.Count == 0; var top = w.Away || seen.Contains(z) ? z : seen[0]; if (ShapeOf(top).Rolled) p = p with { ForcedCollapsed = true };
            var m = MonitorOf(p.Box); _windows = [.. used, .. free]; w.Update(top, w.Away ? tabs : seen, p, m, Wall(m.Id)); w.SetItems(_content[top.Id], _feeds.GetValueOrDefault(top.Id));
        }
        foreach (var w in free) w.Close(); _windows = used;
        Reveal(); if (added) _anchor.Settle(); _peek?.Search();
    }
    /// <summary>Montre ou cache chaque fenêtre selon le masquage général et les contextes. Peek montre tout.</summary>
    void Reveal()
    {
        bool shown = false; foreach (var w in _windows) if ((!w.Away && (!_hidden || Peeking)) is var on && on != w.IsVisible) { if (on) { w.Show(); shown = true; } else w.Hide(); }
        if (shown) _anchor.Settle();
    }

    // ---- Contextes ----

    bool Shaped => !Peeking && Config.Contexts.Any(c => c.On);
    (bool Away, bool Rolled) ShapeOf(Zone z) => Shaped ? Config.Shape(z, _now) : default;
    public Situation Sense() => _now = new(_front.Name(), VirtualDesktops.Current(), _monitors.Select(m => m.Id).ToList());

    Feed FeedOf(Zone z)
    {
        var source = z.Basket != null ? "" : z.Query is { } q ? System.Text.Json.JsonSerializer.Serialize(q) : PathOf(z)!;
        if (_feeds.TryGetValue(z.Id, out var old))
        {
            if (z.Basket is { } now && old.Reader.Paths is { } then && !then.SequenceEqual(now)) { old.Reader.Paths = [.. now]; old.Reader.Refresh(); }
            if (old.Source == source) return old; old.Dispose();
        }
        var f = _feeds[z.Id] = new(source, z.Basket is { } paths ? new(null, null, [.. paths], z.Ids) : z.Query is null ? new(source) : new(null, System.Text.Json.JsonSerializer.Deserialize<Query>(source))); // copie : la recherche tourne pendant qu'on la modifie
        f.Reader.Renamed += ExternalRename; f.Reader.Followed += Follow; f.Reader.Touched += k => { if (f.Items.TryGetValue(k, out var vm) && vm.Loaded) LoadIcon(vm); };
        f.Reader.Changed += l => { f.Read = true; f.Missing = l is null; Sync(f.Items, l ?? [], z.Basket != null); if (z.Basket != null) { Leave(z.Id, f); Mark(z.Id, f.Reader.Ids); } Render(); }; f.Reader.Refresh(); return f;
    }
    readonly HashSet<string> _leaving = new(StringComparer.OrdinalIgnoreCase);
    /// <summary>Des fichiers d'un panier partent vers un autre logiciel. S'il les déplace, ils quittent aussi le panier.</summary>
    public async void Leaving(IEnumerable<string> keys, Zone z) { _leaving.UnionWith(keys); foreach (var wait in new[] { 300, 2000 }) { await Task.Delay(wait); if (_feeds.TryGetValue(z.Id, out var f)) f.Reader.Refresh(); } }
    void Leave(Guid basket, Feed f)
    {
        if (_leaving.Count == 0 || Config.Zones.Find(z => z.Id == basket)?.Basket is not { } l) return;
        var gone = l.Where(k => _leaving.Contains(k) && !f.Items.ContainsKey(k)).ToList(); if (gone.Count == 0) return;
        Config.Release(gone); _leaving.ExceptWith(gone); _save.Stop(); _save.Start();
    }
    readonly HashSet<string> _moving = new(StringComparer.OrdinalIgnoreCase);
    /// <summary>Des fichiers de panier ont changé de nom ou de dossier hors d'Enclave : le panier les suit, sauf s'ils viennent justement d'en sortir.</summary>
    void Follow(IReadOnlyList<(string Old, string New)> moved)
    {
        foreach (var (old, now) in moved)
        {
            bool renamed = string.Equals(Path.GetDirectoryName(old), Path.GetDirectoryName(now), StringComparison.OrdinalIgnoreCase); if (_moving.Contains(old) || (_leaving.Contains(old) && !renamed)) continue;
            _leaving.Remove(old); if (Config.Rename(old, now, true)) { _save.Stop(); _save.Start(); }
        }
    }
    /// <summary>Garde l'identifiant des fichiers du panier, pour les suivre aussi quand Enclave est fermé.</summary>
    void Mark(Guid basket, IReadOnlyDictionary<string, string> known)
    {
        if (Config.Zones.Find(z => z.Id == basket) is not { Basket: { } l } z) return;
        var ids = l.Distinct(StringComparer.OrdinalIgnoreCase).Where(known.ContainsKey).ToDictionary(k => k, k => known[k]); if (ids.Count == (z.Ids?.Count ?? 0) && ids.All(i => z.Ids!.GetValueOrDefault(i.Key) == i.Value)) return;
        z.Ids = ids; _save.Stop(); _save.Start();
    }
    /// <summary>Dossier affiché par une zone-dossier : le sien, ou le sous-dossier ouvert.</summary>
    public string? PathOf(Zone z) => z.Folder is null ? null : _paths.TryGetValue(z.Id, out var p) && p.StartsWith(z.Folder.TrimEnd('\\') + "\\", StringComparison.OrdinalIgnoreCase) ? p : z.Folder;
    public void Go(Zone z, string path) { _paths[z.Id] = path; Render(); }
    ZoneWindow? WindowOf(Zone z) => _windows.FirstOrDefault(w => w.Zone.Id == z.Id);
    public IReadOnlyList<ItemVm> Content(Zone z) => _content.GetValueOrDefault(z.Id) ?? [];
    public int CountOf(Zone z) => Content(z).Count;
    /// <summary>Change d'onglet. C'est une façon de regarder, pas une modification : rien à annuler.</summary>
    public void Show(Zone z) { if (Config.Fronts().Contains(z)) return; Config.Show(z); _save.Stop(); _save.Start(); Render(); }
    /// <summary>Fenêtre dont la barre de titre est sous le pointeur.</summary>
    public ZoneWindow? HeaderAt(POINT p, ZoneWindow except) => _windows.FirstOrDefault(w => w != except && w.IsVisible && w.HeaderBox.Contains(p.X, p.Y));
    public void Merge(Zone from, Zone into) => Modify(L.T("DoMerge", from.Title, into.Title), () => Config.Merge(from, into));
    public void Order(Zone z, Zone? before) => Modify(L.T("DoOrder", z.Title), () => Config.Order(z, before));
    /// <summary>Sort un onglet de sa fenêtre, à l'endroit donné ou à la première place libre.</summary>
    public void Split(Zone z, Box? px)
    {
        Modify(L.T("DoSplit", z.Title), () =>
        {
            Config.Split(z); if (px is { } b) { Layout.Remember(z, b, MonitorOf(b)); return; }
            var home = z.MonitorId; z.MonitorId = ""; var spot = Layout.Place(Config.Fronts(), _monitors)[z.Id].Box; z.MonitorId = home; Layout.Remember(z, spot, MonitorOf(spot));
        });
    }
    /// <summary>Contour de la zone qu'un onglet tiré va former.</summary>
    public void Ghost(Box? b) { if (b is { } x) Draft.Follow(x); else _draft?.Dismiss(); }

    // ---- Peek : les zones devant les applications, avec une recherche ----

    public bool Peeking => _anchor.Peeking;
    public void TogglePeek()
    {
        if (Peeking) { EndPeek(true); return; }
        if (_bar is { } b && Native.GetForegroundWindow() == b.Dialog) { b.Take(); return; }
        if (Config.Zones.Count == 0) return;
        bool shaped = Shaped; _before = Native.GetForegroundWindow();
        if (!SystemParameters.HighContrast) _veil = new(((Color)Application.Current.Resources["PeekBackdropColor"]).ScA);
        _peekSeen = false; _anchor.Peeking = true; if (shaped) Render(); else Reveal(); var c = Native.Cursor(); var p = _peek = new(this, MonitorOf(new(c.X, c.Y, 1, 1))); p.Show(); Native.SetForegroundWindow(p.Handle); p.Activate();
    }
    public void EndPeek(bool back)
    {
        if (_peek is not { } p) return;
        _peek = null; Find(""); _anchor.Peeking = false; if (Shaped) Render(); else Reveal();
        if (back && _before != 0) Native.SetForegroundWindow(_before); p.Close(); _veil?.Dispose(); _veil = null;
    }
    public bool IsVeil(IntPtr h) => _veil is { } v && v.Handle == h;
    /// <summary>Cherche dans toutes les zones, onglets cachés compris. Ce qui ne correspond pas s'estompe.</summary>
    public List<(ItemVm Item, Zone Zone)> Find(string text)
    {
        text = text.Trim(); var all = Config.Zones.SelectMany(z => Content(z).Select(i => (Item: i, Zone: z))).ToList();
        foreach (var (i, _) in all) { bool hit = text.Length == 0 || Core.Search.Match(i.Name, text); i.Match = hit ? text : ""; i.Dim = !hit; }
        return text.Length == 0 ? [] : all.Where(x => !x.Item.Dim).OrderBy(x => Core.Search.Rank(x.Item.Name, text)).ThenBy(x => x.Item.Name, Sorting.Natural).DistinctBy(x => x.Item.Key).Take(8).ToList();
    }

    // ---- Boîtes Ouvrir et Enregistrer des autres logiciels ----

    /// <summary>Colle la barre à la boîte de fichiers qui est devant, ou la retire.</summary>
    async void Dialogs(int tries = 15)
    {
        var f = Native.GetForegroundWindow(); if (_bar is { } b && (f == b.Handle || (f == b.Dialog && Config.Settings.Dialogs))) return;
        _bar?.Close(); _bar = null; if (f == _plain || !Config.Settings.Dialogs || Native.Class(f) != "#32770") return;
        var places = Config.Zones.Where(z => _feeds.GetValueOrDefault(z.Id) is { Read: true, Missing: false }).Select(z => (z.Title, Path: PathOf(z) ?? z.Query?.Folder, Smart: z.Query != null, z.Private)).Where(p => p.Path != null).DistinctBy(p => p.Path!.TrimEnd('\\'), StringComparer.OrdinalIgnoreCase).ToList(); if (places.Count == 0) return;
        if (!FileBox.Is(f)) { if (tries == 0) _plain = f; else { await Task.Delay(100); Dialogs(tries - 1); } return; } // une boîte s'affiche avant d'être complète ; après 1,5 s, c'est un message ordinaire
        _bar = new(this, f, places.Select(p => (p.Title, p.Path!, p.Smart)).ToList(), places.Exists(p => p.Private)); _bar.Show();
    }

    // ---- Écrans ----

    public Monitor MonitorOf(Box b) => _monitors.MaxBy(m => Math.Max(0, Math.Min(b.Right, m.Bounds.Right) - Math.Max(b.X, m.Bounds.X)) * Math.Max(0, Math.Min(b.Bottom, m.Bounds.Bottom) - Math.Max(b.Y, m.Bounds.Y)))!;
    public BitmapSource? Wall(string monitor) => _walls.GetValueOrDefault(monitor);
    public IEnumerable<Box> OtherBoxes(ZoneWindow me) => _windows.Where(w => w != me && w.IsVisible).Select(w => w.VisibleBox);

    public bool Raised => _anchor.Raised;
    public void Refresh() => Render();
    /// <summary>La plus haute des autres zones, ou 0 si aucune n'est au-dessus de <paramref name="me"/>.</summary>
    public IntPtr TopZone(ZoneWindow me) { IntPtr top = 0; foreach (var w in _windows) if (w != me && w.IsVisible && Native.Above(w.Handle, me.Handle) && (top == 0 || Native.Above(w.Handle, top))) top = w.Handle; return top; }

    public void SetHidden(bool hidden)
    {
        _hidden = hidden; Reveal(); _tray.Refresh();
    }

    void LoadWalls()
    {
        var monitors = _monitors;
        var t = new Thread(() => { var w = Wallpaper.Read(monitors); _save.Dispatcher.BeginInvoke(() => { if (monitors != _monitors) return; _walls = w; Render(); if (_first is { IsVisible: true }) _first.Draw(); FreeMemory(); }); System.Windows.Threading.Dispatcher.CurrentDispatcher.InvokeShutdown(); }) { IsBackground = true, Name = "Enclave fond" };
        t.SetApartmentState(ApartmentState.STA); t.Start();
    }
    /// <summary>Le chargement laisse des tampons d'images ; les rendre une fois divise la mémoire au repos.</summary>
    async void FreeMemory()
    {
        await Task.Delay(4000).ConfigureAwait(false); // hors du fil d'interface : la fin du nettoyage dépend d'objets du Shell, qui peuvent être occupés
        System.Runtime.GCSettings.LargeObjectHeapCompactionMode = System.Runtime.GCLargeObjectHeapCompactionMode.CompactOnce; GC.Collect(2, GCCollectionMode.Aggressive, true, true); GC.WaitForPendingFinalizers(); GC.Collect(2, GCCollectionMode.Aggressive, true, true);
    }

    void Display(object? s, EventArgs e) => DisplaySoon();
    public void DisplaySoon() { _display.Stop(); _display.Start(); }
    void Preference(object s, UserPreferenceChangedEventArgs e)
    {
        if (e.Category is UserPreferenceCategory.Desktop or UserPreferenceCategory.General) DisplaySoon();
        if (e.Category is UserPreferenceCategory.General or UserPreferenceCategory.Color or UserPreferenceCategory.VisualStyle or UserPreferenceCategory.Accessibility) { Theme.Apply(Config.Settings); _tray.Refresh(); Render(); }
    }
    void DisplayChanged()
    {
        var now = Screens.Read(); if (now.Count == 0) return; // veille : aucun écran, on garde tout en l'état
        _monitors = now; Render(); LoadWalls();
        if (IconPx() is var px && px != _iconPx) { _iconPx = px; foreach (var vm in _items.Values.Concat(_feeds.Values.SelectMany(f => f.Items.Values)).Where(v => v.Loaded)) LoadIcon(vm); }
    }
    int IconPx() => (int)Math.Round(40 * (_monitors.Count == 0 ? 1 : _monitors.Max(m => m.Scale)));

    /// <summary>Le fichier témoin est écrit avant de masquer : quoi qu'il arrive ensuite, quelqu'un saura réafficher les icônes.</summary>
    void ShowNative(bool show)
    {
        if (!_realDesktop) return;
        if (!show) { try { Directory.CreateDirectory(_store.Dir); File.WriteAllText(Marker, ""); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return; } Watchdog.Start(_store.Dir); }
        var t = new Thread(() => { if (Desktop.SetIcons(show) && show) File.Delete(Marker); }) { Name = "Enclave icônes natives" }; t.SetApartmentState(ApartmentState.STA); t.Start(); _native = t;
    }
    Thread? _native;

    // ---- Éléments ----

    void ItemsChanged(IReadOnlyList<Item> list)
    {
        Sync(_items, list); Render();
        if (!Config.Welcomed && _first is null) { _first = new FirstRun(this, list); _first.Show(); _first.Activate(); }
    }
    void Sync(Dictionary<string, ItemVm> known, IReadOnlyList<Item> list, bool far = false)
    {
        var present = list.Select(i => i.Key).ToHashSet(StringComparer.OrdinalIgnoreCase);
        foreach (var k in known.Keys.Where(k => !present.Contains(k)).ToList()) known.Remove(k);
        foreach (var i in list) if (known.TryGetValue(i.Key, out var vm)) vm.Update(i); else known[i.Key] = new ItemVm(i, LoadIcon, far);
    }
    void LoadIcon(ItemVm vm) => _icons.Load(vm.Key, _iconPx, img => vm.Icon = img);
    void ExternalRename(string old, string now) { Config.Rename(old, now); History.Rename(old, now); _save.Stop(); _save.Start(); }

    /// <param name="from">Zone d'où vient la demande : une zone-dossier ouvre ses sous-dossiers sur place.</param>
    public void Open(IReadOnlyList<ItemVm> items, Zone? from = null)
    {
        if (from?.Folder != null && items is [{ Item.Folder: true } d] && System.Windows.Input.Keyboard.Modifiers == 0) { Go(from, d.Key); return; }
        EndPeek(false); foreach (var i in items) Files.Open(i.Key);
    }
    void Reread() { _reader.Soon(); foreach (var z in Config.Zones) if (z.Folder != null && _feeds.TryGetValue(z.Id, out var f)) f.Reader.Soon(); }

    /// <param name="paths">Fichiers touchés. S'ils sont dans un panier, c'est l'action elle-même qui les en retire, une fois l'état d'avant gardé pour Ctrl+Z.</param>
    async Task<Outcome?> Run(IEnumerable<string> paths, Func<Task<Outcome>> op)
    {
        paths = paths.ToList(); _leaving.ExceptWith(paths); _moving.UnionWith(paths);
        try { var r = await op(); Reread(); return r.Done.Count > 0 ? r : null; }
        catch (Exception e) when (e is COMException or IOException or UnauthorizedAccessException or ArgumentException) { _tray.Notify(L.T("FileFailed", e.Message)); Reread(); return null; }
        finally { _ = Application.Current.Dispatcher.BeginInvoke(DispatcherPriority.Background, () => _moving.ExceptWith(paths)); } // après l'action qui met les paniers à jour
    }

    public async Task RenameItem(ItemVm vm, string name, IntPtr owner)
    {
        name = name.Trim(); if (name.Length == 0 || name == vm.Name || vm.Item.Virtual) return;
        var ext = Path.GetExtension(vm.Key); if (!vm.Item.Folder && ext.Length > 0 && !vm.Name.EndsWith(ext, StringComparison.OrdinalIgnoreCase)) name += ext; // extension masquée par l'Explorateur
        if (await Run([vm.Key], () => Files.Rename(vm.Key, name, owner)) is { } r) Modify(L.T("DoRename", vm.Name), () => Config.Rename(r.Done[0].Old, r.Done[0].New ?? r.Done[0].Old), r);
    }
    public async Task Recycle(IEnumerable<string> keys, IntPtr owner)
    {
        var paths = keys.Where(k => !IsVirtual(k)).ToList(); if (paths.Count == 0) return;
        if (await Run(paths, () => Files.Recycle(paths, owner)) is { } r) Modify(L.T("DoRecycle"), () => Config.Release(Gone(r)), r);
    }
    static IEnumerable<string> Gone(Outcome o) => o.Done.Select(d => d.Old);
    /// <param name="from">Panier d'où viennent ces éléments : ils le quittent.</param>
    public void Assign(IReadOnlyList<string> keys, Zone z, int index, Zone? from = null) { Modify(L.T("DoAssign", z.Title), () => { Config.Assign(keys, z, index); if (from?.Basket != null) Config.Release(keys, from); }); Learn(keys, z); }
    public void Collect(IReadOnlyList<string> paths, Zone z, int index) { var real = paths.Where(p => !IsVirtual(p)).ToList(); if (real.Count > 0) Modify(L.T("DoAssign", z.Title), () => Config.Collect(real, z, index)); }
    /// <summary>Retire du panier, ou le vide. Aucun fichier n'est touché.</summary>
    public void Release(IEnumerable<string>? paths, Zone z) => Modify(L.T(paths is null ? "BasketEmptyAll" : "BasketRemove"), () => Config.Release(paths ?? [.. z.Basket!], z));
    /// <summary>Après trois rangements semblables à la main, propose une fois la règle, avec ce qu'elle ferait.</summary>
    void Learn(IReadOnlyList<string> keys, Zone z)
    {
        if (Config.Learn(keys.Select(k => _items.TryGetValue(k, out var vm) ? vm.Item : new Item(k, Path.GetFileName(k), Directory.Exists(k), IsVirtual(k))), z, DateTime.Now) is not { } r || WindowOf(z) is not { } w) return;
        Config.Remember(r); SaveNow(); int n = Config.Effect([.. Config.Rules, r], DesktopItems, DateTime.Now).Count; var c = Native.Cursor();
        w.Say(L.T("LearnText", r.If.Extensions, z.Title) + " " + L.T(n > 0 ? "LearnEffect" : "LearnLater", n), new(c.X, c.Y), true, (L.T("LearnYes"), () => { if (Config.Zones.Exists(o => o.Id == r.Zone)) Modify(L.T("DoRule"), () => Config.Rules.Add(r)); Reloaded?.Invoke(); }), (L.T("LearnNo"), () => { }));
    }
    public IReadOnlyList<Item> DesktopItems => _items.Values.Select(v => v.Item).ToList();
    /// <summary>Une phrase qui explique la présence d'un élément, et la règle en cause.</summary>
    public (string Text, Rule? Rule) Why(Item i, Zone z)
    {
        if (z.Basket != null) return (L.T("WhyBasket", Path.GetDirectoryName(i.Key)), null);
        if (z.Query is { } q) return (L.T("WhyQuery", L.Describe(q.If), q.Folder), null); if (PathOf(z) is { } dir) return (L.T("WhyFolder", dir), null);
        var (reason, rule, day) = Config.Why(i, DateTime.Now);
        return (reason switch { Reason.ByHand => day is { } d ? L.T("WhyHand", d) : L.T("WhyFirst"), Reason.ByRule => L.T("WhyRule", Config.Rules.IndexOf(rule!) + 1, z.Title, L.Describe(rule!.If)), _ => L.T("WhyNowhere") }, rule);
    }

    /// <summary>Range des fichiers venus d'ailleurs. Dans une zone classique, ceux du bureau ne font que changer de zone ; dans une zone-dossier, ils y sont vraiment déplacés ou copiés.</summary>
    /// <param name="from">Panier d'où viennent ces fichiers : sauf copie, ils le quittent.</param>
    public async Task Bring(IReadOnlyList<string> paths, Zone z, int index, bool copy, IntPtr owner, Zone? from = null)
    {
        if (z.Basket != null) { Collect(paths, z, index); return; }
        if (PathOf(z) is { } dir) { await Put(paths, dir, z.Title, copy, owner, from); return; }
        if (z.IsFeed) return; // une recherche ne reçoit rien
        bool Here(string p) => IsVirtual(p) || _reader.Folders.Contains(Path.GetDirectoryName(p) ?? "", StringComparer.OrdinalIgnoreCase);
        var here = copy ? [] : paths.Where(Here).ToList(); var away = paths.Except(here).ToList();
        if (away.Count == 0 || await Run(away, () => copy ? Files.Copy(away, _reader.Folders[0], owner) : Files.Move(away, _reader.Folders[0], owner)) is not { } r) { if (here.Count > 0) Assign(here, z, index, from); return; }
        var now = here.Concat(r.Done.Where(d => d.New != null && Here(d.New)).Select(d => d.New!)).ToList(); Modify(L.T(copy ? "DoCopyFiles" : "DoMoveFiles", z.Title), () => { Config.Assign(now, z, index); if (!copy) { Config.Release(Gone(r)); if (from != null) Config.Release(here, from); } }, r); Learn(now, z);
    }
    /// <summary>Dossier où vont des fichiers lâchés sur un élément, ou <see cref="Bin"/> ; nul s'il n'en reçoit pas.</summary>
    public static string? Inside(Item i) => i.Folder ? i.Key : i.Key.Equals(Bin, StringComparison.OrdinalIgnoreCase) ? Bin : i.Key.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase) && Reader.Fixed(i.Target) && Directory.Exists(i.Target) ? i.Target : null;
    /// <summary>Déplace ou copie vraiment des fichiers dans un dossier, ou les met à la Corbeille.</summary>
    public async Task Put(IReadOnlyList<string> paths, string into, string name, bool copy, IntPtr owner, Zone? from = null)
    {
        if (into == Bin) { await Recycle(paths, owner); return; }
        var real = paths.Where(p => !IsVirtual(p) && (copy || !string.Equals(Path.GetDirectoryName(p), into, StringComparison.OrdinalIgnoreCase))).ToList(); var there = from?.Basket is null ? [] : paths.Except(real).ToList(); // déjà arrivés
        if (real.Count == 0) { if (there.Count > 0) Release(there, from!); return; }
        if (await Run(real, () => copy ? Files.Copy(real, into, owner) : Files.Move(real, into, owner)) is { } done) Modify(L.T(copy ? "DoCopyFiles" : "DoMoveFiles", name), () => { if (!copy) { Config.Release(Gone(done)); if (there.Count > 0) Config.Release(there, from); } }, done);
    }
    public static bool SameVolume(string path, string folder) => string.Equals(Path.GetPathRoot(path), Path.GetPathRoot(folder), StringComparison.OrdinalIgnoreCase);
    static bool IsVirtual(string key) => key.StartsWith("::", StringComparison.Ordinal);
    public string DesktopFolder => _reader.Folders[0];
    public bool OnDesktop(string key) => _items.ContainsKey(key);

    public void Copy(IReadOnlyList<ItemVm> items, bool cut)
    {
        var d = Data(items); d.SetData("Preferred DropEffect", new MemoryStream(BitConverter.GetBytes(cut ? 2 : 5)));
        try { Clipboard.SetDataObject(d, true); } catch (COMException) { } // presse-papiers occupé par un autre logiciel
    }
    public async Task Paste(Zone z, IntPtr owner)
    {
        IDataObject? d; try { d = Clipboard.GetDataObject(); } catch (COMException) { return; }
        if (d?.GetData(DataFormats.FileDrop) is not string[] files) return;
        bool cut = d.GetData("Preferred DropEffect") is MemoryStream s && s.Length >= 4 && (s.ReadByte() & 2) != 0;
        await Bring(files, z, int.MaxValue, !cut, owner); if (cut && z.Basket is null) try { Clipboard.Clear(); } catch (COMException) { }
    }
    public static DataObject Data(IReadOnlyList<ItemVm> items)
    {
        var d = new DataObject(); d.SetData(KeysFormat, items.Select(i => i.Key).ToArray()); var files = items.Where(i => !i.Item.Virtual).Select(i => i.Key).ToArray();
        if (files.Length > 0) { var c = new StringCollection(); c.AddRange(files); d.SetFileDropList(c); }
        return d;
    }

    /// <returns>« rename », « delete », « why », « zone » pour « Montrer dans une zone », « out » pour « Retirer du panier », ou vide.</returns>
    public async Task<string> ItemMenu(IReadOnlyList<ItemVm> items, Point px, bool basket)
    {
        var more = new List<(string Verb, string Text)>(); if (items is [var one]) { more.Add(("why", L.T("Why"))); if (one.Item.Folder) more.Add(("zone", L.T("ShowInZone"))); } if (basket) more.Add(("out", L.T("BasketRemove")));
        var r = await _menu.Show(new((int)px.X, (int)px.Y, (System.Windows.Input.Keyboard.Modifiers & System.Windows.Input.ModifierKeys.Shift) != 0, items.Select(i => i.Key).ToArray(), more.Select(m => m.Text).ToArray()));
        return r is null ? "" : r is ['!', .. var why] ? Failed(why) : r.StartsWith("extra", StringComparison.Ordinal) ? more[int.Parse(r[5..])].Verb : r;
    }
    string Failed(string why) { _tray.Notify(L.T("FileFailed", why)); return ""; }

    // ---- Divers ----

    /// <summary>Quand les icônes natives sont visibles, un rectangle qui en sélectionne n'est pas une demande de zone.</summary>
    bool CanDraw()
    {
        if (!Config.Welcomed || _hidden) return false;
        if (Config.Zones.Count > 0) return true;
        try { Desktop.View().ItemCount(1, out int n); return n == 0; } catch (Exception e) when (e is COMException or InvalidCastException) { return false; }
    }
    public void OpenRules(Zone z)
    {
        OpenSettings(); _settings!.Draft(new() { Zone = z.Id, If = Filter.Guess(Content(z).Select(i => i.Item).ToList()) });
    }
    public void ShowRule(Rule r) { OpenSettings(); _settings!.Point(r); }
    public void EditQuery(Zone z) => new QueryWindow(this, z.Id).Show();
    /// <summary>Éléments du bureau qu'une règle vise, et ceux d'entre eux qu'un placement à la main lui retire.</summary>
    public (int All, List<string> Kept) Reach(Rule r)
    {
        var hits = r.If.IsEmpty ? [] : _items.Values.Where(v => r.If.Matches(v.Item, DateTime.Now)).Select(v => v.Key).ToList();
        return (hits.Count, hits.Where(k => Config.ZoneOf(k) is { } z && z.Id != r.Zone).ToList());
    }
    public void OpenSettings()
    {
        EndPeek(false); if (_settings is null) { _settings = new(this); _settings.Closed += (_, _) => _settings = null; _settings.Show(); }
        _settings.Activate();
    }
    public void Notify(string text) => _tray.Notify(text);

    /// <summary>Fermeture normale : tout est enregistré et le bureau de Windows revient.</summary>
    public void Dispose()
    {
        SystemEvents.DisplaySettingsChanged -= Display; SystemEvents.UserPreferenceChanged -= Preference;
        _dates.Stop(); if (_save.IsEnabled) SaveNow(); _saving.Wait(5000);
        if (File.Exists(Marker)) { _native?.Join(3000); ShowNative(true); _native?.Join(3000); } // sinon, la surveillance s'en charge
        _hotkey.Dispose(); _veil?.Dispose(); foreach (var f in _feeds.Values) f.Dispose(); _mouse.Dispose(); _tray.Dispose(); _menu.Dispose(); _reader.Dispose(); _anchor.Dispose();
    }
}
