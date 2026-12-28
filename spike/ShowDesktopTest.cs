using System.Diagnostics;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
namespace Spike;

static class ShowDesktopTest
{
    /// Application ordinaire simulée : une fenêtre normale par-dessus les zones de l'écran principal.
    public static int Cover(string x, string y, string w, string h)
    {
        var app = new Application(); var win = new Window { Title = "Spike couverture", Background = Brushes.SteelBlue, Content = "Test Enclave" };
        win.SourceInitialized += (_, _) => N.SetWindowPos(new WindowInteropHelper(win).Handle, 0, int.Parse(x), int.Parse(y), int.Parse(w), int.Parse(h), 0);
        win.ContentRendered += (_, _) => Console.WriteLine($"{new WindowInteropHelper(win).Handle}"); app.Run(win); return 0;
    }

    public static int Run(int cycles)
    {
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; int code = 1;
        var mon = Wall.Monitors(true).First(m => m.R.L == 0 && m.R.T == 0); var zones = new List<Zone>();
        for (int i = 0; i < 6; i++) { int x = 60 + i % 3 * 520, y = 80 + i / 3 * 360; var r = new RECT { L = x, T = y, R = x + 480, B = y + 320 }; zones.Add(new Zone($"Zone {i + 1}", r, Wall.Slice(mon, r))); }
        zones.ForEach(z => z.Show()); var anchor = new Anchor(zones);
        var sent = new Window { WindowStyle = WindowStyle.None, ShowInTaskbar = false }; var sh = new WindowInteropHelper(sent).EnsureHandle();
        N.SetWindowLongPtr(sh, -20, N.GetWindowLongPtr(sh, -20) | 0x80); N.SetWindowPos(sh, N.BOTTOM, 0, 0, 0, 0, 0x13);
        var t = new Thread(() =>
        {
            Process? cover = null;
            try
            {
                dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application")!)!;
                cover = Process.Start(new ProcessStartInfo(Environment.ProcessPath!, "cover 20 20 1700 900") { UseShellExecute = false, RedirectStandardOutput = true })!;
                var ch = (IntPtr)long.Parse(cover.StandardOutput.ReadLine()!); Thread.Sleep(800);
                int Seen() => zones.Count(z => N.GetAncestor(N.WindowFromPoint(new POINT { X = z.Px.L + 240, Y = z.Px.T + 160 }), 2) == z.H);
                bool Up() => N.Above(N.Host(), sh);
                bool Low() => zones.All(z => (N.GetWindowLongPtr(z.H, -20) & 8) == 0 && N.Above(ch, z.H) && N.Above(z.H, N.Host()));
                Console.WriteLine($"  départ: zones visibles {Seen()}/6 (0 attendu, elles sont couvertes), bureau relevé={Up()}, zones entre bureau et application={Low()}");
                int bad = Seen() == 0 && Low() ? 0 : 1; var show = new List<double>(); var back = new List<double>(); int flick = 0;
                for (int i = 0; i < cycles * 2; i++)
                {
                    bool wantUp = i % 2 == 0; if (Up() == wantUp) { Console.WriteLine($"  étape {i}: bureau déjà dans l'état voulu, bascule faussée"); bad++; continue; }
                    var sw = Stopwatch.StartNew(); shell.ToggleDesktop(); double state = -1, ok = -1; int lost = 0;
                    while (sw.ElapsedMilliseconds < 1500)
                    {
                        if (state < 0 && Up() == wantUp) state = sw.Elapsed.TotalMilliseconds;
                        bool good = wantUp ? Seen() == 6 : Low() && Seen() == 0;
                        if (state >= 0 && good && ok < 0) ok = sw.Elapsed.TotalMilliseconds; else if (ok >= 0 && !good) lost++;
                        Thread.Sleep(5);
                    }
                    if (state < 0 || ok < 0) { bad++; Console.WriteLine($"  étape {i} ({(wantUp ? "montrer" : "revenir")}): état {state:F0} ms, zones {ok:F0} ms, vues {Seen()}/6, relevé={Up()}"); } else (wantUp ? show : back).Add(ok - state);
                    if (lost > 0) { flick++; Console.WriteLine($"  étape {i}: {lost} mesure(s) incorrecte(s) après stabilisation"); }
                }
                Console.WriteLine($"montrer: {show.Count}/{cycles} réussis, zones visibles au plus {show.DefaultIfEmpty(-1).Max():F0} ms après la levée du bureau (moyenne {show.DefaultIfEmpty(-1).Average():F0})");
                Console.WriteLine($"revenir: {back.Count}/{cycles} réussis, zones sous l'application au plus {back.DefaultIfEmpty(-1).Max():F0} ms après (moyenne {back.DefaultIfEmpty(-1).Average():F0}); instabilités {flick}");
                // Une application ouverte pendant que le bureau est montré doit passer devant les zones.
                shell.ToggleDesktop(); Thread.Sleep(1200); bool upBefore = Up() && Seen() == 6;
                using var c2 = Process.Start(new ProcessStartInfo(Environment.ProcessPath!, "cover 20 20 1700 900") { UseShellExecute = false, RedirectStandardOutput = true })!;
                c2.StandardOutput.ReadLine(); Thread.Sleep(2500); int s2 = Seen(); if (!upBefore || s2 != 0) bad++;
                Console.WriteLine($"application ouverte pendant « montrer le bureau »: valide={upBefore}, zones encore devant elle {s2}/6 (0 attendu), bureau relevé={Up()}"); c2.Kill(); Thread.Sleep(500);
                if (Up()) { shell.ToggleDesktop(); Thread.Sleep(800); }
                Console.WriteLine($"fin: fenêtres (ouvertes, réduites) = {Diag.Apps()}, bureau relevé={Up()}"); code = bad == 0 && flick == 0 ? 0 : 1;
            }
            catch (Exception e) { Console.WriteLine(e); }
            finally { try { cover?.Kill(); } catch { } app.Dispatcher.Invoke(app.Shutdown); }
        }); t.SetApartmentState(ApartmentState.STA); t.Start(); app.Run(); return code;
    }
}
