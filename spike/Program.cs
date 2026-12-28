using System.Diagnostics;
using Spike;

static class Program
{
    [STAThread]
    static int Main(string[] a)
    {
        Console.OutputEncoding = System.Text.Encoding.UTF8;
        switch (a.FirstOrDefault())
        {
            case "dump": return Dump();
            case "icons-save": Icons.Save(a[1]); Console.WriteLine($"{Icons.Load(a[1]).Count} icônes enregistrées"); return 0;
            case "icons-check": Console.WriteLine(Icons.Diff(Icons.Load(a[1]))); return 0;
            case "icons-restore": Icons.ForceShow(); Icons.Restore(Icons.Load(a[1])); Thread.Sleep(300); Console.WriteLine(Icons.Diff(Icons.Load(a[1]))); return 0;
            case "icons-proof": return Proof(a[1]);
            case "hide-test": return HideTests.Hide(a[1]);
            case "hold": return HideTests.Hold(a[1]);
            case "watchdog": return HideTests.Watchdog(int.Parse(a[1]));
            case "crash-test": return HideTests.Crash(a[1]);
            case "showdesktop-test": return ShowDesktopTest.Run(10);
            case "cover": return ShowDesktopTest.Cover(a[1], a[2], a[3], a[4]);
            case "perf": return ZoneTests.Perf(a[1], int.Parse(a[2]), a.Contains("--layered"), a.Length > 3 && !a[3].StartsWith("--") ? a[3] : null, a.Contains("--gc"), a.Contains("--soft"));
            case "apps": Console.WriteLine(Diag.Apps()); return 0;
            case "toggle-diag": return Diag.Toggle();
            case "control": return Spike.Control.Run(a[1] == "zones", int.Parse(a[2]), int.Parse(a[3]));
            case "capture-test": return Capture.Run();
            case "count-test": return Capture.Count();
            case "look": return Look.Run(a[1]);
            case "explorer-test": return ExplorerTest.Run(int.Parse(a[1]));
            default: Console.WriteLine("dump | icons-save F | icons-check F | icons-restore F | icons-proof F"); return 1;
        }
    }
    static int Dump()
    {
        foreach (var cls in new[] { "Progman", "WorkerW" })
            N.EnumWindows((h, _) =>
            {
                if (N.Class(h) != cls) return true;
                N.GetWindowRect(h, out var r);
                var kids = new List<string>();
                N.EnumChildWindows(h, (k, _) => { N.GetWindowRect(k, out var kr); kids.Add($"{N.Class(k)}[parent={N.Class(N.GetParent(k))}, visible={N.IsWindowVisible(k)}, ex=0x{N.GetWindowLongPtr(k, -20):X}, {kr}]"); return true; }, 0);
                if (cls == "Progman" || kids.Count > 0) Console.WriteLine($"{cls} visible={N.IsWindowVisible(h)} ex=0x{N.GetWindowLongPtr(h, -20):X} {r}\n   " + string.Join("\n   ", kids));
                return true;
            }, 0);
        Console.WriteLine($"Hôte du bureau: {N.Class(N.Host())}; icônes affichées={Icons.Shown()}; fHideIcons={N.ShellHidesIcons()}");
        Icons.View().GetCurrentFolderFlags(out var f); Console.WriteLine($"IFolderView2 drapeaux=0x{f:X}; auto-rangement={Icons.View().GetAutoArrange() == 0}");
        return 0;
    }
    static int Proof(string file)
    {
        var want = Icons.Load(file);
        Console.WriteLine($"avant: {Icons.Diff(want)}");
        Icons.MoveOne(300, -200); Thread.Sleep(300);
        Console.WriteLine($"après déplacement d'une icône: {Icons.Diff(want)}");
        Icons.Restore(want); Thread.Sleep(300);
        var d = Icons.Diff(want); Console.WriteLine($"après restauration: {d}");
        return d is (0, 0, 0) ? 0 : 1;
    }
}
