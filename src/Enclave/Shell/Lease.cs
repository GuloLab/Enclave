using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
namespace Enclave.Shell;

/// <summary>Surveiller un dossier empêche de renommer ou de supprimer ceux qui le contiennent. Ce verrou opportuniste prévient juste avant : Windows attend alors qu'Enclave lâche le dossier.</summary>
/// <param name="yield">Doit fermer tout ce qui tient encore le dossier.</param>
sealed unsafe class Lease : IDisposable
{
    readonly string _dir; readonly Action _yield; SafeFileHandle? _held; bool _gone;
    public Lease(string dir, Action yield) { _dir = dir; _yield = yield; Ask(); }

    void Ask()
    {
        const uint read = 1, handle = 2;
        lock (_yield)
        {
            if (_gone) return;
            var h = CreateFile(_dir, 1, 7, 0, 3, 0x42000000, 0); if (h.IsInvalid) return; // lire la liste, tout partager, ouvrir un dossier, sans attendre
            _held = h; var io = ThreadPoolBoundHandle.BindHandle(h); var b = (uint*)NativeMemory.AllocZeroed(40); b[0] = 1 | 12 << 16; b[1] = read | handle; b[2] = 1; // REQUEST_OPLOCK_INPUT_BUFFER, puis la réponse à b + 4
            void Free(NativeOverlapped* o) { NativeMemory.Free(b); io.FreeNativeOverlapped(o); io.Dispose(); h.Dispose(); }
            var wait = io.AllocateNativeOverlapped((error, _, o) =>
            {
                bool leave = error == 0 && b[6] == read; if (leave) _yield(); // un dossier parent change de nom
                Free(o); if (error == 0 && !leave) Task.Delay(200).ContinueWith(_ => Ask()); // le contenu a changé, ou vient d'être lu : redemander, sans suivre le rythme d'un téléchargement
            }, null, null);
            if (!DeviceIoControl(h, 0x90240, b, 12, b + 4, 24, null, wait) && Marshal.GetLastPInvokeError() != 997) Free(wait); // disque sans verrous (exFAT) : rien de perdu, le renommage reste refusé
        }
    }
    public void Dispose() { lock (_yield) { _gone = true; _held?.Dispose(); } }

    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern SafeFileHandle CreateFile(string name, uint access, uint share, IntPtr security, uint how, uint flags, IntPtr template);
    [DllImport("kernel32", SetLastError = true)] static extern bool DeviceIoControl(SafeFileHandle h, uint code, void* give, int gives, void* get, int gets, int* got, NativeOverlapped* o);
}
