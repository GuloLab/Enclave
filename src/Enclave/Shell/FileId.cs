using System.Buffers;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
namespace Enclave.Shell;

/// <summary>Identifiant que Windows donne à un fichier ou à un dossier sur son disque. Il survit à un renommage et à un déplacement sur ce disque.</summary>
public static unsafe class FileId
{
    [StructLayout(LayoutKind.Sequential)] struct Wanted { public uint Size, Type; public fixed byte Id[16]; }
    const uint Quiet = 0x02200000; // dossiers compris, sans suivre un lien ni télécharger un fichier en ligne

    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern SafeFileHandle CreateFile(string path, uint access, uint share, IntPtr sa, uint how, uint flags, IntPtr like);
    [DllImport("kernel32")] static extern SafeFileHandle OpenFileById(SafeFileHandle volume, Wanted* id, uint access, uint share, IntPtr sa, uint flags);
    [DllImport("kernel32")] static extern bool GetFileInformationByHandleEx(SafeFileHandle h, int what, byte* data, uint size);
    [DllImport("kernel32", EntryPoint = "GetVolumeInformationByHandleW")] static extern bool GetVolumeInformationByHandle(SafeFileHandle h, IntPtr name, uint n, IntPtr serial, IntPtr max, out uint flags, IntPtr system, uint m);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern uint GetFinalPathNameByHandle(SafeFileHandle h, [Out] char[] path, uint n, uint flags);

    /// <returns>Disque puis fichier, en hexadécimal. Nul pour un partage réseau ou un disque qui ne sait pas rouvrir un fichier par son identifiant, comme une clé en FAT.</returns>
    public static string? Of(string path)
    {
        if (path is not [_, ':', '\\', ..]) return null;
        using var h = CreateFile(@"\\?\" + path, 0, 7, 0, 3, Quiet, 0); return Read(h);
    }
    static string? Read(SafeFileHandle h)
    {
        byte* b = stackalloc byte[24]; // FILE_ID_INFO : 8 octets pour le disque, 16 pour le fichier
        return !h.IsInvalid && GetVolumeInformationByHandle(h, 0, 0, 0, 0, out var can, 0, 0) && (can & 0x01000000) != 0 && GetFileInformationByHandleEx(h, 18, b, 24) ? Convert.ToHexString(new ReadOnlySpan<byte>(b, 24)) : null;
    }
    /// <summary>Cherche où est passé un fichier.</summary>
    /// <param name="was">Son ancien chemin : seul ce disque est regardé.</param>
    /// <returns>Nul s'il n'existe plus, s'il est dans la Corbeille ou s'il a changé de disque.</returns>
    public static string? Find(string id, string was)
    {
        byte* b = stackalloc byte[24]; if (id is not { Length: 48 } || was is not [_, ':', '\\', ..] || Convert.FromHexString(id, new Span<byte>(b, 24), out _, out _) != OperationStatus.Done) return null;
        var root = was[..3]; using var volume = CreateFile(@"\\?\" + root, 0, 7, 0, 3, Quiet, 0); if (Read(volume) is not { } v || !id.StartsWith(v[..16], StringComparison.Ordinal)) return null;
        var w = new Wanted { Size = 24, Type = 2 }; Buffer.MemoryCopy(b + 8, w.Id, 16, 16); using var h = OpenFileById(volume, &w, 0, 7, 0, Quiet); if (h.IsInvalid) return null;
        var buf = new char[32768]; uint n = GetFinalPathNameByHandle(h, buf, (uint)buf.Length, 0); var path = new string(buf, 0, (int)Math.Min(n, (uint)buf.Length));
        return path.StartsWith(@"\\?\" + root, StringComparison.OrdinalIgnoreCase) && path[7..] is not ['$', ..] ? path[4..] : null; // $Recycle.Bin, $Extend\$Deleted : effacé
    }
}
