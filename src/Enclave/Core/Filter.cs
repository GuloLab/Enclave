using System.Globalization;
using System.Text.Json.Serialization;
namespace Enclave.Core;

public enum Kind { Any, Programs, Documents, Media, Archives, Folders }

public static class Kinds
{
    static readonly Dictionary<string, Kind> Map = new (Kind Kind, string[] Ext)[]
    {
        (Kind.Programs, [".lnk", ".exe", ".url", ".appref-ms", ".bat", ".cmd", ".msi"]),
        (Kind.Documents, [".pdf", ".doc", ".docx", ".odt", ".rtf", ".txt", ".md", ".xls", ".xlsx", ".ods", ".csv", ".ppt", ".pptx", ".odp", ".html"]),
        (Kind.Media, [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".svg", ".heic", ".psd", ".mp3", ".wav", ".flac", ".m4a", ".mp4", ".mkv", ".mov", ".avi", ".webm"]),
        (Kind.Archives, [".zip", ".7z", ".rar", ".tar", ".gz", ".iso"]),
    }.SelectMany(k => k.Ext.Select(e => (e, k.Kind))).ToDictionary(x => x.e, x => x.Kind, StringComparer.OrdinalIgnoreCase);
    /// <returns><see cref="Kind.Any"/> si le type n'est pas connu.</returns>
    public static Kind Of(Item i) => i.Folder ? Kind.Folders : Map.GetValueOrDefault(Path.GetExtension(i.Key));
}

/// <summary>Critères d'une règle ou d'une recherche. Ceux qui sont remplis doivent tous être vrais ; dans un même critère, la virgule veut dire « ou ».</summary>
public sealed class Filter
{
    public Kind Kind { get; set; }
    public string Extensions { get; set; } = "";
    public string Name { get; set; } = "";
    /// <summary>7 : modifié depuis moins de 7 jours ; -30 : pas modifié depuis 30 jours ; 0 : sans effet.</summary>
    public int Days { get; set; }
    /// <summary>100 : plus de 100 Mo ; -1 : moins de 1 Mo ; 0 : sans effet.</summary>
    public int Megabytes { get; set; }
    public string Target { get; set; } = "";
    [JsonIgnore] public bool IsEmpty => Kind == Kind.Any && Days == 0 && Megabytes == 0 && Words(Extensions).Length + Words(Name).Length + Words(Target).Length == 0;

    public bool Matches(Item i, DateTime now)
    {
        if (Kind != Kind.Any && Kinds.Of(i) != Kind) return false;
        if (Words(Extensions) is { Length: > 0 } ext && (i.Folder || i.Virtual || !ext.Any(e => string.Equals(e.TrimStart('*', '.'), Path.GetExtension(i.Key).TrimStart('.'), StringComparison.OrdinalIgnoreCase)))) return false;
        if (Words(Name) is { Length: > 0 } names && !names.Any(n => Search.Find(i.Name, n) != null)) return false;
        if (Words(Target) is { Length: > 0 } targets && !targets.Any(t => i.Target.Contains(t, StringComparison.OrdinalIgnoreCase))) return false;
        if (Days != 0 && (i.Modified == default || (now - i.Modified).TotalDays < Math.Abs(Days) != Days > 0)) return false;
        return Megabytes == 0 || (!i.Folder && !i.Virtual && i.Size > Math.Abs(Megabytes) * 1048576L == Megabytes > 0);
    }
    internal static string[] Words(string? s) => (s ?? "").Split([',', ';'], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);

    /// <summary>Critère qui décrit le mieux un contenu existant : une extension si elle domine, sinon un type.</summary>
    public static Filter Guess(IReadOnlyList<Item> items)
    {
        T? Main<T>(Func<Item, T?> of) => items.GroupBy(of).Where(g => g.Key != null && g.Count() * 3 >= items.Count * 2).Select(g => g.Key).FirstOrDefault();
        return Main(i => i.Folder || Path.GetExtension(i.Key).Length == 0 ? null : Path.GetExtension(i.Key).ToLowerInvariant()) is { } e and not ".lnk" ? new() { Extensions = e.TrimStart('.') } : new() { Kind = Main(Kinds.Of) };
    }
}

/// <summary>Recherche dans les noms, sans tenir compte des accents ni des majuscules.</summary>
public static class Search
{
    const CompareOptions Loose = CompareOptions.IgnoreCase | CompareOptions.IgnoreNonSpace;
    /// <returns>Début et longueur du premier passage trouvé.</returns>
    public static (int At, int Length)? Find(string name, string word) => word.Length > 0 && CultureInfo.CurrentCulture.CompareInfo.IndexOf(name, word, Loose, out int n) is >= 0 and var at && n > 0 ? (at, n) : null;
    static string[] Words(string text) => text.Split(' ', StringSplitOptions.RemoveEmptyEntries);
    /// <summary>Tous les mots tapés sont dans le nom.</summary>
    public static bool Match(string name, string text) => Words(text).All(w => Find(name, w) != null);
    /// <summary>Passages à surligner, dans l'ordre et sans recouvrement.</summary>
    public static List<(int At, int Length)> Marks(string name, string text)
    {
        var l = new List<(int At, int Length)>();
        foreach (var m in Words(text).Select(w => Find(name, w)).OfType<(int At, int Length)>().OrderBy(m => m.At)) if (l.Count == 0 || m.At >= l[^1].At + l[^1].Length) l.Add(m);
        return l;
    }
    /// <summary>0 : le nom commence ainsi ; 1 : un de ses mots ; 2 : ailleurs ; 3 à 5 : de même, mais pour le premier mot tapé seulement.</summary>
    public static int Rank(string name, string text)
    {
        int? Place(string w) => Find(name, w) is { } m ? m.At == 0 ? 0 : char.IsLetterOrDigit(name[m.At - 1]) ? 2 : 1 : null;
        return Place(text.Trim()) ?? 3 + (Words(text) is [var w, ..] ? Place(w) ?? 3 : 3);
    }
}

public static class Sorting
{
    /// <summary>« Photo 2 » avant « Photo 10 », comme l'Explorateur.</summary>
    public static readonly StringComparer Natural = StringComparer.Create(CultureInfo.CurrentCulture, CompareOptions.IgnoreCase | CompareOptions.NumericOrdering);
    /// <summary>Par nom, dossiers d'abord ; par date, le plus récent d'abord ; par taille, le plus gros d'abord.</summary>
    public static List<Item> Apply(IEnumerable<Item> items, Sort by) => by switch
    {
        Sort.Name => items.OrderBy(i => !i.Folder).ThenBy(i => i.Name, Natural).ToList(),
        Sort.Date => items.OrderByDescending(i => i.Modified).ThenBy(i => i.Name, Natural).ToList(),
        Sort.Size => items.OrderByDescending(i => i.Size).ThenBy(i => i.Name, Natural).ToList(),
        _ => items.ToList(),
    };
}

/// <summary>Raccourci clavier global. Les codes sont ceux de RegisterHotKey.</summary>
public readonly record struct Shortcut(int Mods, int Key)
{
    public const int Alt = 1, Ctrl = 2, Shift = 4, Win = 8;
    /// <summary>Lettres, chiffres, espace et touches de fonction. Jamais Ctrl+Alt, qui vaut AltGr, ni Win+Espace, qui change de clavier.</summary>
    [JsonIgnore] public bool Allowed => (Mods & ~15) == 0 && (Mods & (Ctrl | Alt)) != (Ctrl | Alt) && (Key is >= 0x70 and <= 0x87 || ((Mods & (Alt | Ctrl | Win)) != 0 && (Key is >= 0x30 and <= 0x39 or >= 0x41 and <= 0x5A || (Key == 0x20 && (Mods & Win) == 0))));
}
