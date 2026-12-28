using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Windows.Interop;
using System.Windows.Threading;
namespace Enclave.Shell;

/// <param name="Extra">Entrées ajoutées par Enclave à la fin du menu.</param>
sealed record MenuRequest(int X, int Y, bool Extended, string[] Keys, string[] Extra);

/// <summary>Côté application : demande un menu à l'hôte, démarré au premier besoin et arrêté après 2 min sans usage.</summary>
sealed class MenuClient : IDisposable
{
    Process? _p; readonly DispatcherTimer _idle; bool _busy;
    public int? HostId => _p is { HasExited: false } ? _p.Id : null;
    public MenuClient() { _idle = new() { Interval = TimeSpan.FromMinutes(2) }; _idle.Tick += (_, _) => { if (!_busy) Stop(); }; }

    /// <returns>« rename », « delete » ou « extra » suivi d'un numéro si Enclave doit s'en charger, sinon vide. Nul si l'hôte a planté.</returns>
    public async Task<string?> Show(MenuRequest r)
    {
        if (_busy) return "";
        _busy = true; _idle.Stop();
        try
        {
            if (_p is null || _p.HasExited)
                _p = Process.Start(new ProcessStartInfo(Environment.ProcessPath!, $"--shell-host {Environment.ProcessId}") { UseShellExecute = false, RedirectStandardInput = true, RedirectStandardOutput = true, StandardInputEncoding = System.Text.Encoding.UTF8, StandardOutputEncoding = System.Text.Encoding.UTF8, CreateNoWindow = true })!;
            Native.AllowSetForegroundWindow(_p.Id);
            await _p.StandardInput.WriteLineAsync(JsonSerializer.Serialize(r)); await _p.StandardInput.FlushAsync();
            return await _p.StandardOutput.ReadLineAsync();
        }
        catch (IOException) { return null; }
        finally { _busy = false; _idle.Start(); }
    }
    void Stop() { _idle.Stop(); try { _p?.StandardInput.Close(); } catch (IOException) { } _p?.Dispose(); _p = null; }
    public void Dispose() => Stop();
}

/// <summary>Processus séparé : les extensions de menu des autres logiciels s'exécutent ici, jamais dans Enclave.</summary>
static class MenuHost
{
    static IContextMenu2? _menu;

    public static int Run(int parent)
    {
        var w = new HwndSource(new HwndSourceParameters("Enclave.Menu") { WindowStyle = unchecked((int)0x80000000), ExtendedWindowStyle = Native.EX_TOOLWINDOW, Width = 1, Height = 1, PositionX = -32000, PositionY = -32000 });
        w.AddHook((IntPtr h, int m, IntPtr a, IntPtr b, ref bool handled) => { if (_menu != null && (m is 0x117 or 0x2B or 0x2C or 0x120)) { _menu.HandleMenuMsg((uint)m, a, b); handled = m != 0x117; } return 0; });
        var ui = Dispatcher.CurrentDispatcher; var input = new StreamReader(Console.OpenStandardInput(), new System.Text.UTF8Encoding(false)); var output = new StreamWriter(Console.OpenStandardOutput(), new System.Text.UTF8Encoding(false)) { AutoFlush = true };
        new Thread(() =>
        {
            while (input.ReadLine() is { } line)
            {
                var r = JsonSerializer.Deserialize<MenuRequest>(line.TrimStart('\uFEFF'))!;
                output.WriteLine(ui.Invoke(() => { try { return Show(w.Handle, r, parent); } catch (Exception e) when (e is COMException or InvalidCastException or ArgumentException) { return "!" + e.Message; } finally { _menu = null; } }));
            }
            ui.InvokeShutdown(); // l'application est partie
        }) { IsBackground = true }.Start();
        Dispatcher.Run(); return 0;
    }

    static unsafe string Show(IntPtr hwnd, MenuRequest r, int parent)
    {
        var pidls = new List<IntPtr>(); IntPtr menu = 0;
        try
        {
            foreach (var k in r.Keys) if (Native.SHParseDisplayName(k, 0, out var p, 0, out _) >= 0) pidls.Add(p);
            if (pidls.Count == 0) return "";
            Native.SHCreateShellItemArrayFromIDLists((uint)pidls.Count, [.. pidls], out var o);
            if (((IShellItemArray)o).BindToHandler(0, Clsid.UIObject, new Guid("000214E4-0000-0000-C000-000000000046"), out var cm) is var hr && hr < 0 || cm is not IContextMenu2 c) throw new COMException(null, hr);
            menu = Native.CreatePopupMenu(); c.QueryContextMenu(menu, 0, 1, 0x7FFF, 0x10u | (r.Extended ? 0x100u : 0)); _menu = c; // CMF_CANRENAME, CMF_EXTENDEDVERBS
            if (r.Extra.Length > 0) Native.AppendMenu(menu, 0x800, 0, null); for (int n = 0; n < r.Extra.Length; n++) Native.AppendMenu(menu, 0, 0x8000 + n, r.Extra[n]);
            var before = Native.GetForegroundWindow(); Native.SetForegroundWindow(hwnd);
            int id = Native.TrackPopupMenuEx(menu, 0x100 | 2, r.X, r.Y, hwnd, 0); Native.PostMessage(hwnd, 0, 0, 0);
            // Rend le clavier à la zone, sauf si une commande de Windows va ouvrir sa propre fenêtre.
            void Back() { Native.AllowSetForegroundWindow(parent); if (Native.GetForegroundWindow() == hwnd) Native.SetForegroundWindow(before); }
            if (id == 0 || id >= 0x8000) Back();
            if (id == 0) return ""; if (id >= 0x8000) return $"extra{id - 0x8000}";
            char* s = stackalloc char[128]; s[0] = '\0'; var verb = c.GetCommandString(id - 1, 4, 0, s, 128) >= 0 ? new string(s).ToLowerInvariant() : "";
            if (verb is "rename" or "delete") { Back(); return verb; }
            var i = new CMINVOKECOMMANDINFOEX { Size = Marshal.SizeOf<CMINVOKECOMMANDINFOEX>(), Mask = 0x4000 | 0x20000000, Hwnd = hwnd, Verb = id - 1, VerbW = id - 1, Show = 1, Point = new() { X = r.X, Y = r.Y } };
            c.InvokeCommand(ref i); if (verb is "copy" or "cut") Native.OleFlushClipboard();
            return "";
        }
        finally { if (menu != 0) Native.DestroyMenu(menu); pidls.ForEach(Marshal.FreeCoTaskMem); }
    }
}
