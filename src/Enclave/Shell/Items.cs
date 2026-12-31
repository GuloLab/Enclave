using System.Runtime.InteropServices;
using System.Windows.Threading;
using Enclave.Core;
using Microsoft.Win32;
namespace Enclave.Shell;

/// <summary>Un thread STA avec sa propre file : le Shell y travaille sans jamais figer l'interface.</summary>
sealed class ShellThread
{
    readonly TaskCompletionSource<Dispatcher> _ready = new();
    /// <summary>Attend que le thread soit prêt, au premier appel seulement.</summary>
    public Dispatcher Queue => _ready.Task.Result;
    public ShellThread(string name, Action? first = null)
    {
        var t = new Thread(() => { _ready.SetResult(Dispatcher.CurrentDispatcher); first?.Invoke(); Dispatcher.Run(); }) { IsBackground = true, Name = name };
        t.SetApartmentState(ApartmentState.STA); t.Start();
    }
}

/// <summary>Lit le contenu du bureau, d'un dossier ou d'une recherche, tel que l'Explorateur le montre, et prévient quand il change.</summary>
sealed class Reader : IDisposable
{
    readonly string? _root; readonly Query? _query; readonly ShellThread _thread = new("Enclave lecture"); readonly List<(FileSystemWatcher Watcher, Lease? Lease)> _watch = []; readonly DispatcherTimer _delay, _slow, _late; readonly Dispatcher _ui = Dispatcher.CurrentDispatcher;
    readonly HashSet<string> _touched = []; readonly Dictionary<string, (DateTime Date, string Target)> _targets = new(StringComparer.OrdinalIgnoreCase); bool _dirty, _gone; int _empty, _known;
    /// <summary>Nouveau contenu ; nul si le dossier est introuvable ou injoignable.</summary>
    public event Action<IReadOnlyList<Item>?>? Changed; public event Action<string, string>? Renamed; public event Action<string>? Touched;
    /// <summary>Dossiers lus. Le premier reçoit les nouveaux fichiers.</summary>
    public IReadOnlyList<string> Folders { get; }

    /// <summary>Chemins à lire à la place d'un dossier : le contenu d'un panier.</summary>
    public IReadOnlyList<string>? Paths { get; set; }
    /// <summary>Identifiant de chaque fichier de panier déjà vu, par chemin.</summary>
    public IReadOnlyDictionary<string, string> Ids { get; private set; } readonly Dictionary<string, string> _ids = new(StringComparer.OrdinalIgnoreCase);
    /// <summary>Fichiers d'un panier retrouvés ailleurs, juste avant le nouveau contenu.</summary>
    public event Action<IReadOnlyList<(string Old, string New)>>? Followed;

    /// <param name="root">Dossier à lire ; nul pour le vrai bureau.</param>
    public Reader(string? root, Query? query = null, IReadOnlyList<string>? paths = null, IReadOnlyDictionary<string, string>? ids = null)
    {
        foreach (var (k, v) in ids ?? _ids) _ids[k] = v; Ids = _ids.ToDictionary(StringComparer.OrdinalIgnoreCase);
        Paths = paths; _root = paths != null ? "" : query?.Folder ?? root; _query = query;
        Folders = paths != null ? [] : _root != null ? [_root] : [Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory)];
        _delay = new(DispatcherPriority.Background) { Interval = TimeSpan.FromMilliseconds(300) }; _delay.Tick += (_, _) => { _delay.Stop(); if (_dirty) { _dirty = false; Refresh(); } };
        _slow = new(DispatcherPriority.Background) { Interval = TimeSpan.FromSeconds(3) }; _slow.Tick += (_, _) => { _slow.Stop(); foreach (var k in _touched) Touched?.Invoke(k); _touched.Clear(); Soon(); }; // un fichier en cours d'écriture change d'aperçu, de date et de taille
        _late = new(DispatcherPriority.Background) { Interval = TimeSpan.FromSeconds(10) }; _late.Tick += (_, _) => { _late.Stop(); Refresh(); };
        SystemEvents.UserPreferenceChanged += Preference;
    }
    /// <summary>Surveille les dossiers. Un disque amovible ou réseau est relu toutes les 10 s à la place : une surveillance l'empêcherait d'être éjecté.</summary>
    void Watch()
    {
        foreach (var f in Folders.Where(f => _watch.All(w => w.Watcher.Path != f) && Directory.Exists(f) && (_root is null || Fixed(f))))
        {
            var w = new FileSystemWatcher(f) { NotifyFilter = NotifyFilters.FileName | NotifyFilters.DirectoryName | NotifyFilters.LastWrite, InternalBufferSize = 65536, IncludeSubdirectories = _query is { Deep: true } };
            void On(string path, Action a) { if (_query is null || !path.Contains(@"\AppData\", StringComparison.OrdinalIgnoreCase)) a(); } // les données des applications changent sans arrêt et ne sont pas cherchées
            w.Created += (_, e) => On(e.FullPath, Soon); w.Deleted += (_, e) => On(e.FullPath, Soon); w.Changed += (_, e) => On(e.FullPath, () => _ui.BeginInvoke(() => { _touched.Add(e.FullPath); _slow.Start(); }));
            w.Renamed += (_, e) => On(e.FullPath, () => { _ui.BeginInvoke(() => Renamed?.Invoke(e.OldFullPath, e.FullPath)); Soon(); });
            w.Error += (_, _) => { _thread.Queue.BeginInvoke(() => Drop(w)); Soon(); }; // trop d'événements, ou dossier supprimé
            w.EnableRaisingEvents = true; _watch.Add((w, _root is null ? null : new(f, () => { w.Dispose(); _thread.Queue.BeginInvoke(() => Drop(w)); Soon(); }))); // personne ne renomme les dossiers qui contiennent le bureau
        }
    }
    void Drop(FileSystemWatcher w) { foreach (var x in _watch.Where(x => x.Watcher == w).ToList()) { _watch.Remove(x); w.Dispose(); x.Lease?.Dispose(); } }
    public static bool Fixed(string path) => path is [_, ':', ..] && new DriveInfo(path[..1]).DriveType == DriveType.Fixed;
    void Preference(object s, UserPreferenceChangedEventArgs e) { if (e.Category is UserPreferenceCategory.Desktop or UserPreferenceCategory.General) Soon(); }
    public void Soon() => _ui.BeginInvoke(() => { if (_gone) return; _dirty = true; _delay.Start(); });

    public void Refresh() => _thread.Queue.BeginInvoke(() =>
    {
        long start = Environment.TickCount64, work = Work(); List<Item>? items = null; int seen = 0; var moved = new List<(string, string)>();
        try { Watch(); items = Paths is { } paths ? Gather(paths, moved) : _query != null ? Find(_query) : _root != null ? ReadFolder(_root) : ReadDesktop(out seen); } catch (Exception e) when (e is COMException or InvalidCastException or IOException or UnauthorizedAccessException or ArgumentException) { }
        // Une vue vide du bureau n'est crue qu'après trois lectures : l'Explorateur annonce 0 élément pendant qu'il se redessine.
        if (_root is null && (items is null || (seen == 0 && _known > 0 && ++_empty < 3))) { Thread.Sleep(300); Soon(); return; }
        _empty = 0; _known = seen; bool alone = _root != null && _watch.Count == 0; long spent = Environment.TickCount64 - start; work = Work() - work;
        _ui.BeginInvoke(() =>
        {
            if (_gone) return;
            if (_root != null) _delay.Interval = TimeSpan.FromMilliseconds(Math.Clamp(Math.Max(20 * work, Math.Min(spent, 5000)), 300, 600_000)); // un gros dossier agité ne prend jamais plus de 5 % d'un cœur ; une lecture seulement ralentie, par une veille ou un disque endormi, ne rend pas la zone sourde
            if (alone) _late.Start(); if (moved.Count > 0) Followed?.Invoke(moved); Changed?.Invoke(items);
        });
    });

    /// <summary>Temps de calcul de ce thread, en ms.</summary>
    static long Work() => GetThreadTimes(GetCurrentThread(), out _, out _, out var kernel, out var user) ? (kernel + user) / 10_000 : 0;
    [DllImport("kernel32")] static extern IntPtr GetCurrentThread(); [DllImport("kernel32")] static extern bool GetThreadTimes(IntPtr thread, out long born, out long died, out long kernel, out long user);

    /// <summary>Les fichiers viennent du disque. La vue de l'Explorateur ne donne que le reste (Corbeille, Ce PC) : elle peut ignorer pendant longtemps des fichiers créés coup sur coup.</summary>
    /// <param name="seen">Nombre d'éléments dans la vue de l'Explorateur.</param>
    List<Item> ReadDesktop(out int seen)
    {
        seen = 0; var l = new List<Item>(); var read = new HashSet<string>(StringComparer.OrdinalIgnoreCase); foreach (var f in Folders) if (ReadFolder(f) is { } files) { l.AddRange(files); read.Add(f); }
        if (Desktop.View().Items(2, typeof(IShellItemArray).GUID, out var o) < 0 || o is not IShellItemArray all) return l;
        all.GetCount(out var n); seen = (int)n;
        for (uint i = 0; i < n; i++) { all.GetItemAt(i, out var s); if (s.GetDisplayName(0x80028000, out var key) >= 0 && key != null && !read.Contains(Path.GetDirectoryName(key) ?? "") && Describe(s) is { } it) l.Add(it); }
        return l;
    }
    List<Item>? ReadFolder(string dir)
    {
        if (!Directory.Exists(dir)) return null;
        var l = new List<Item>(); bool hidden = Shown("Hidden"), super = Shown("ShowSuperHidden");
        bool Hide(FileAttributes a) => (int)a != -1 && (a & FileAttributes.Hidden) != 0 && (!hidden || (!super && (a & FileAttributes.System) != 0));
        if (Clsid.Item(dir).BindToHandler(0, Clsid.EnumItems, typeof(IEnumShellItems).GUID, out var o) < 0 || o is not IEnumShellItems e) return l;
        while (e.Next(1, out var s, out var got) == 0 && got == 1) if (s != null && Describe(s, Hide) is { } it) l.Add(it);
        return l;
        static bool Shown(string option) => Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", option, 0) is 1;
    }
    /// <summary>Les 1 000 résultats les plus récents. Les fichiers cachés et ceux du système sont ignorés.</summary>
    // ponytail: parcours direct du disque, borné par le délai entre deux lectures ; passer à l'index de Windows si de très gros dossiers le demandent.
    List<Item>? Find(Query q)
    {
        if (!Directory.Exists(q.Folder)) return null;
        var now = DateTime.Now; bool folders = !q.Deep || q.If.Kind == Kind.Folders;
        var all = new System.IO.Enumeration.FileSystemEnumerable<Item>(q.Folder, (ref System.IO.Enumeration.FileSystemEntry e) => new(e.ToFullPath(), e.FileName.ToString(), e.IsDirectory, Modified: e.LastWriteTimeUtc.LocalDateTime, Size: e.IsDirectory ? 0 : e.Length), new() { IgnoreInaccessible = true, RecurseSubdirectories = q.Deep, MaxRecursionDepth = 12 });
        return all.Where(i => (folders || !i.Folder) && q.If.Matches(i, now)).OrderByDescending(i => i.Modified).Take(1000).Select(i => Known(i.Key)).OfType<Item>().ToList();
    }
    readonly Dictionary<string, (DateTime Date, Item Item)> _described = new(StringComparer.OrdinalIgnoreCase);
    /// <summary>Lit le contenu d'un panier. Relu toutes les 10 s : seul ce qui a changé est décrit à nouveau, et un serveur absent n'est attendu qu'une fois.</summary>
    /// <param name="moved">Reçoit les fichiers retrouvés sous un autre chemin.</param>
    List<Item> Gather(IReadOnlyList<string> paths, List<(string, string)> moved)
    {
        var l = new List<Item>(); var dead = new HashSet<string>(StringComparer.OrdinalIgnoreCase); bool waited = false, learned = false;
        foreach (var was in paths)
        {
            var p = was; var root = Path.GetPathRoot(p) ?? ""; if (dead.Contains(root)) continue;
            if (!Path.Exists(p))
            {
                if (!Directory.Exists(root)) { dead.Add(root); continue; }
                if (!_ids.TryGetValue(p, out var id) || FileId.Find(id, p) is not { } now) continue;
                if (!waited) { waited = true; Thread.Sleep(500); } // des logiciels enregistrent en renommant l'ancien fichier : le nouveau prend son nom aussitôt après
                if (!Path.Exists(p)) { moved.Add((p, now)); if (paths.Contains(now, StringComparer.OrdinalIgnoreCase)) continue; p = now; }
            }
            var date = File.GetLastWriteTimeUtc(p); if (!_described.TryGetValue(p, out var d) || d.Date != date) { if (Known(p) is not { } i) continue; _described[p] = d = (date, i); if (FileId.Of(p) is { } id && _ids.GetValueOrDefault(p) != id) { _ids[p] = id; learned = true; } }
            l.Add(d.Item);
        }
        if (learned) Ids = _ids.ToDictionary(StringComparer.OrdinalIgnoreCase); return l;
    }
    /// <returns>Nul si le fichier a disparu.</returns>
    Item? Known(string path) { try { return Describe(Clsid.Item(path)); } catch (Exception e) when (e is COMException or IOException or ArgumentException or UnauthorizedAccessException) { return null; } }
    /// <param name="hide">Dit si l'Explorateur cache un fichier qui a ces attributs.</param>
    Item? Describe(IShellItem s, Func<FileAttributes, bool>? hide = null)
    {
        const uint rename = 0x10, delete = 0x20, stream = 0x400000, folder = 0x20000000, fs = 0x40000000;
        if (s.GetDisplayName(0x80028000, out var key) < 0 || key is null) return null;
        s.GetDisplayName(0, out var name); s.GetAttributes(rename | delete | stream | folder | fs, out var a);
        bool file = (a & fs) != 0, dir = file && (a & folder) != 0 && (a & stream) == 0; var info = file ? new FileInfo(key) : null;
        if (info != null && hide?.Invoke(info.Attributes) == true) return null;
        return new(key, name ?? Path.GetFileName(key), dir, !file, (a & rename) != 0, (a & delete) != 0, info?.LastWriteTime ?? default, info is { Exists: true } ? info.Length : 0, info is null ? "" : Target(s, info));
    }
    /// <summary>Cible écrite dans un raccourci. Elle est lue, jamais cherchée : un serveur absent ne coûte rien.</summary>
    string Target(IShellItem s, FileInfo f)
    {
        PROPERTYKEY key; if (f.Extension.Equals(".lnk", StringComparison.OrdinalIgnoreCase)) key = new() { Set = new("B9B4B3FC-2B51-4A42-B5D8-324146AFCF25"), Id = 2 }; else if (f.Extension.Equals(".url", StringComparison.OrdinalIgnoreCase)) key = new() { Set = new("5CBF2787-48CF-4208-B90E-EE5E5D420294"), Id = 2 }; else return "";
        if (_targets.TryGetValue(f.FullName, out var known) && known.Date == f.LastWriteTimeUtc) return known.Target;
        var target = ((IShellItem2)s).GetString(key, out var t) >= 0 ? t ?? "" : ""; _targets[f.FullName] = (f.LastWriteTimeUtc, target); return target;
    }
    public void Dispose()
    {
        _gone = true; SystemEvents.UserPreferenceChanged -= Preference; _delay.Stop(); _slow.Stop(); _late.Stop();
        _thread.Queue.BeginInvoke(() => { _watch.ToList().ForEach(w => Drop(w.Watcher)); Dispatcher.CurrentDispatcher.InvokeShutdown(); }); // sans attendre : un dossier réseau peut bloquer ce thread
    }
}

/// <summary>Charge les icônes sur des threads dédiés. Un raccourci vers un serveur absent bloque son thread, pas les autres.</summary>
sealed class IconLoader
{
    readonly System.Collections.Concurrent.BlockingCollection<(string Key, int Size, Action<System.Windows.Media.ImageSource> Done)> _queue = [];
    readonly Dispatcher _ui = Dispatcher.CurrentDispatcher; readonly Timer _more; int _threads, _busy; const int Max = 24;
    public IconLoader() { Start(); Start(); _more = new(_ => { if (_queue.Count > 0 && Volatile.Read(ref _busy) >= Volatile.Read(ref _threads) && _threads < Max) Start(); }); }
    public void Load(string key, int size, Action<System.Windows.Media.ImageSource> done) { _queue.Add((key, size, done)); _more.Change(400, 400); }

    void Start()
    {
        Interlocked.Increment(ref _threads);
        var t = new Thread(() =>
        {
            foreach (var (key, size, done) in _queue.GetConsumingEnumerable())
            {
                Interlocked.Increment(ref _busy);
                try { if (Read(key, size) is { } img) _ui.BeginInvoke(DispatcherPriority.Background, () => done(img)); }
                catch (Exception e) when (e is COMException or ArgumentException or IOException or InvalidCastException) { }
                finally { Interlocked.Decrement(ref _busy); if (_queue.Count == 0) _more.Change(Timeout.Infinite, Timeout.Infinite); }
            }
        }) { IsBackground = true, Name = "Enclave icônes" };
        t.SetApartmentState(ApartmentState.STA); t.Start();
    }
    static System.Windows.Media.ImageSource? Read(string key, int size)
    {
        const uint iconOnly = 4; uint f = 0;
        // Jamais de miniature pour un fichier présent seulement en ligne : elle le téléchargerait.
        if (!key.StartsWith("::", StringComparison.Ordinal) && !key.StartsWith(@"\\", StringComparison.Ordinal)) { int a = (int)File.GetAttributes(key); if ((a & (0x1000 | 0x40000 | 0x400000)) != 0) f = iconOnly; }
        var fab = (IShellItemImageFactory)Clsid.Item(key);
        if (Get(f, out var hbm) < 0 && Get(iconOnly, out hbm) < 0) return null;
        try { var b = System.Windows.Interop.Imaging.CreateBitmapSourceFromHBitmap(hbm, 0, System.Windows.Int32Rect.Empty, System.Windows.Media.Imaging.BitmapSizeOptions.FromEmptyOptions()); b.Freeze(); return b; }
        finally { Native.DeleteObject(hbm); }
        // Juste après un lancement, Windows répond parfois « pas encore prêt » (E_PENDING) à la première demande : sans nouvel essai, l'icône resterait vide.
        int Get(uint how, out IntPtr bmp) { int hr, tries = 0; while ((hr = fab.GetImage(new SIZE { W = size, H = size }, how, out bmp)) == unchecked((int)0x8000000A) && tries++ < 10) Thread.Sleep(50 * tries); return hr; }
    }
}
