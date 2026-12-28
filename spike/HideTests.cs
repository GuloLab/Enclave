using System.Diagnostics;
using Microsoft.Win32;
namespace Spike;

static class HideTests
{
    static string Exe => Environment.ProcessPath!;
    static object? Reg() => Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideIcons", null);
    static void Set(string m, bool hide) { if (m == "flags") Icons.Flags(hide); else if (Icons.Shown() == hide) Icons.Toggle7402(); }

    public static int Hide(string file)
    {
        var want = Icons.Load(file); bool ok = true;
        try
        {
            foreach (var m in new[] { "flags", "7402" })
            {
                var th = new List<double>(); var ts = new List<double>(); string hiddenState = "";
                for (int i = 0; i < 10; i++)
                {
                    var sw = Stopwatch.StartNew(); Set(m, true); bool h = Icons.WaitShown(false) >= 0; th.Add(h ? sw.Elapsed.TotalMilliseconds : -1);
                    Icons.View().GetCurrentFolderFlags(out var f);
                    hiddenState = $"masqué: fHideIcons={N.ShellHidesIcons()} registre={Reg()} drapeaux=0x{f:X}";
                    Thread.Sleep(120);
                    sw.Restart(); Set(m, false); bool s = Icons.WaitShown(true) >= 0; ts.Add(s ? sw.Elapsed.TotalMilliseconds : -1);
                    Thread.Sleep(120);
                }
                var d = Icons.Diff(want); ok &= d is (0, 0, 0) && !th.Contains(-1) && !ts.Contains(-1);
                Console.WriteLine($"{m}: masquer max {th.Max():F0} ms (échecs {th.Count(x => x < 0)}), afficher max {ts.Max():F0} ms (échecs {ts.Count(x => x < 0)}), positions {d}; {hiddenState}; après: registre={Reg()}");
            }
        }
        finally { Icons.ForceShow(); }
        return ok ? 0 : 1;
    }

    /// Processus sacrifié : lance la surveillance, masque, attend d'être tué.
    public static int Hold(string m)
    {
        Process.Start(new ProcessStartInfo(Exe, $"watchdog {Environment.ProcessId}") { UseShellExecute = false, CreateNoWindow = true });
        Set(m, true); Icons.WaitShown(false); Console.WriteLine("PRET"); Thread.Sleep(30000); return 0;
    }
    public static int Watchdog(int pid)
    {
        try { Process.GetProcessById(pid).WaitForExit(); } catch (ArgumentException) { }
        Icons.ForceShow(); return 0;
    }
    public static int Crash(string file)
    {
        bool ok = true;
        try
        {
            foreach (var m in new[] { "flags", "7402" })
                for (int i = 0; i < 3; i++)
                {
                    var p = Process.Start(new ProcessStartInfo(Exe, $"hold {m}") { UseShellExecute = false, RedirectStandardOutput = true })!;
                    p.StandardOutput.ReadLine(); Thread.Sleep(700); bool hidden = !Icons.Shown();
                    var sw = Stopwatch.StartNew(); p.Kill(); double t = Icons.WaitShown(true, 8000);
                    ok &= hidden && t >= 0;
                    Console.WriteLine($"{m} #{i + 1}: masqué avant={hidden}, réaffichage {t:F0} ms après la mise à mort");
                }
            Console.WriteLine($"positions: {Icons.Diff(Icons.Load(file))}");
        }
        finally { Icons.ForceShow(); }
        return ok ? 0 : 1;
    }
}
