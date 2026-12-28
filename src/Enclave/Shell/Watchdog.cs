using System.Diagnostics;
namespace Enclave.Shell;

/// <summary>Petit processus qui réaffiche les icônes natives si l'application disparaît sans l'avoir fait.</summary>
static class Watchdog
{
    static Process? _p;
    public static void Start(string dir)
    {
        if (_p is { HasExited: false }) return;
        var i = new ProcessStartInfo(Environment.ProcessPath!) { UseShellExecute = false, CreateNoWindow = true }; foreach (var a in new[] { "--watchdog", Environment.ProcessId.ToString(), dir }) i.ArgumentList.Add(a);
        _p = Process.Start(i);
    }
    public static int Run(int pid, string dir)
    {
        try { using var p = Process.GetProcessById(pid); p.WaitForExit(); } catch (ArgumentException) { } // déjà terminé
        var marker = Path.Combine(dir, "icones-masquees"); if (File.Exists(marker) && Desktop.SetIcons(true, 120)) File.Delete(marker);
        return 0;
    }
}
