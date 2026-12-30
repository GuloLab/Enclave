using System.Text.Json.Serialization;
namespace Enclave.Core;

/// <summary>Rectangle en pixels de l'écran virtuel.</summary>
public readonly record struct Box(double X, double Y, double W, double H)
{
    [JsonIgnore] public double Right => X + W;
    [JsonIgnore] public double Bottom => Y + H;
    public bool Overlaps(Box o) => X < o.Right && o.X < Right && Y < o.Bottom && o.Y < Bottom;
    public bool Contains(double x, double y) => x >= X && x < Right && y >= Y && y < Bottom;
}

/// <param name="Id">Identifiant matériel stable, jamais un numéro d'écran.</param>
public sealed record Monitor(string Id, Box Bounds, Box Work, double Scale, bool Primary);

public enum Corner { TopLeft, TopRight, BottomLeft, BottomRight }
public enum ThemeChoice { Auto, Dark, Light }
public enum TitleAlign { Left, Center, Right }
public enum View { Icons, List, Details }
/// <summary>Auto : ordre libre dans une zone classique, par nom dans un dossier, par date dans une recherche.</summary>
public enum Sort { Auto, Name, Date, Size }

/// <param name="Key">Nom Shell complet : un chemin, ou « ::{…} » pour un élément virtuel comme la Corbeille.</param>
/// <param name="Target">Cible d'un raccourci, telle qu'écrite dedans : jamais cherchée sur le réseau.</param>
public sealed record Item(string Key, string Name, bool Folder, bool Virtual = false, bool CanRename = true, bool CanDelete = true, DateTime Modified = default, long Size = 0, string Target = "");

/// <summary>Contenu d'une zone intelligente. Les fichiers restent à leur place.</summary>
public sealed class Query
{
    public string Folder { get; set; } = "";
    public bool Deep { get; set; }
    public Filter If { get; set; } = new();
}
/// <summary>Envoie à l'affichage un élément du bureau dans une zone classique. Aucun fichier n'est déplacé.</summary>
public sealed class Rule
{
    public Guid Id { get; set; } = Guid.NewGuid();
    public Guid Zone { get; set; }
    public Filter If { get; set; } = new();
}

public sealed class Zone
{
    public Guid Id { get; set; } = Guid.NewGuid();
    public string Title { get; set; } = "";
    /// <summary>« À trier » : montre tout élément qui n'est rangé nulle part. Ne se supprime pas.</summary>
    public bool IsInbox { get; set; }
    public string MonitorId { get; set; } = "";
    public Corner Corner { get; set; }
    /// <summary>Distance au coin et taille ouverte, en unités indépendantes du DPI.</summary>
    public double Dx { get; set; }
    public double Dy { get; set; }
    public double W { get; set; } = 380;
    public double H { get; set; } = 260;
    public bool Collapsed { get; set; }
    public bool Locked { get; set; }
    /// <summary>Clés des éléments (noms Shell complets), dans l'ordre d'affichage.</summary>
    public List<string> Items { get; set; } = [];
    /// <summary>Zone-dossier : le vrai dossier montré.</summary>
    public string? Folder { get; set; }
    /// <summary>Zone intelligente : la recherche montrée.</summary>
    public Query? Query { get; set; }
    /// <summary>Zone panier : chemins de fichiers rassemblés, dans l'ordre. Ils restent dans leur dossier.</summary>
    public List<string>? Basket { get; set; }
    /// <summary>Identifiant des fichiers du panier, par chemin : de quoi les suivre s'ils changent de nom ou de dossier hors d'Enclave.</summary>
    public Dictionary<string, string>? Ids { get; set; }
    /// <summary>Son contenu ne vient pas du bureau.</summary>
    [JsonIgnore] public bool IsFeed => Folder != null || Query != null || Basket != null;
    /// <summary>Les zones d'un même groupe sont les onglets d'une seule fenêtre et partagent leur place.</summary>
    public Guid? Group { get; set; }
    public bool Front { get; set; }
    public View View { get; set; }
    public Sort Sort { get; set; }
    [JsonIgnore] public Sort Order => Sort != Sort.Auto ? Sort : Query != null ? Sort.Date : Folder != null ? Sort.Name : Sort.Auto;
    /// <summary>Nom d'une des 8 teintes de DESIGN.md, ou nul.</summary>
    public string? Tint { get; set; }
    /// <summary>Opacité du voile, de 0,62 à 1 ; nulle : celle du thème.</summary>
    public double? Opacity { get; set; }
    public bool TintIcons { get; set; }
    /// <summary>Zone discrète : absente des captures et des partages d'écran. Ce n'est pas un chiffrement.</summary>
    public bool Private { get; set; }
}

/// <summary>Show : la zone n'est visible que pendant le contexte.</summary>
public enum Act { Show, Hide, Roll }
/// <summary>Ce qu'un contexte regarde : l'application utilisée, le bureau virtuel et les écrans branchés.</summary>
public sealed record Situation(string App, Guid Desktop, IReadOnlyList<string> Screens);
/// <summary>Change l'allure de certaines zones tant que ses conditions sont toutes vraies. Il n'écrit rien : à la fin, tout est comme avant.</summary>
public sealed class Context
{
    public const string OneScreen = "1", ManyScreens = "2+";
    public string Title { get; set; } = "";
    public bool On { get; set; }
    /// <summary>Noms de programmes sans « .exe » ; la virgule veut dire « ou ».</summary>
    public string App { get; set; } = "";
    public Guid Desktop { get; set; }
    /// <summary><see cref="OneScreen"/>, <see cref="ManyScreens"/>, ou l'identifiant d'un écran qui doit être branché.</summary>
    public string Screen { get; set; } = "";
    public Dictionary<Guid, Act> Zones { get; set; } = [];
    [JsonIgnore] public bool IsEmpty => Filter.Words(App).Length == 0 && Desktop == Guid.Empty && Screen.Length == 0;
    public bool Matches(Situation s) => !IsEmpty
        && (Filter.Words(App) is not { Length: > 0 } apps || apps.Any(a => string.Equals(a.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) ? a[..^4] : a, s.App, StringComparison.OrdinalIgnoreCase)))
        && (Desktop == Guid.Empty || Desktop == s.Desktop)
        && Screen switch { "" => true, OneScreen => s.Screens.Count == 1, ManyScreens => s.Screens.Count > 1, _ => s.Screens.Contains(Screen) };
}
public enum Reason { ByHand, ByRule, Nowhere }

public sealed class Settings
{
    public ThemeChoice Theme { get; set; }
    /// <summary>Titres des zones. Les onglets et le fil d'Ariane suivent la police et le style, mais restent à gauche.</summary>
    public TitleAlign TitleAlign { get; set; }
    /// <summary>Nom d'une police installée ; nul : celle de DESIGN.md, en semi-gras.</summary>
    public string? TitleFont { get; set; }
    public bool TitleBold { get; set; }
    public bool TitleItalic { get; set; }
    /// <summary>Règles déjà proposées. Rangées ici, et non avec les zones, pour qu'une annulation ne les repropose pas.</summary>
    public List<string> Asked { get; set; } = [];
    public bool OpenOnHover { get; set; } = true;
    public bool Snap { get; set; } = true;
    /// <summary>Montre les dossiers des zones à côté des boîtes Ouvrir et Enregistrer.</summary>
    public bool Dialogs { get; set; } = true;
    public Shortcut Peek { get; set; } = new(Shortcut.Win | Shortcut.Shift, 0x45); // Win+Maj+E
}

public sealed class Config
{
    public const int CurrentVersion = 1;
    public int Version { get; set; } = CurrentVersion;
    public bool Welcomed { get; set; }
    public Settings Settings { get; set; } = new();
    public List<Zone> Zones { get; set; } = [];
    /// <summary>La première qui correspond gagne.</summary>
    public List<Rule> Rules { get; set; } = [];
    public List<Context> Contexts { get; set; } = [];
    /// <summary>Jour où chaque élément a été rangé à la main.</summary>
    public Dictionary<string, DateTime> Placed { get; set => field = new((value ?? []).DistinctBy(p => p.Key, StringComparer.OrdinalIgnoreCase), StringComparer.OrdinalIgnoreCase); } = new(StringComparer.OrdinalIgnoreCase);

    public Zone Inbox() => Zones.First(z => z.IsInbox);
    public Zone? ZoneOf(string key) => Zones.FirstOrDefault(z => z.Items.Contains(key, StringComparer.OrdinalIgnoreCase));

    /// <summary>Range des éléments dans une zone, à une position donnée ou à la fin.</summary>
    public void Assign(IReadOnlyList<string> keys, Zone target, int index = int.MaxValue, DateTime? now = null)
    {
        var set = new HashSet<string>(keys, StringComparer.OrdinalIgnoreCase);
        if (index < target.Items.Count) index -= target.Items.Take(index).Count(set.Contains);
        foreach (var z in Zones) z.Items.RemoveAll(set.Contains);
        target.Items.InsertRange(Math.Clamp(index, 0, target.Items.Count), keys.Distinct(StringComparer.OrdinalIgnoreCase));
        foreach (var k in keys) Placed[k] = now ?? DateTime.Now;
        var held = Zones.SelectMany(z => z.Items).ToHashSet(StringComparer.OrdinalIgnoreCase); foreach (var k in Placed.Keys.Where(k => !held.Contains(k)).ToList()) Placed.Remove(k);
    }

    /// <param name="baskets">Seulement dans les paniers.</param>
    /// <returns>Faux si aucune zone ne contenait cet élément.</returns>
    public bool Rename(string oldKey, string newKey, bool baskets = false)
    {
        bool found = false;
        static Predicate<string> Is(string key) => k => string.Equals(k, key, StringComparison.OrdinalIgnoreCase);
        foreach (var l in Zones.SelectMany(z => new[] { baskets ? [] : z.Items, z.Basket ?? [] }).Where(l => l.Exists(Is(oldKey))))
        {
            if (!Is(oldKey)(newKey)) l.RemoveAll(Is(newKey)); // déjà là sous ce nom
            l[l.FindIndex(Is(oldKey))] = newKey; found = true;
        }
        if (!baskets && Placed.Remove(oldKey, out var day)) Placed[newKey] = day;
        return found;
    }

    /// <summary>Met des chemins dans un panier, sans doublon. Ceux qui y sont déjà changent de place.</summary>
    public static void Collect(IReadOnlyList<string> paths, Zone basket, int index = int.MaxValue)
    {
        var set = new HashSet<string>(paths, StringComparer.OrdinalIgnoreCase); var l = basket.Basket!; if (index < l.Count) index -= l.Take(index).Count(set.Contains);
        l.RemoveAll(set.Contains); l.InsertRange(Math.Clamp(index, 0, l.Count), paths.Distinct(StringComparer.OrdinalIgnoreCase));
    }
    /// <summary>Retire des chemins d'un panier, ou de tous : le fichier vient de quitter son dossier.</summary>
    public void Release(IEnumerable<string> paths, Zone? basket = null)
    {
        var set = new HashSet<string>(paths, StringComparer.OrdinalIgnoreCase); foreach (var z in basket is null ? Zones : [basket]) z.Basket?.RemoveAll(set.Contains);
    }

    public Rule? RuleFor(Item i, DateTime now, IReadOnlyList<Rule>? rules = null) => (rules ?? Rules).FirstOrDefault(r => !r.If.IsEmpty && Zones.Any(z => z.Id == r.Zone && !z.IsFeed) && r.If.Matches(i, now));

    /// <summary>Répartit les éléments du bureau : chacun apparaît une fois et une seule. D'abord les placements à la main, puis les règles, le reste va dans « À trier ».</summary>
    /// <param name="rules">Règles à essayer à la place des vraies.</param>
    public Dictionary<Guid, List<Item>> Distribute(IEnumerable<Item> present, DateTime now, IReadOnlyList<Rule>? rules = null)
    {
        var left = new Dictionary<string, Item>(StringComparer.OrdinalIgnoreCase); foreach (var i in present) left[i.Key] = i;
        var result = Zones.ToDictionary(z => z.Id, _ => new List<Item>());
        foreach (var z in Zones.Where(z => !z.IsFeed)) foreach (var k in z.Items) if (left.Remove(k, out var i)) result[z.Id].Add(i);
        foreach (var i in Sorting.Apply(left.Values, Sort.Name)) result[RuleFor(i, now, rules)?.Zone ?? Inbox().Id].Add(i);
        foreach (var z in Zones.Where(z => z.Order != Sort.Auto)) result[z.Id] = Sorting.Apply(result[z.Id], z.Order);
        return result;
    }

    // ---- Règles transparentes et apprises ----

    /// <summary>Pourquoi un élément du bureau est dans sa zone. La date est nulle s'il y est depuis le premier lancement.</summary>
    public (Reason Reason, Rule? Rule, DateTime? Day) Why(Item i, DateTime now) =>
        ZoneOf(i.Key) != null ? (Reason.ByHand, null, Placed.TryGetValue(i.Key, out var d) ? d : null) : RuleFor(i, now) is { } r ? (Reason.ByRule, r, null) : (Reason.Nowhere, null, null);
    /// <summary>Éléments qui changeraient de zone avec d'autres règles.</summary>
    public List<(Item Item, Zone From, Zone To)> Effect(IReadOnlyList<Rule> rules, IReadOnlyCollection<Item> present, DateTime now)
    {
        Dictionary<string, Guid> Where(IReadOnlyList<Rule>? r) => Distribute(present, now, r).SelectMany(z => z.Value.Select(i => (i.Key, z.Key))).ToDictionary(x => x.Item1, x => x.Item2, StringComparer.OrdinalIgnoreCase);
        var was = Where(null); var will = Where(rules); Zone Z(Guid id) => Zones.First(z => z.Id == id);
        return Sorting.Apply(present.Where(i => was[i.Key] != will[i.Key]), Sort.Name).Select(i => (i, Z(was[i.Key]), Z(will[i.Key]))).ToList();
    }
    /// <summary>Règle à proposer après trois rangements semblables : même extension, même zone. Nulle si une règle le fait déjà ou si elle a déjà été proposée.</summary>
    // ponytail: les raccourcis ne sont pas appris, leur extension ne dit rien ; compter leurs cibles si le besoin se montre.
    public Rule? Learn(IEnumerable<Item> moved, Zone z, DateTime now)
    {
        if (z.IsInbox || z.IsFeed) return null;
        static string Ext(string key) => Path.GetExtension(key).ToLowerInvariant();
        return moved.Where(i => !i.Folder && !i.Virtual && Ext(i.Key) is not ("" or ".lnk" or ".url") && !Settings.Asked.Contains(Asked(z, Ext(i.Key))) && RuleFor(i, now)?.Zone != z.Id && z.Items.Count(k => Placed.ContainsKey(k) && Ext(k) == Ext(i.Key)) >= 3)
            .Select(i => new Rule { Zone = z.Id, If = new() { Extensions = Ext(i.Key)[1..] } }).FirstOrDefault();
    }
    /// <summary>Retient qu'une règle a été proposée : elle ne le sera plus, quelle que soit la réponse.</summary>
    public void Remember(Rule r) => Settings.Asked.Add(Asked(Zones.First(z => z.Id == r.Zone), "." + r.If.Extensions));
    static string Asked(Zone z, string ext) => $"{z.Id:N}{ext}";

    // ---- Contextes ----

    /// <summary>Ce que les contextes en cours font d'une zone. Le premier qui la cite gagne. « À trier » reste toujours visible.</summary>
    public (bool Away, bool Rolled) Shape(Zone z, Situation s)
    {
        var on = Contexts.Where(c => c.On && c.Zones.ContainsKey(z.Id)).ToList();
        return on.Find(c => c.Matches(s))?.Zones[z.Id] switch { Act.Roll => (false, true), Act.Show => default, Act.Hide => (!z.IsInbox, false), _ => (!z.IsInbox && on.Any(c => c.Zones[z.Id] == Act.Show && !c.IsEmpty), false) };
    }

    // ---- Onglets ----

    public List<Zone> Tabs(Zone z) => z.Group is { } g ? Zones.Where(o => o.Group == g).ToList() : [z];
    /// <summary>Une zone par fenêtre : celle de l'onglet affiché.</summary>
    public List<Zone> Fronts() => Zones.Where(z => z.Group is null || z == (Tabs(z).FirstOrDefault(t => t.Front) ?? Tabs(z)[0])).ToList();
    public void Show(Zone z) { foreach (var t in Tabs(z)) t.Front = t == z; }
    /// <summary>Donne à tous les onglets la place de <paramref name="z"/>.</summary>
    public void Share(Zone z) { foreach (var t in Tabs(z)) (t.MonitorId, t.Corner, t.Dx, t.Dy, t.W, t.H, t.Collapsed, t.Locked) = (z.MonitorId, z.Corner, z.Dx, z.Dy, z.W, z.H, z.Collapsed, z.Locked); }
    /// <summary>Ajoute <paramref name="from"/> et ses onglets à la fenêtre de <paramref name="into"/>, qui garde sa place.</summary>
    public void Merge(Zone from, Zone into)
    {
        var moving = Tabs(from); if (moving.Contains(into)) return;
        var g = into.Group ??= Guid.NewGuid(); Zones.RemoveAll(moving.Contains); foreach (var z in moving) z.Group = g;
        Zones.InsertRange(Zones.FindLastIndex(z => z.Group == g) + 1, moving); Share(into); Show(from);
    }
    /// <summary>Place un onglet juste avant un autre, ou en dernier.</summary>
    public void Order(Zone z, Zone? before) { if (z == before) return; Zones.Remove(z); Zones.Insert(before is null ? Zones.FindLastIndex(t => t.Group == z.Group) + 1 : Zones.IndexOf(before), z); }
    public void Split(Zone z) { var rest = Tabs(z).Where(t => t != z).ToList(); z.Group = null; if (rest.Count == 1) rest[0].Group = null; }
    /// <summary>Retire une zone, et les règles qui la visaient. Ses éléments retournent dans « À trier ».</summary>
    public void Remove(Zone z) { Split(z); Zones.Remove(z); Rules.RemoveAll(r => r.Zone == z.Id); foreach (var c in Contexts) c.Zones.Remove(z.Id); }
    /// <summary>Zones d'une disposition passée qui n'existent plus.</summary>
    public List<Zone> Missing(Config past) => past.Zones.Where(z => !Zones.Exists(o => o.Id == z.Id || (o.IsInbox && z.IsInbox))).ToList();
    /// <summary>Remet ces zones, leurs règles et leur rôle dans les contextes, sans toucher aux autres. Un élément rangé ailleurs depuis y reste.</summary>
    public void Bring(Config past)
    {
        var back = Missing(past); var taken = Zones.SelectMany(z => z.Items).ToHashSet(StringComparer.OrdinalIgnoreCase);
        foreach (var z in back)
        {
            var before = past.Zones.Take(past.Zones.IndexOf(z)).LastOrDefault(p => Zones.Exists(o => o.Id == p.Id)); Zones.Insert(before is null ? 0 : Zones.FindIndex(o => o.Id == before.Id) + 1, z); // à son rang : il décide de l'ordre des onglets
            z.Items.RemoveAll(taken.Contains); foreach (var k in z.Items) if (past.Placed.TryGetValue(k, out var day)) Placed.TryAdd(k, day);
            if (Tabs(z).Find(t => !back.Contains(t)) is { } tab) Share(tab); else if (z.Group != null && back.Count(t => t.Group == z.Group) < 2) z.Group = null; // ses onglets ont pu changer de place, ou disparaître
            Rules.AddRange(past.Rules.Where(r => r.Zone == z.Id));
            foreach (var c in past.Contexts) if (c.Zones.TryGetValue(z.Id, out var act)) Contexts.Find(o => o.Title == c.Title)?.Zones.TryAdd(z.Id, act);
        }
    }
}
