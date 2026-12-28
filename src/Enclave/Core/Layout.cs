namespace Enclave.Core;

/// <param name="ForcedCollapsed">Affichée enroulée faute de place ; le modèle n'est pas modifié.</param>
public readonly record struct Placement(Box Box, bool ForcedCollapsed);

/// <summary>Du modèle vers l'écran. Seul <see cref="Remember"/> fait le chemin inverse, et seulement après un geste.</summary>
public static class Layout
{
    public const double TitleHeight = 34, MinW = 140, MinH = 90, Gap = 8;

    /// <summary>Enregistre dans la zone la position choisie par l'utilisateur. <paramref name="px"/> est la boîte ouverte.</summary>
    public static void Remember(Zone z, Box px, Monitor m)
    {
        var b = m.Bounds;
        bool right = px.X + px.W / 2 > b.X + b.W / 2, bottom = px.Y + px.H / 2 > b.Y + b.H / 2;
        z.MonitorId = m.Id;
        z.Corner = (right, bottom) switch { (false, false) => Corner.TopLeft, (true, false) => Corner.TopRight, (false, true) => Corner.BottomLeft, _ => Corner.BottomRight };
        z.Dx = (right ? b.Right - px.Right : px.X - b.X) / m.Scale;
        z.Dy = (bottom ? b.Bottom - px.Bottom : px.Y - b.Y) / m.Scale;
        z.W = px.W / m.Scale; z.H = px.H / m.Scale;
    }

    /// <summary>Boîte ouverte voulue sur l'écran de la zone, ramenée dans la zone de travail si elle n'y tient pas.</summary>
    public static Box Wanted(Zone z, Monitor m)
    {
        double w = Math.Round(z.W * m.Scale), h = Math.Round(z.H * m.Scale), dx = Math.Round(z.Dx * m.Scale), dy = Math.Round(z.Dy * m.Scale); var b = m.Bounds;
        double x = z.Corner is Corner.TopRight or Corner.BottomRight ? b.Right - dx - w : b.X + dx;
        double y = z.Corner is Corner.BottomLeft or Corner.BottomRight ? b.Bottom - dy - h : b.Y + dy;
        return Fit(new(x, y, w, h), m.Work);
    }

    static Box Fit(Box r, Box area)
    {
        double w = Math.Min(r.W, area.W), h = Math.Min(r.H, area.H);
        return new(Math.Clamp(r.X, area.X, area.Right - w), Math.Clamp(r.Y, area.Y, area.Bottom - h), w, h);
    }

    /// <summary>Boîte visible : réduite au titre si la zone est enroulée. Une zone du bas garde son bord bas.</summary>
    public static Box Visible(Zone z, Box open, double scale, bool collapsed)
    {
        if (!collapsed) return open;
        double h = Math.Round(TitleHeight * scale);
        return z.Corner is Corner.BottomLeft or Corner.BottomRight ? open with { Y = open.Bottom - h, H = h } : open with { H = h };
    }

    /// <summary>Boîte ouverte de chaque zone. Les zones d'un écran absent vont à une place libre de l'écran principal, sans gêner les autres.</summary>
    // ponytail: sur un même écran devenu plus petit, deux zones ramenées dans l'écran peuvent se chevaucher ; les écarter si des retours le demandent.
    public static Dictionary<Guid, Placement> Place(IReadOnlyList<Zone> zones, IReadOnlyList<Monitor> monitors)
    {
        var result = new Dictionary<Guid, Placement>(); var taken = new List<Box>();
        if (monitors.Count == 0) return result;
        var main = monitors.FirstOrDefault(m => m.Primary) ?? monitors[0];
        foreach (var z in zones)
            if (monitors.FirstOrDefault(m => m.Id == z.MonitorId) is { } home)
            {
                var open = Wanted(z, home); result[z.Id] = new(open, false); taken.Add(Visible(z, open, home.Scale, z.Collapsed));
            }
        foreach (var z in zones.Where(z => !result.ContainsKey(z.Id)))
        {
            var open = Wanted(z, main); double title = Math.Round(TitleHeight * main.Scale);
            Box? spot = null; bool forced = false;
            if (!z.Collapsed) spot = Free(open.W, open.H, main, taken);
            if (spot is null && Free(open.W, title, main, taken) is { } s) { spot = s; forced = !z.Collapsed; }
            var box = spot ?? open; taken.Add(box);
            result[z.Id] = new(box with { H = open.H }, forced);
        }
        return result;
    }

    static Box? Free(double w, double h, Monitor m, List<Box> taken)
    {
        double gap = Math.Round(Gap * m.Scale), step = gap * 2; var a = m.Work;
        for (double x = a.X + gap; x + w <= a.Right - gap; x += step)
            for (double y = a.Y + gap; y + h <= a.Bottom - gap; y += step)
            {
                var r = new Box(x, y, w, h); var padded = new Box(x - gap, y - gap, w + 2 * gap, h + 2 * gap);
                if (!taken.Any(padded.Overlaps)) return r;
            }
        return null;
    }

    /// <summary>Colle une zone déplacée aux bords voisins à moins de <paramref name="reach"/> pixels.</summary>
    public static Box SnapMove(Box r, IEnumerable<Box> others, Box work, double gap, double reach)
    {
        var o = others.ToList();
        double dx = Best(o.Where(b => Near(r.Y, r.Bottom, b.Y, b.Bottom, reach)).SelectMany(b => new[] { b.Right + gap - r.X, b.X - gap - r.Right })
                .Concat(o.SelectMany(b => new[] { b.X - r.X, b.Right - r.Right })).Append(work.X + gap - r.X).Append(work.Right - gap - r.Right), reach);
        double dy = Best(o.Where(b => Near(r.X, r.Right, b.X, b.Right, reach)).SelectMany(b => new[] { b.Bottom + gap - r.Y, b.Y - gap - r.Bottom })
                .Concat(o.SelectMany(b => new[] { b.Y - r.Y, b.Bottom - r.Bottom })).Append(work.Y + gap - r.Y).Append(work.Bottom - gap - r.Bottom), reach);
        return r with { X = r.X + dx, Y = r.Y + dy };
    }

    /// <summary>Colle le bord droit et le bord bas d'une zone redimensionnée.</summary>
    public static Box SnapSize(Box r, IEnumerable<Box> others, Box work, double gap, double reach)
    {
        var o = others.ToList();
        double dw = Best(o.SelectMany(b => new[] { b.X - gap - r.Right, b.Right - r.Right }).Append(work.Right - gap - r.Right), reach);
        double dh = Best(o.SelectMany(b => new[] { b.Y - gap - r.Bottom, b.Bottom - r.Bottom }).Append(work.Bottom - gap - r.Bottom), reach);
        return r with { W = r.W + dw, H = r.H + dh };
    }

    static bool Near(double a0, double a1, double b0, double b1, double reach) => a0 < b1 + reach && b0 < a1 + reach;
    static double Best(IEnumerable<double> deltas, double reach) => deltas.Where(d => Math.Abs(d) <= reach).OrderBy(Math.Abs).FirstOrDefault();
}
