using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Windows;
namespace Enclave.Shell;

/// <summary>Résultat d'une opération : les couples ancien et nouveau chemin, et comment tout remettre comme avant.</summary>
sealed record Outcome(IReadOnlyList<(string Old, string? New)> Done, Func<bool> Undo);

/// <summary>Vraies opérations de fichiers, par l'Explorateur : mêmes questions, même Corbeille.</summary>
static class Files
{
    enum Kind { Rename, Move, Copy, Delete }
    static readonly Lazy<ShellThread> Worker = new(() => new("Enclave fichiers"));

    public static Task<Outcome> Rename(string path, string name, IntPtr owner) => Run(Kind.Rename, [path], null, name, owner);
    public static Task<Outcome> Move(IReadOnlyList<string> paths, string folder, IntPtr owner) => Run(Kind.Move, paths, folder, null, owner);
    public static Task<Outcome> Copy(IReadOnlyList<string> paths, string folder, IntPtr owner) => Run(Kind.Copy, paths, folder, null, owner);
    public static Task<Outcome> Recycle(IReadOnlyList<string> paths, IntPtr owner) => Run(Kind.Delete, paths, null, null, owner);

    static Task<Outcome> Run(Kind k, IReadOnlyList<string> paths, string? folder, string? name, IntPtr owner) => Worker.Value.Queue.InvokeAsync(() =>
    {
        bool twin = k == Kind.Copy && paths.Any(p => string.Equals(Path.GetDirectoryName(p), folder, StringComparison.OrdinalIgnoreCase)); // copier sur place : « fichier - Copie », comme l'Explorateur
        var done = Perform(owner, op =>
        {
            var dest = folder is null ? null : Clsid.Item(folder);
            foreach (var p in paths)
            {
                var i = Clsid.Item(p);
                switch (k) { case Kind.Rename: op.RenameItem(i, name!, 0); break; case Kind.Move: op.MoveItem(i, dest!, null, 0); break; case Kind.Copy: op.CopyItem(i, dest!, null, 0); break; default: op.DeleteItem(i, 0); break; }
            }
        }, twin ? 8u : 0);
        return new Outcome(done.Select(d => (d.Old, d.New)).ToList(), () => Worker.Value.Queue.Invoke(() => Undo(k, done)));
    }).Task;

    static bool Undo(Kind k, List<Made> done) => done.Count > 0 && Perform(0, op =>
    {
        foreach (var d in done)
            if (d.Item is null) continue;
            else if (k == Kind.Copy) op.DeleteItem(d.Item, 0);
            else if (k == Kind.Rename) op.RenameItem(d.Item, Path.GetFileName(d.Old), 0);
            else op.MoveItem(d.Item, Clsid.Item(Path.GetDirectoryName(d.Old)!), Path.GetFileName(d.Old), 0); // déplacé, ou sorti de la Corbeille
    }).Count == done.Count;

    static List<Made> Perform(IntPtr owner, Action<IFileOperation> fill, uint more = 0)
    {
        const uint allowUndo = 0x40, noConfirmMkdir = 0x200, addUndo = 0x20000000, recycle = 0x80000;
        var op = Clsid.New<IFileOperation>("3AD05575-8857-4850-9277-11B85BDB8E09"); var sink = new Sink();
        op.SetOperationFlags(allowUndo | noConfirmMkdir | addUndo | recycle | more); if (owner != 0) op.SetOwnerWindow(owner);
        op.Advise(sink, out var cookie);
        try { fill(op); op.PerformOperations(); } finally { op.Unadvise(cookie); }
        return sink.Done;
    }

    sealed record Made(string Old, string? New, IShellItem? Item);

    [ComVisible(true)]
    sealed class Sink : IFileOperationProgressSink
    {
        public readonly List<Made> Done = []; string? _old;
        static string? P(IShellItem? i) => i != null && i.GetDisplayName(0x80028000, out var n) >= 0 ? n : null;
        void Before(IShellItem i) => _old = P(i);
        void After(int hr, IShellItem? made) { if (hr >= 0 && _old != null && (hr & 0x7FFFFFFF) != 0x270009) Done.Add(new(_old, P(made), made)); _old = null; } // 0x270009 : ignoré par l'utilisateur
        public void PreRenameItem(uint f, IShellItem i, string? n) => Before(i); public void PostRenameItem(uint f, IShellItem i, string? n, int hr, IShellItem? m) => After(hr, m);
        public void PreMoveItem(uint f, IShellItem i, IShellItem d, string? n) => Before(i); public void PostMoveItem(uint f, IShellItem i, IShellItem d, string? n, int hr, IShellItem? m) => After(hr, m);
        public void PreCopyItem(uint f, IShellItem i, IShellItem d, string? n) => Before(i); public void PostCopyItem(uint f, IShellItem i, IShellItem d, string? n, int hr, IShellItem? m) => After(hr, m);
        public void PreDeleteItem(uint f, IShellItem i) => Before(i); public void PostDeleteItem(uint f, IShellItem i, int hr, IShellItem? m) => After(hr, m);
        public void PreNewItem(uint f, IShellItem d, string? n) { } public void PostNewItem(uint f, IShellItem d, string? n, string? t, uint a, int hr, IShellItem? m) { }
        public void StartOperations() { } public void FinishOperations(int hr) { } public void UpdateProgress(uint t, uint d) { } public void ResetTimer() { } public void PauseTimer() { } public void ResumeTimer() { }
    }

    /// <summary>Ouvre un élément comme un double-clic. Hors du thread d'interface : une cible absente peut prendre 20 s.</summary>
    /// <remarks>Par identifiant, jamais par chemin : pour un chemin sans extension, comme le dossier « Factures », Windows lancerait d'abord Factures.exe posé à côté.</remarks>
    public static void Open(string key) => new Thread(() =>
    {
        int hr = Native.SHParseDisplayName(key, 0, out var id, 0, out _);
        if (hr < 0) { MessageBox.Show($"{key}\n\n{new Win32Exception(hr).Message}", "Enclave"); return; }
        const uint byId = 4, wait = 0x100; // wait : ce thread se termine aussitôt après
        var i = new Native.SHELLEXECUTEINFO { Size = Marshal.SizeOf<Native.SHELLEXECUTEINFO>(), Mask = byId | wait, IdList = id, Directory = Path.GetDirectoryName(key), Show = 1 };
        Native.ShellExecuteEx(ref i); Marshal.FreeCoTaskMem(id); // en cas d'échec, Windows a déjà affiché l'erreur
    }) { IsBackground = true, Name = "Enclave ouverture" }.StartSta();
    static void StartSta(this Thread t) { t.SetApartmentState(ApartmentState.STA); t.Start(); }
}
