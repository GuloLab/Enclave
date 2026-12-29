using System.Text.Json;
using System.Text.Json.Serialization;
namespace Enclave.Core;

/// <param name="Name">Vide pour une sauvegarde automatique.</param>
public sealed record Snapshot(string File, string Name, DateTime Date);

/// <summary>Lecture et écriture sûres : écriture atomique, 10 sauvegardes, jamais de remise à zéro silencieuse.</summary>
public sealed class Store(string dir)
{
    const int Keep = 10;
    static readonly JsonSerializerOptions Json = new() { WriteIndented = true, PropertyNamingPolicy = JsonNamingPolicy.CamelCase, DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull, Converters = { new JsonStringEnumConverter() } };
    readonly string _file = Path.Combine(dir, "config.json"), _backups = Path.Combine(dir, "sauvegardes"), _snaps = Path.Combine(dir, "instantanes");
    public string Dir => dir;

    public static string Write(Config c) => JsonSerializer.Serialize(c, Json);
    /// <summary>Lit une configuration et refuse tout ce qui n'est pas utilisable.</summary>
    public static Config Read(string text)
    {
        var c = JsonSerializer.Deserialize<Config>(text, Json) ?? throw new JsonException("vide");
        if (c.Version is < 1 or > Config.CurrentVersion) throw new JsonException($"version {c.Version} inconnue");
        if (c.Zones is null || c.Settings is null || c.Zones.Any(z => z?.Items is null || !(z.W > 0 && z.H > 0 && double.IsFinite(z.Dx) && double.IsFinite(z.Dy)))) throw new JsonException("zone invalide");
        if (c.Zones.Count > 0 && c.Zones.Count(z => z.IsInbox) != 1) throw new JsonException("il faut une zone « À trier » et une seule");
        if (c.Zones.Any(z => (z.IsInbox && z.IsFeed) || z.Query is { If: null } or { Folder: null } || z.Basket?.Exists(string.IsNullOrEmpty) == true) || c.Rules is null || c.Rules.Any(r => r?.If is null) || c.Contexts is null || c.Contexts.Any(x => x?.Zones is null || x.App is null || x.Screen is null) || c.Settings.Asked is null) throw new JsonException("règle, recherche ou contexte invalide");
        return c;
    }

    /// <returns>La configuration, et la date de la sauvegarde s'il a fallu en utiliser une. Nulle au tout premier lancement.</returns>
    public (Config? Config, DateTime? Restored) Load()
    {
        if (!File.Exists(_file) && Backups().Length == 0) return (null, null);
        try { return (Read(File.ReadAllText(_file)), null); }
        catch (Exception e) when (e is JsonException or IOException or UnauthorizedAccessException)
        {
            if (File.Exists(_file)) File.Copy(_file, Path.Combine(dir, $"config-illisible-{DateTime.Now:yyyyMMdd-HHmmss}.json"), true);
            foreach (var b in Backups())
                try { var c = Read(File.ReadAllText(b)); return (c, File.GetLastWriteTime(b)); }
                catch (Exception x) when (x is JsonException or IOException) { }
            throw new InvalidDataException(dir);
        }
    }

    public void Save(Config c)
    {
        Directory.CreateDirectory(_backups); var text = Write(c);
        if (File.Exists(_file))
        {
            if (File.ReadAllText(_file) == text) return;
            var last = Backups().FirstOrDefault();
            if (last is null || DateTime.Now - File.GetLastWriteTime(last) > TimeSpan.FromMinutes(10)) Backup();
        }
        Atomic(_file, text);
    }

    public void Backup()
    {
        Directory.CreateDirectory(_backups); if (!File.Exists(_file)) return;
        try { Read(File.ReadAllText(_file)); } catch (JsonException) { return; } // ne jamais chasser une bonne sauvegarde par une mauvaise
        var to = Path.Combine(_backups, $"config-{DateTime.Now:yyyyMMdd-HHmmss-fff}.json"); File.Copy(_file, to, true); File.SetLastWriteTime(to, DateTime.Now);
        foreach (var old in Backups().Skip(Keep)) File.Delete(old);
    }
    string[] Backups() => Directory.Exists(_backups) ? Directory.GetFiles(_backups, "config-*.json").OrderDescending(StringComparer.Ordinal).ToArray() : [];

    static void Atomic(string file, string text)
    {
        var tmp = file + ".tmp";
        using (var s = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None)) { s.Write(System.Text.Encoding.UTF8.GetBytes(text)); s.Flush(true); }
        File.Move(tmp, file, true);
    }

    public void SaveSnapshot(Config c, string name)
    {
        Directory.CreateDirectory(_snaps); var safe = string.Concat(name.Select(ch => Path.GetInvalidFileNameChars().Contains(ch) ? '-' : ch)).Trim(' ', '.');
        Atomic(Path.Combine(_snaps, $"{DateTime.Now:yyyyMMdd-HHmmss-fff} {(safe.Length == 0 ? "-" : safe[..Math.Min(safe.Length, 60)])}.json"), Write(c));
    }
    /// <summary>Toutes les dispositions passées, la plus récente d'abord : instantanés et sauvegardes automatiques.</summary>
    public List<Snapshot> Snapshots() => (Directory.Exists(_snaps) ? Directory.GetFiles(_snaps, "*.json") : []).Select(f => new Snapshot(f, Path.GetFileNameWithoutExtension(f) is { Length: > 20 } n ? n[20..] : "-", File.GetLastWriteTime(f)))
        .Concat(Backups().Select(f => new Snapshot(f, "", File.GetLastWriteTime(f)))).OrderByDescending(s => s.Date).ToList();
    public Config LoadSnapshot(Snapshot s) => Read(File.ReadAllText(s.File));
}
