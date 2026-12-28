namespace Enclave.Core;

/// <summary>Une action annulable : la disposition d'avant, et au besoin l'opération de fichier inverse.</summary>
/// <param name="Moved">Ancien et nouveau nom des éléments touchés, pour retrouver leur zone après l'annulation.</param>
public sealed record Step(string Label, string Before, Func<bool>? UndoFiles = null, IReadOnlyList<(string Old, string? New)>? Moved = null);

public sealed class History
{
    const int Max = 50;
    readonly LinkedList<Step> _steps = [];
    public string? NextLabel => _steps.Last?.Value.Label;
    public void Push(Step s) { _steps.AddLast(s); if (_steps.Count > Max) _steps.RemoveFirst(); }
    /// <summary>Un fichier renommé hors d'Enclave garde sa place, même après une annulation.</summary>
    public void Rename(string oldKey, string newKey)
    {
        for (var n = _steps.First; n != null; n = n.Next)
            if (Store.Read(n.Value.Before) is var c && c.ZoneOf(oldKey) != null) { c.Rename(oldKey, newKey); n.Value = n.Value with { Before = Store.Write(c) }; }
    }
    public Step? Pop() { var s = _steps.Last?.Value; if (s != null) _steps.RemoveLast(); return s; }
}
