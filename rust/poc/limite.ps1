# Dans la VM : place les tests dans un Job plafonné du processeur, puis lance le script demandé.
param($Name)
Add-Type -TypeDefinition @'
using System; using System.ComponentModel; using System.Runtime.InteropServices;
public static class Job { [DllImport("kernel32")] static extern IntPtr CreateJobObject(IntPtr a, string n); [DllImport("kernel32", SetLastError=true)] static extern bool SetInformationJobObject(IntPtr j, int c, ref ulong i, int l); [DllImport("kernel32", SetLastError=true)] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);
  public static void Cap(int percent) { var j = CreateJobObject(IntPtr.Zero, null); ulong v = 5UL | ((ulong)(percent * 100) << 32); if (!SetInformationJobObject(j, 15, ref v, 8) || !AssignProcessToJobObject(j, (IntPtr)(-1))) throw new Win32Exception(); } }
'@
[Job]::Cap(22)   # marge pour Windows lui-même : le total de la VM reste sous 30 %
function Say($t) { $t | Out-String -Width 400 | ForEach-Object { [IO.File]::AppendAllText('C:\out\resultat.txt', $_, [Text.UTF8Encoding]::new($false)) } }
function Shot($f) { Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object Drawing.Bitmap $b.Width, $b.Height; $g = [Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("C:\out\$f"); $g.Dispose(); $i.Dispose() }
try { . "C:\guest\$Name" } catch { Say "ERREUR : $_ $($_.ScriptStackTrace)" }
