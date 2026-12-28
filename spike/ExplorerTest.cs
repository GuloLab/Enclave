using System.Diagnostics;
using System.Windows;
using System.Windows.Interop;
namespace Spike;

static class ExplorerTest
{
    /// VM seulement : tue l'Explorateur et vérifie que les zones reviennent, icônes natives masquées comprises.
    public static int Run(int cycles)
    {
        if (Environment.UserName != "WDAGUtilityAccount") { Console.WriteLine("refusé hors de la VM"); return 2; }
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; var zones = new List<Zone>(); int code = 1; var mon = Wall.Monitors(true)[0];
        for (int i = 0; i < 6; i++) { int x = 60 + i % 3 * 520, y = 80 + i / 3 * 360; var r = new RECT { L = x, T = y, R = x + 480, B = y + 320 }; zones.Add(new Zone($"Zone {i + 1}", r, Wall.Slice(mon, r))); }
        zones.ForEach(z => z.Show()); var anchor = new Anchor(zones);
        var t = new Thread(() =>
        {
            try
            {
                dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application")!)!; int bad = 0; var times = new List<double>();
                int Seen() => zones.Count(z => N.GetAncestor(N.WindowFromPoint(new POINT { X = z.Px.L + 240, Y = z.Px.T + 160 }), 2) == z.H);
                Icons.Flags(true); Icons.WaitShown(false);
                for (int c = 0; c < cycles; c++)
                {
                    var old = N.Host(); var sw = Stopwatch.StartNew(); foreach (var p in Process.GetProcessesByName("explorer")) p.Kill();
                    IntPtr h = 0; while (sw.ElapsedMilliseconds < 20000) { h = N.Host(); if (h != 0 && h != old) break; if (sw.ElapsedMilliseconds > 6000 && Process.GetProcessesByName("explorer").Length == 0) Process.Start("explorer.exe"); Thread.Sleep(20); }
                    double back = sw.Elapsed.TotalMilliseconds; double ok = -1; while (sw.ElapsedMilliseconds < back + 8000) { if (h != 0 && Seen() == 6 && zones.All(z => N.Above(z.H, h))) { ok = sw.Elapsed.TotalMilliseconds - back; break; } Thread.Sleep(10); }
                    Thread.Sleep(3500); bool hidden = !Icons.Shown(); int after = Seen();
                    shell = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application")!)!; shell.ToggleDesktop(); Thread.Sleep(1200); int up = Seen(); shell.ToggleDesktop(); Thread.Sleep(1200);
                    bool good = ok >= 0 && after == 6 && up == 6; if (!good) bad++; times.Add(ok);
                    Console.WriteLine($"  redémarrage {c + 1}: Explorateur revenu en {back:F0} ms, zones en place {ok:F0} ms après, 3,5 s plus tard {after}/6, icônes natives encore masquées={hidden}, bureau montré {up}/6");
                }
                Console.WriteLine($"Explorateur: {cycles - bad}/{cycles} réussis, zones en place au plus {times.Max():F0} ms après son retour"); code = bad == 0 ? 0 : 1;
            }
            catch (Exception e) { Console.WriteLine(e); }
            finally { Icons.ForceShow(); app.Dispatcher.Invoke(app.Shutdown); }
        }); t.SetApartmentState(ApartmentState.STA); t.Start(); app.Run(); return code;
    }
}
