using System.Security.Cryptography;
using System.Text;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Enclave.Core;
using Enclave.Shell;
namespace Enclave.UI;

static class App
{
    [STAThread]
    static int Main(string[] args)
    {
        if (args is ["--shell-host", var parent]) return MenuHost.Run(int.Parse(parent));
        if (args is ["--watchdog", var pid, var where]) return Watchdog.Run(int.Parse(pid), where);
        string? Option(string name) => Array.IndexOf(args, name) is >= 0 and var i && i + 1 < args.Length ? Path.GetFullPath(args[i + 1]) : null;
        var dir = Option("--config") ?? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Enclave"); var root = Option("--desktop-root");
        if (root != null && !Directory.Exists(root)) return 2;

        // Une seule instance par configuration : un second lancement ouvre les réglages de la première.
        var id = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(dir.ToUpperInvariant())))[..16];
        using var wake = new EventWaitHandle(false, EventResetMode.AutoReset, $@"Local\Enclave-{id}", out bool first); if (!first) { wake.Set(); return 0; }

        var store = new Store(dir); var load = Task.Run(store.Load); // pendant que WPF démarre
        RenderOptions.ProcessRenderMode = RenderMode.SoftwareOnly; // 88 Mo au lieu de 190 : mesuré en phase 0
        // La première fenêtre attend le moteur de rendu de WPF : 130 ms d'ordinaire, jusqu'à 900. Une fenêtre invisible le lance à côté.
        var engine = new ShellThread("Enclave rendu", () => new HwndSource(new HwndSourceParameters("Enclave.Rendu") { ParentWindow = -3, WindowStyle = 0 }));
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        foreach (var x in new[] { "ThemeTokens", "Styles" }) app.Resources.MergedDictionaries.Add(new ResourceDictionary { Source = new Uri($"/Enclave;component/UI/{x}.xaml", UriKind.Relative) });
        app.DispatcherUnhandledException += (_, e) => { Log(dir, e.Exception); e.Handled = true; };
        AppDomain.CurrentDomain.UnhandledException += (_, e) => Log(dir, e.ExceptionObject);
        Session s;
        try { s = new(store, load, root); }
        catch (InvalidDataException) { MessageBox.Show(L.T("AllBroken", dir), "Enclave", MessageBoxButton.OK, MessageBoxImage.None); return 1; }
        engine.Queue.BeginInvokeShutdown(DispatcherPriority.Background); // pas avant : le moteur s'arrête avec son dernier utilisateur
        var listen = ThreadPool.RegisterWaitForSingleObject(wake, (_, _) => app.Dispatcher.BeginInvoke(s.OpenSettings), null, -1, false);
        app.SessionEnding += (_, _) => app.Shutdown(); app.Exit += (_, _) => { listen.Unregister(null); s.Dispose(); };
        return app.Run();
    }
    static void Log(string dir, object e)
    {
        try { var f = Path.Combine(dir, "erreurs.log"); Directory.CreateDirectory(dir); if (File.Exists(f) && new FileInfo(f).Length > 1_000_000) File.Delete(f); File.AppendAllText(f, $"{DateTime.Now:yyyy-MM-dd HH:mm:ss} {e}\n\n"); } catch (IOException) { }
    }
}
