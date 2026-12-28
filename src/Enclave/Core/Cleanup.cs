using System.Security.Cryptography;
namespace Enclave.Core;

/// <summary>Unreachable : on ne peut pas savoir. Broken : la cible n'existe plus. Twin : même contenu qu'un autre. Old : oublié depuis 90 jours.</summary>
public enum Flaw { Unreachable, Broken, Twin, Old }
/// <param name="Detail">La cible du raccourci, ou le nom du fichier identique qui reste.</param>
public sealed record Finding(Item Item, Flaw Flaw, string Detail);

/// <summary>Ménage assisté : cherche, ne touche à rien.</summary>
public static class Cleanup
{
    public const int Days = 90;
    const FileAttributes Online = FileAttributes.Offline | (FileAttributes)0x440000; // présent seulement en ligne : le lire le téléchargerait
    static bool Shortcut(Item i) => Path.GetExtension(i.Key).ToLowerInvariant() is ".lnk" or ".url";

    /// <param name="patience">Temps laissé aux disques et aux serveurs pour répondre.</param>
    public static List<Finding> Scan(IReadOnlyList<Item> items, DateTime now, TimeSpan patience, CancellationToken stop = default)
    {
        var found = Shortcuts(items, patience); var files = items.Where(i => !i.Folder && !i.Virtual && found.All(f => f.Item != i)).ToList();
        foreach (var same in files.Where(i => i.Size > 0).GroupBy(i => i.Size).Where(g => g.Count() > 1))
            foreach (var twins in same.Where(Readable).GroupBy(i => Hash(i.Key, 65536)).Where(g => g.Key.Length > 0 && g.Count() > 1).SelectMany(g => same.Key <= 65536 ? [g] : g.GroupBy(i => { stop.ThrowIfCancellationRequested(); return Hash(i.Key, long.MaxValue); }).Where(h => h.Key.Length > 0 && h.Count() > 1)))
            {
                var keep = twins.OrderBy(i => i.Name.Length).ThenBy(i => i.Name, Sorting.Natural).ThenBy(i => i.Key, StringComparer.Ordinal).First(); // « rapport » plutôt que « rapport - Copie »
                found.AddRange(twins.Where(i => i != keep).Select(i => new Finding(i, Flaw.Twin, keep.Name)));
            }
        found.AddRange(files.Where(i => !Shortcut(i) && found.All(f => f.Item != i) && i.Modified != default && Newest(i) is var d && d != default && (now - d).TotalDays > Days).OrderBy(i => i.Modified).Select(i => new Finding(i, Flaw.Old, "")));
        return found;
    }

    /// <summary>Un raccourci n'est dit cassé que si son disque ou son serveur répond et que la cible n'y est pas.</summary>
    static List<Finding> Shortcuts(IReadOnlyList<Item> items, TimeSpan patience)
    {
        var links = items.Where(i => !i.Virtual).Select(i => (Item: i, Path: Environment.ExpandEnvironmentVariables(i.Target))).Where(l => !l.Path.Contains("://") && Path.IsPathFullyQualified(l.Path)).ToList();
        // Un thread par disque ou serveur : un serveur absent bloque le sien une vingtaine de secondes.
        var roots = links.GroupBy(l => Path.GetPathRoot(l.Path)!, StringComparer.OrdinalIgnoreCase).Select(g => (Links: g.ToList(), Missing: Task.Factory.StartNew(() => Directory.Exists(g.Key) ? g.Select(l => Missing(l.Path)).ToList() : null, TaskCreationOptions.LongRunning))).ToList();
        try { Task.WaitAll([.. roots.Select(r => r.Missing)], patience); } catch (AggregateException) { }
        return roots.SelectMany(r => r.Missing is { IsCompletedSuccessfully: true, Result: { } m } ? r.Links.Where((_, n) => m[n]).Select(l => new Finding(l.Item, Flaw.Broken, l.Path)) : r.Links.Select(l => new Finding(l.Item, Flaw.Unreachable, l.Path))).OrderBy(f => f.Flaw).ThenBy(f => f.Item.Name, Sorting.Natural).ToList();
    }
    static bool Missing(string path) { try { File.GetAttributes(path); return false; } catch (Exception e) when (e is FileNotFoundException or DirectoryNotFoundException) { return true; } catch (Exception e) when (e is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException) { return false; } } // dans le doute, pas cassé
    static bool Readable(Item i) { try { return (File.GetAttributes(i.Key) & Online) == 0; } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return false; } }
    /// <summary>Un vieux fichier copié hier sur le bureau n'est pas oublié : sa date de création compte aussi.</summary>
    static DateTime Newest(Item i) { try { var c = File.GetCreationTime(i.Key); return c > i.Modified ? c : i.Modified; } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return default; } }
    /// <returns>Vide si le fichier ne peut pas être lu.</returns>
    static string Hash(string file, long length)
    {
        try
        {
            using var s = new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete); if (length == long.MaxValue) return Convert.ToHexString(SHA256.HashData(s));
            var b = new byte[length]; int n = s.ReadAtLeast(b, b.Length, false); return Convert.ToHexString(SHA256.HashData(b.AsSpan(0, n)));
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return ""; }
    }
}
