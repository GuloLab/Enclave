using System.Runtime.InteropServices;
namespace Enclave.Shell;

// Interfaces du Shell. L'ordre des méthodes est celui des tables virtuelles : ne rien réordonner.

[ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellItem
{
    [PreserveSig] int BindToHandler(IntPtr bc, in Guid bhid, in Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object? o);
    void GetParent(out IShellItem p);
    [PreserveSig] int GetDisplayName(uint sigdn, [MarshalAs(UnmanagedType.LPWStr)] out string? name);
    [PreserveSig] int GetAttributes(uint mask, out uint attr);
    [PreserveSig] int Compare(IShellItem o, uint hint, out int order);
}
[StructLayout(LayoutKind.Sequential)] struct PROPERTYKEY { public Guid Set; public uint Id; }
[ComImport, Guid("7E9FB0D3-919F-4307-AB2E-9B1860310C93"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellItem2
{
    void M1(); void M2(); void M3(); void M4(); void M5(); void M6(); void M7(); void M8(); void M9(); void M10(); void M11(); void M12(); void M13(); void M14();
    [PreserveSig] int GetString(in PROPERTYKEY key, [MarshalAs(UnmanagedType.LPWStr)] out string? value);
}
[ComImport, Guid("B63EA76D-1F85-456F-A19C-48159EFA858B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellItemArray
{
    [PreserveSig] int BindToHandler(IntPtr bc, in Guid bhid, in Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object? o);
    void GetPropertyStore(int f, in Guid iid, out IntPtr o); void GetPropertyDescriptionList(IntPtr k, in Guid iid, out IntPtr o); void GetAttributes(int f, uint mask, out uint a);
    void GetCount(out uint n); void GetItemAt(uint i, out IShellItem item);
}
[ComImport, Guid("70629033-E363-4A28-A567-0DB78006E6D7"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IEnumShellItems { [PreserveSig] int Next(uint n, out IShellItem? item, out uint got); }
[ComImport, Guid("BCC18B79-BA16-442F-80C4-8A59C30C463B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellItemImageFactory { [PreserveSig] int GetImage(SIZE s, uint f, out IntPtr hbm); }

[ComImport, Guid("85CB6900-4D95-11CF-960C-0080C7F4EE85"), InterfaceType(ComInterfaceType.InterfaceIsDual)]
interface IShellWindows
{
    int Count { get; }
    [return: MarshalAs(UnmanagedType.IDispatch)] object Item(object i);
    [return: MarshalAs(UnmanagedType.IUnknown)] object NewEnum();
    int Register([MarshalAs(UnmanagedType.IDispatch)] object p, int hwnd, int cls);
    int RegisterPending(int tid, ref object a, ref object b, int cls);
    void Revoke(int c); void OnNavigate(int c, ref object l); void OnActivated(int c, bool a);
    [return: MarshalAs(UnmanagedType.IDispatch)] object? FindWindowSW(ref object loc, ref object root, int cls, out int hwnd, int opt);
}
[ComImport, Guid("6D5140C1-7436-11CE-8034-00AA006009FA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IServiceProviderCom { void QueryService(in Guid sid, in Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[ComImport, Guid("000214E2-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellBrowser
{
    void GetWindow(out IntPtr h); void Help(bool b); void M1(); void M2(); void M3(); void M4(); void M5(); void M6(); void M7(); void M8(); void M9(); void M10();
    void QueryActiveShellView([MarshalAs(UnmanagedType.IUnknown)] out object view);
}
[ComImport, Guid("1AF3A467-214F-4298-908E-06B03E0B39F9"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IFolderView2
{
    void GetCurrentViewMode(out uint m); void SetCurrentViewMode(uint m);
    void GetFolder(in Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object o);
    void Item(int i, out IntPtr pidl); void ItemCount(uint f, out int n);
    [PreserveSig] int Items(uint f, in Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object? o);
    void M1(); void M2(); void M3(); void M4(); void M5(); void M6(); void M7(); void M8(); void M9(); void M10(); void M11(); void M12(); void M13(); void M14(); void M15();
    void SetCurrentFolderFlags(uint mask, uint flags); void GetCurrentFolderFlags(out uint flags);
}

[ComImport, Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IDesktopWallpaper
{
    void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? m, [MarshalAs(UnmanagedType.LPWStr)] string w);
    [PreserveSig] int GetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? m, [MarshalAs(UnmanagedType.LPWStr)] out string? w);
    void GetMonitorDevicePathAt(uint i, [MarshalAs(UnmanagedType.LPWStr)] out string id); void GetMonitorDevicePathCount(out uint n);
    [PreserveSig] int GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)] string m, out RECT r);
    void SetBackgroundColor(uint c); void GetBackgroundColor(out uint c); void SetPosition(int p); void GetPosition(out int p);
}

[ComImport, Guid("947AAB5F-0A5C-4C13-B4D6-4BF7836FC9F8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IFileOperation
{
    void Advise(IFileOperationProgressSink s, out uint cookie); void Unadvise(uint cookie); void SetOperationFlags(uint f);
    void SetProgressMessage([MarshalAs(UnmanagedType.LPWStr)] string m); void SetProgressDialog(IntPtr d); void SetProperties(IntPtr p); void SetOwnerWindow(IntPtr h);
    void ApplyPropertiesToItem(IShellItem i); void ApplyPropertiesToItems([MarshalAs(UnmanagedType.IUnknown)] object i);
    void RenameItem(IShellItem i, [MarshalAs(UnmanagedType.LPWStr)] string name, IntPtr sink); void RenameItems([MarshalAs(UnmanagedType.IUnknown)] object i, [MarshalAs(UnmanagedType.LPWStr)] string name);
    void MoveItem(IShellItem i, IShellItem dest, [MarshalAs(UnmanagedType.LPWStr)] string? name, IntPtr sink); void MoveItems([MarshalAs(UnmanagedType.IUnknown)] object i, IShellItem dest);
    void CopyItem(IShellItem i, IShellItem dest, [MarshalAs(UnmanagedType.LPWStr)] string? name, IntPtr sink); void CopyItems([MarshalAs(UnmanagedType.IUnknown)] object i, IShellItem dest);
    void DeleteItem(IShellItem i, IntPtr sink); void DeleteItems([MarshalAs(UnmanagedType.IUnknown)] object i);
    void NewItem(IShellItem dest, uint attr, [MarshalAs(UnmanagedType.LPWStr)] string name, [MarshalAs(UnmanagedType.LPWStr)] string? template, IntPtr sink);
    [PreserveSig] int PerformOperations(); void GetAnyOperationsAborted(out bool aborted);
}
[ComImport, Guid("04B0F1A7-9490-44BC-96E1-4296A31252E2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IFileOperationProgressSink
{
    void StartOperations(); void FinishOperations(int hr);
    void PreRenameItem(uint f, IShellItem i, [MarshalAs(UnmanagedType.LPWStr)] string? n); void PostRenameItem(uint f, IShellItem i, [MarshalAs(UnmanagedType.LPWStr)] string? n, int hr, IShellItem? made);
    void PreMoveItem(uint f, IShellItem i, IShellItem d, [MarshalAs(UnmanagedType.LPWStr)] string? n); void PostMoveItem(uint f, IShellItem i, IShellItem d, [MarshalAs(UnmanagedType.LPWStr)] string? n, int hr, IShellItem? made);
    void PreCopyItem(uint f, IShellItem i, IShellItem d, [MarshalAs(UnmanagedType.LPWStr)] string? n); void PostCopyItem(uint f, IShellItem i, IShellItem d, [MarshalAs(UnmanagedType.LPWStr)] string? n, int hr, IShellItem? made);
    void PreDeleteItem(uint f, IShellItem i); void PostDeleteItem(uint f, IShellItem i, int hr, IShellItem? made);
    void PreNewItem(uint f, IShellItem d, [MarshalAs(UnmanagedType.LPWStr)] string? n); void PostNewItem(uint f, IShellItem d, [MarshalAs(UnmanagedType.LPWStr)] string? n, [MarshalAs(UnmanagedType.LPWStr)] string? t, uint a, int hr, IShellItem? made);
    void UpdateProgress(uint total, uint done); void ResetTimer(); void PauseTimer(); void ResumeTimer();
}

[ComImport, Guid("000214F4-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IContextMenu2
{
    [PreserveSig] int QueryContextMenu(IntPtr m, uint i, uint first, uint last, uint f);
    [PreserveSig] int InvokeCommand(ref CMINVOKECOMMANDINFOEX i);
    [PreserveSig] unsafe int GetCommandString(IntPtr id, uint f, IntPtr r, char* s, uint n);
    [PreserveSig] int HandleMenuMsg(uint m, IntPtr w, IntPtr l);
}
[StructLayout(LayoutKind.Sequential)]
struct CMINVOKECOMMANDINFOEX
{
    public int Size; public uint Mask; public IntPtr Hwnd, Verb, Params, Dir; public int Show; public uint HotKey; public IntPtr Icon, Title, VerbW, ParamsW, DirW, TitleW; public POINT Point;
}

static class Clsid
{
    public static T New<T>(string clsid) where T : class => (T)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid(clsid))!)!;
    public static readonly Guid EnumItems = new("94F60519-2850-4924-AA5A-D15E84868039"), UIObject = new("3981E225-F559-11D3-8E3A-00C04F6837D5");
    public static IShellItem Item(string parsing) { Native.SHCreateItemFromParsingName(parsing, 0, typeof(IShellItem).GUID, out var o); return (IShellItem)o; }
}
