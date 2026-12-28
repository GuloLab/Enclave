using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
namespace Spike;

static class Control
{
    [DllImport("user32")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32")] static extern bool ShowWindowAsync(IntPtr h, int c);
    [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int s);
    public static List<IntPtr> OpenApps()
    {
        var l = new List<IntPtr>();
        N.EnumWindows((h, _) => { DwmGetWindowAttribute(h, 14, out int c, 4); if (N.IsWindowVisible(h) && c == 0 && !IsIconic(h) && (N.GetWindowLongPtr(h, -20) & 0x80) == 0 && (N.GetWindowLongPtr(h, -16) & 0xC00000) == 0xC00000) l.Add(h); return true; }, 0);
        return l;
    }
    public static void Reopen(List<IntPtr> l) { foreach (var h in Enumerable.Reverse(l)) if (IsIconic(h)) ShowWindowAsync(h, 9); }

    /// Taux d'échec de la bascule elle-même, avec ou sans zones.
    public static int Run(bool withZones, int cycles, int stepMs)
    {
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; var zones = new List<Zone>(); Anchor? an = null; var open = OpenApps();
        if (withZones)
        {
            var mon = Wall.Monitors(true).First(m => m.R.L == 0 && m.R.T == 0);
            for (int i = 0; i < 6; i++) { int x = 60 + i % 3 * 520, y = 80 + i / 3 * 360; var r = new RECT { L = x, T = y, R = x + 480, B = y + 320 }; zones.Add(new Zone($"Zone {i + 1}", r, Wall.Slice(mon, r))); }
            zones.ForEach(z => z.Show()); an = new Anchor(zones);
        }
        var sent = new Window { WindowStyle = WindowStyle.None, ShowInTaskbar = false }; var sh = new WindowInteropHelper(sent).EnsureHandle();
        N.SetWindowLongPtr(sh, -20, N.GetWindowLongPtr(sh, -20) | 0x80); N.SetWindowPos(sh, N.BOTTOM, 0, 0, 0, 0, 0x13);
        var t = new Thread(() =>
        {
            Process? cover = null;
            try
            {
                dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application")!)!;
                cover = Process.Start(new ProcessStartInfo(Environment.ProcessPath!, "cover 20 20 1700 900") { UseShellExecute = false, RedirectStandardOutput = true })!; cover.StandardOutput.ReadLine(); Thread.Sleep(800);
                bool Up() => N.Above(N.Host(), sh); int fail = 0, never = 0, lost = 0; IntPtr ch = 0; for (int k = 0; k < 50 && ch == 0; k++) { cover.Refresh(); ch = cover.MainWindowHandle; if (ch == 0) Thread.Sleep(100); }
                for (int i = 0; i < cycles * 2; i++)
                {
                    if (!Up() && IsIconic(ch)) { lost++; ShowWindowAsync(ch, 9); Thread.Sleep(500); }
                    bool was = Up(); shell.ToggleDesktop(); Thread.Sleep(stepMs);
                    if (Up() == was)
                    {
                        fail++; int waited = 0; while (Up() == was && waited < 3000) { Thread.Sleep(50); waited += 50; }
                        if (Up() == was) never++;
                        Console.WriteLine($"  étape {i}: pas de changement (relevé={was}); {(Up() == was ? "toujours pas après 3 s" : $"changé {waited} ms plus tard")}; premier plan={N.Class(N.GetForegroundWindow())}; fenêtre témoin réduite={IsIconic(ch)}");
                    }
                }
                Console.WriteLine($"zones={withZones}: {cycles * 2} bascules, pas de {stepMs} ms, {fail} sans effet dont {never} définitives ; {lost} fois, Windows n'avait pas rouvert la fenêtre témoin");
                if (Up()) { shell.ToggleDesktop(); Thread.Sleep(800); }
            }
            catch (Exception e) { Console.WriteLine(e); }
            finally { try { cover?.Kill(); } catch { } Reopen(open); app.Dispatcher.Invoke(app.Shutdown); }
        }); t.SetApartmentState(ApartmentState.STA); t.Start(); app.Run(); return 0;
    }
}
