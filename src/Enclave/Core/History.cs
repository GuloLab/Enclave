namespace Enclave.Core;

/// <summary>Une action annulable : la disposition d'avant, et au besoin l'opération de fichier inverse.</summary>
/// <param name="Moved">Ancien et nouveau nom des éléments touchés, pour retrouver leur zone après l'annulation.</param>
public sealed record Step(string Label, string Before, Func<bool>? UndoFiles = null, IReadOnlyList<(string Old, string? New)>? Moved = null);

/// <param name="past">Actions relues sur le disque, la plus ancienne d'abord.</param>
public sealed class History(IEnumerable<Step>? past = null)
{
    const int Max = 50;
    readonly List<Step> _steps = [.. past ?? []]; readonly List<(string Old, string New)> _names = [];
    public string? NextLabel => _steps.LastOrDefault()?.Label;
    public void Push(Step s) { Settle(); _steps.Add(s); if (_steps.Count > Max) _steps.RemoveAt(0); }
    /// <summary>Un fichier renommé hors d'Enclave garde sa place, même après une annulation.</summary>
    public void Rename(string oldKey, string newKey) => _names.Add((oldKey, newKey));
    public Step? Pop() { Settle(); var s = _steps.LastOrDefault(); if (s != null) _steps.RemoveAt(_steps.Count - 1); return s; }
    /// <summary>Ce qui peut encore s'annuler après une fermeture : les actions faites depuis la dernière opération sur des fichiers. Avant elle, les dispositions citent d'anciens noms, et le disque a pu changer.</summary>
    public Step[] Kept() { Settle(); return _steps.Skip(_steps.FindLastIndex(s => s.UndoFiles != null) + 1).ToArray(); }
    /// <summary>Reporte les renommages en attente, en un seul passage : relire 50 dispositions à chacun figerait l'interface quand on en renomme beaucoup.</summary>
    void Settle()
    {
        if (_names.Count == 0) return;
        for (int i = 0; i < _steps.Count; i++) { var c = Store.Read(_steps[i].Before); bool changed = false; foreach (var (old, now) in _names) changed |= c.Rename(old, now); if (changed) _steps[i] = _steps[i] with { Before = Store.Write(c) }; }
        _names.Clear();
    }
}
