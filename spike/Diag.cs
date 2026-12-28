using System.Diagnostics;
using System.Runtime.InteropServices;
namespace Spike;
static class Diag
{
    [DllImport("user32")] static extern bool IsIconic(IntPtr h);
    [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int s);
    /// Fenêtres d'application, sans leur titre : (visibles, réduites).
    public static (int open, int min) Apps()
    {
        int o = 0, m = 0;
        N.EnumWindows((h, _) =>
        {
            long ex = N.GetWindowLongPtr(h, -20), st = N.GetWindowLongPtr(h, -16);
            DwmGetWindowAttribute(h, 14, out int cloaked, 4);
            if (N.IsWindowVisible(h) && cloaked == 0 && (ex & 0x80) == 0 && (st & 0xC00000) == 0xC00000 && N.Class(h) is not ("Progman" or "WorkerW")) { if (IsIconic(h)) m++; else o++; }
            return true;
        }, 0);
        return (o, m);
    }
    public static int Toggle()
    {
        dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application")!)!;
        var s = new System.Windows.Window { WindowStyle = System.Windows.WindowStyle.None, ShowInTaskbar = false }; IntPtr h = new System.Windows.Interop.WindowInteropHelper(s).EnsureHandle();
        N.SetWindowLongPtr(h, -20, N.GetWindowLongPtr(h, -20) | 0x80); N.SetWindowPos(h, N.BOTTOM, 0, 0, 0, 0, 0x13);
        void Say(string w) => Console.WriteLine($"{w,-22} fenêtres ouvertes={Apps().open} réduites={Apps().min} premier plan={N.Class(N.GetForegroundWindow())} bureau relevé={N.Above(N.Host(), h)}");
        Say("départ");
        for (int i = 1; i <= 4; i++) { shell.ToggleDesktop(); Thread.Sleep(200); Say($"bascule {i} +0,2 s"); Thread.Sleep(1800); Say($"bascule {i} +2 s"); }
        return 0;
    }
}
