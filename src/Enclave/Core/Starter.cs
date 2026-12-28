namespace Enclave.Core;

/// <summary>Zones proposées au premier lancement, d'après ce qui est vraiment sur le bureau.</summary>
public static class Starter
{
    /// <param name="text">Traduit un nom de zone.</param>
    public static List<Zone> Propose(IReadOnlyList<Item> items, Monitor m, Func<string, string> text)
    {
        var zones = new List<Zone>();
        void Add(string title, IEnumerable<string> keys) { var k = keys.ToList(); if (k.Count > 0) zones.Add(new Zone { Title = text(title), Items = k }); }
        foreach (var k in new[] { Kind.Programs, Kind.Documents, Kind.Media, Kind.Folders }) Add(k.ToString(), items.Where(i => Kinds.Of(i) == k).Select(i => i.Key));
        zones.Add(new Zone { Title = text("Inbox"), IsInbox = true });
        Arrange(zones, items.Count - zones.Sum(z => z.Items.Count), m);
        return zones;
    }

    /// <summary>Colonnes depuis le coin haut droit, à la taille du contenu.</summary>
    public static void Arrange(List<Zone> zones, int inboxCount, Monitor m)
    {
        const double w = 380, cellW = 88, cellH = 84; double s = m.Scale, gap = Layout.Gap * s, x = m.Work.Right - gap - w * s, y = m.Work.Y + gap;
        foreach (var z in zones)
        {
            int n = z.IsInbox ? Math.Max(inboxCount, 4) : z.Items.Count, perRow = (int)((w - 16) / cellW), rows = Math.Clamp((n + perRow - 1) / perRow, 1, 4);
            double h = (Layout.TitleHeight + 16 + rows * cellH) * s;
            if (y + h > m.Work.Bottom - gap && y > m.Work.Y + gap) { x -= w * s + gap; y = m.Work.Y + gap; }
            Layout.Remember(z, new Box(Math.Max(Math.Round(x), m.Work.X), Math.Round(y), Math.Round(w * s), Math.Round(h)), m); y += h + gap;
        }
    }
}
