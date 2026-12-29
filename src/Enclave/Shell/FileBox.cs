using System.Diagnostics;
using Microsoft.Win32;
namespace Enclave.Shell;

/// <summary>Boîte Ouvrir, Enregistrer ou Choisir un dossier d'un autre logiciel. Aucun code n'y est injecté : seulement les messages qu'enverraient la souris et le clavier.</summary>
static class FileBox
{
    static readonly uint Try = Native.RegisterWindowMessage("Enclave.Essai");
    public static bool Is(IntPtr h) => Native.Class(h) == "#32770" && Native.Pid(h) != Environment.ProcessId && (Address(h) != 0 || (Name(h) != 0 && Find(h, k => Native.Class(k) == "SHELLDLL_DefView") != 0))
        && Native.PostMessage(h, Try, 0, 0); // Windows le refuse si ce logiciel tourne en administrateur et pas Enclave : rien ne marcherait
    static IntPtr Find(IntPtr top, Func<IntPtr, bool> ok) { IntPtr r = 0; Native.EnumChildWindows(top, (k, _) => { if (!ok(k)) return true; r = k; return false; }, 0); return r; }
    /// <summary>Barre d'adresse ; 0 dans une boîte d'avant Windows Vista.</summary>
    static IntPtr Address(IntPtr h) => Find(h, k => Native.Class(k) == "ToolbarWindow32" && Native.Class(Native.GetParent(k)) == "Breadcrumb Parent");
    /// <summary>Champ de la barre d'adresse, visible seulement pendant la saisie.</summary>
    static IntPtr Typing(IntPtr h) => Find(h, k => Native.Class(k) == "Edit" && Native.GetDlgCtrlID(Native.GetParent(k)) == 41477 && Native.IsWindowVisible(k));
    /// <summary>Champ du nom : Enregistrer, Ouvrir ou Choisir un dossier.</summary>
    static IntPtr Name(IntPtr h) => Find(h, k => Native.Class(k) == "Edit" && Native.GetDlgCtrlID(k) is 1001 or 1148 or 1152);

    /// <summary>Montre un dossier dans la boîte. Le nom tapé reste, et rien n'est validé. À appeler hors du fil de l'interface.</summary>
    /// <returns>Faux si le dossier manque ou si la boîte ne répond pas.</returns>
    public static bool Go(IntPtr h, string folder)
    {
        if (!Directory.Exists(folder)) return false;
        if (Address(h) is var bar && bar != 0)
        {
            // Par la barre d'adresse et jamais par le champ du nom : la boîte Enregistrer ignore un texte posé là, puis valide l'ancien nom.
            Native.GetClientRect(bar, out var r); IntPtr at = (r.B / 2 << 16) | Math.Max(0, r.R - 3); Native.PostMessage(bar, 0x201, 1, at); Native.PostMessage(bar, 0x202, 0, at); // clic dans le vide, à droite du chemin
            var field = Until(() => Typing(h), 500); if (field == 0) { Native.PostMessage(bar, 0x100, 0x73, 1); field = Until(() => Typing(h), 500); } // F4, si la barre est pleine
            if (field == 0 || !Write(field, folder)) return false;
            Native.PostMessage(field, 0x100, 13, 0x1C0001); bool done = Until(() => Typing(h) == 0 ? 1 : 0, 5000) != 0;
            Native.PostMessage(h, 0x28, Name(h), 1); return done; // le clavier revient au nom du fichier
        }
        var name = Name(h); var was = Native.Text(name); if (!Write(name, folder.TrimEnd('\\') + "\\")) return false;
        bool ok = Native.Send(h, 0x111, 1, 0); Write(name, was); return ok; // « OK » sur un dossier l'ouvre ; ici, le champ est relu à ce moment-là
    }
    const string Typed = @"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths"; static readonly Dictionary<IntPtr, HashSet<string>> Used = [];
    /// <summary>À sa fermeture, la boîte note dans l'historique de l'Explorateur les adresses qu'Enclave y a écrites, comme si on les avait tapées. Celles qui n'y étaient pas déjà en sont retirées.</summary>
    // ponytail: rien n'est retiré si Enclave se ferme avant la boîte ; garder la liste sur le disque si cela compte un jour.
    public static async void Forget(IntPtr h, string folder)
    {
        if (Used.TryGetValue(h, out var ours)) { ours.Add(folder); return; }
        Used[h] = ours = new(StringComparer.OrdinalIgnoreCase) { folder }; var before = History(); uint pid = Native.Pid(h);
        while (Native.IsWindow(h) && Native.Pid(h) == pid) await Task.Delay(300);
        Used.Remove(h);
        for (int i = 0; i < 30; i++, await Task.Delay(100))
        {
            var now = History(); var keep = now.Where(p => !ours.Contains(p) || before.Contains(p, StringComparer.OrdinalIgnoreCase)).ToList(); if (keep.Count == now.Count) continue;
            using var k = Registry.CurrentUser.OpenSubKey(Typed, true); if (k is null) return;
            for (int n = 1; n <= now.Count; n++) if (n <= keep.Count) k.SetValue($"url{n}", keep[n - 1]); else k.DeleteValue($"url{n}", false);
            return;
        }
    }
    static List<string> History() { using var k = Registry.CurrentUser.OpenSubKey(Typed); var l = new List<string>(); while (k?.GetValue($"url{l.Count + 1}") is string s) l.Add(s); return l; }
    static bool Write(IntPtr field, string text) => Native.Send(field, 12, 0, text) && Native.Text(field) == text;
    static IntPtr Until(Func<IntPtr> look, int ms) { for (var t = Stopwatch.StartNew(); ; Thread.Sleep(10)) if (look() is var r && (r != 0 || t.ElapsedMilliseconds > ms)) return r; }
}
