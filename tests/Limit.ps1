# Machine réelle : exécute une commande (compilation, tests de logique) plafonnée à 30 % du processeur et de la mémoire.
# Exemple : .\tests\Limit.ps1 dotnet build
Add-Type -TypeDefinition @'
using System; using System.ComponentModel; using System.Runtime.InteropServices;
public static class HostJob { [DllImport("kernel32")] static extern IntPtr CreateJobObject(IntPtr a, string n); [DllImport("kernel32", SetLastError=true)] static extern bool SetInformationJobObject(IntPtr j, int c, IntPtr i, int l); [DllImport("kernel32", SetLastError=true)] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);
  public static void Cap(int percent, long bytes) { var j = CreateJobObject(IntPtr.Zero, null); var m = Marshal.AllocHGlobal(144); for (int k = 0; k < 144; k += 8) Marshal.WriteInt64(m, k, 0);
    Marshal.WriteInt64(m, 5 | ((long)(percent * 100) << 32)); bool ok = SetInformationJobObject(j, 15, m, 8); Marshal.WriteInt64(m, 0);
    Marshal.WriteInt32(m, 16, 0x200); Marshal.WriteInt64(m, 120, bytes); ok &= SetInformationJobObject(j, 9, m, 144); if (!ok || !AssignProcessToJobObject(j, (IntPtr)(-1))) throw new Win32Exception(); } }
'@
[HostJob]::Cap(30, [long]((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory * 0.3))
$env:MSBUILDDISABLENODEREUSE = '1'; $env:DOTNET_CLI_USE_MSBUILD_SERVER = '0'; $env:UseSharedCompilation = 'false'; $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
$cmd, $rest = $args; & $cmd @rest; exit $LASTEXITCODE
