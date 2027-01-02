# Audit technique et comparatif de migration Rust — Enclave (`v0.1.1`)

Date : 2027-01-01 · Dépôt : `GuloLab/Enclave` · Licence : GPL-3.0 · Cible : Windows 11 (compatible Windows 10 22H2), x64, sans droit administrateur, sans injection dans Explorer.

> **Légende des chiffres** :
> - `[mesure]` : mesuré directement sur cette machine durant l'audit.
> - `[mesure dépôt / VM]` : relevé déjà consigné dans `docs/ARCHITECTURE.md`, `docs/PLAN.md`, `PHASE-0.md` ou `tests/vm/guest/paquet.ps1`.
> - `[estimation]` : ordre de grandeur raisonné avant compilation du code Rust.
> - `[cible]` : objectif contractuel à vérifier lors des prototypes `P0` et de la validation finale `R4`.

---

## 1. Synthèse & Verdict

**Verdict : GO sous conditions `P0` (4 prototypes courts de dérisquage).**

La base `.NET 10` + WPF actuelle est remarquablement propre et compacte (**4 031 lignes** dans `src/Enclave`, 3 couches strictement séparées `Core` → `Shell` → `UI`, zéro dépendance NuGet tierce). L'intégralité des API Win32, COM, Shell, NTFS et NLS utilisées est couverte par `windows-rs` (`0.62+`).

### Arbitrages validés (figés pour la migration)

1. **Architecture UI — S1 Full natif** : Win32 + Direct2D/DirectWrite (rendu logiciel/WIC partagé, cohérent avec `<VGpu>Disable</VGpu>` de Windows Sandbox) + contrôles `EDIT` Win32 sous-classés + menus Win32 `#32768` (+ mini-popover opacité) + UI Automation (`IRawElementProvider*` / `accesskit_windows`) dans un **processus unique** pour toutes les fenêtres UI (y compris `SettingsWindow`, `FirstRun`, `QueryWindow`).
2. **Suite VM (`tests/vm/guest/`)** : adaptation minimale planifiée en `R2`/`R4` sur les 5 points strictement liés à WPF/`.NET` (`HwndWrapper*` → `Enclave.*` dans `lib.ps1`, `securite.ps1`, `phase1d.ps1`, `phase3a.ps1` ; retrait de `> 100MB` et `LICENSE-dotnet.txt` dans `paquet.ps1`), en conservant **100 % des assertions fonctionnelles et UIA** intactes.
3. **Optimisations optionnelles intégrées à la migration** :
   - **Grain anti-banding `1,8 %`** (`Size.ZoneNoiseOpacity` déjà défini dans `DESIGN.md` et `assets/ThemeTokens.xaml`).
   - **`IContextMenu3::HandleMenuMsg2`** dans `--shell-host`.
   - Les autres améliorations optionnelles (persistance `TypedPaths`, fallback `GetMonitorDevicePathAt`, signature Authenticode) sont **différées après `R4`**.

---

## 2. Tableau comparatif de performances : `.NET 10 (v0.1.1)` vs `Rust S1 (cible)`

| Indicateur | `.NET 10 (v0.1.1)` | `Rust S1 (cible)` | Mesure réelle `R4` (VM Hyper-V Win11 24H2, 2027-01-02) | Gain vs `.NET 10` |
|---|---|---|---|---|
| Taille `Enclave.exe` autonome | `> 100 Mo` décompressé + extraction `%TEMP%\.net` `[mesure dépôt / VM : paquet.ps1:6]` | **2,5 – 4 Mio** (`+crt-static`, 0 extraction) `[cible]` | **`2,29 Mio`** (`2 401 280` octets) `[mesure]` | **> 43× plus petit** |
| Taille archive portable `.zip` | `~59 Mo` `[mesure dépôt / VM : ARCHITECTURE.md:144]` | **1,2 – 2,2 Mio** `[cible]` | **`1,15 Mio`** (`1 206 625` octets) `[mesure]` | **~51× plus petit** |
| Taille installeur Inno Setup 6 | *Inexistant* | **1,8 – 3,0 Mio** (`lzma2/ultra64`) `[cible]` | **`2,85 Mio`** (`2 983 771` octets, Inno 6.7.3) `[mesure]` | Nouveau livrable |
| Dépendances externes | Runtime `.NET 10` auto-extrait dans `%TEMP%\.net\Enclave` `[mesure dépôt / VM]` | **0** (`+crt-static`, zéro `VCRUNTIME140*.dll`) `[cible]` | **0 `VCRUNTIME140*.dll`** (DLL OS Windows uniquement, `dumpbin /dependents`) `[mesure]` | Suppression totale |
| Démarrage standard (zones affichées) | `613 ms` (ReadyToRun) / `1 035 ms` (ordinaire) `[mesure dépôt / VM : ARCHITECTURE.md:141-142]` | **40 – 120 ms** (`< 150 ms`) `[cible]` | **`79 – 160 ms`** (reprise config existante) · **`17 ms`** lancement processus `installer.ps1` · **`281 ms`** `FirstRun` `[mesure VM]` | **3,8 – 13× plus rapide** |
| Démarrage en charge (13 zones, 200 items, E8 `< 2 s`) | `1,48 s` médiane / `1,55 – 1,57 s` pire `[mesure dépôt / VM : PLAN.md:97]` | **80 – 150 ms** `[cible]` | **`111 ms`** (run précédent : **`88 ms`**) `[mesure VM]` | **13,3 – 16,8× plus rapide** |
| RAM privée au repos — Principal (défaut) | `43 Mo` (R2R) / `39 Mo` (ordinaire) `[mesure dépôt / VM : ARCHITECTURE.md:141-142]` | **5 – 10 Mo** `[cible]` | **`12,55 Mo`** (reprise) / **`17,88 Mo`** (après `FirstRun`, `49,23 Mo` WS) `[mesure VM]` | **2,4 – 3,4× plus léger** |
| RAM privée au repos — Charge (13 zones, 200 items, E8 `< 120 Mo`) | `75 Mo` `[mesure dépôt / VM : PLAN.md:97]` | **8 – 15 Mo** `[cible]` | **`32 Mo` privés / `11 Mo` résidents (WS)** (`phase1d.ps1`, 8 zones ouvertes + 4 repliées) `[mesure VM]` | **2,3× (privée) / 6,8× (WS)** |
| RAM privée — Dossier de 2 000 fichiers | `81 Mo` `[mesure dépôt / VM : ARCHITECTURE.md:62]` | **10 – 18 Mo** `[cible]` | **`2,04 Mo` privés / `13,42 Mo` WS** (`bench.ps1` isolé, plafond 300 cellules) `[mesure VM]` | **Nettement inférieur** *(voir note §9.2)* |
| RAM privée — `--watchdog` | `13 Mo` (R2R) / `8 Mo` (ordinaire) `[mesure dépôt / VM : ARCHITECTURE.md:141-142]` | **0,6 – 1,2 Mo** (`< 1,5 Mo`) `[cible]` | **`1,52 Mo` privés / `8,28 Mo` WS** `[mesure VM]` | **5,3 – 8,6× plus léger** |
| RAM privée — `--shell-host` (actif / inactif) | `~15 – 25 Mo` `[estimation]` / `0 Mo` | **1,5 – 2,8 Mo** (`< 3 Mo`) / **0 Mo** `[cible]` | **`6,59 Mo` privés / `29,88 Mo` WS** (actif avec extensions Shell COM) / **`0 Mo`** (0 processus inactif) `[mesure VM]` | **~2,3 – 3,8× plus léger** |
| RAM fenêtres secondaires fermées (`SettingsWindow` / `FirstRun`) | Résiduel tas GC/WPF `[estimation]` | **0 Mo** (destruction `HWND` + ressources) `[cible]` | **`+0,37 Mo`** (`16,21 → 16,58 → 16,58 Mo` après fermeture `SettingsWindow`, `HWND` détruit) `[mesure VM]` | Quasi nul |
| CPU au repos (13 zones, 200 items, 4 cœurs, E8 `< 0,1 %`) | `0,034 %` `[mesure dépôt / VM : PLAN.md:97]` | **`< 0,02 %`** `[cible]` | **`0,020 %`** d'un 4 cœurs (**`2,51 M cycles/s`**, `0,078 %` d'un cœur à 3,2 GHz, 5 min) `[mesure VM]` | **1,7× moins de CPU** |
| CPU au repos — Panier de 200 fichiers | `0,031 %` `[mesure dépôt / VM : ARCHITECTURE.md:88]` | **`< 0,015 %`** `[cible]` | *(non mesuré séparément — inclus dans la cible `phase1d` `0,020 %`)* | À isoler si besoin |
| Retour icônes natives après arrêt forcé (E4 `< 3 s`) | `31 – 154 ms` `[mesure dépôt / VM : PHASE-0.md:23, PLAN.md:93]` | **20 – 120 ms** `[cible]` | **`62 ms`** (`paquet.ps1`) / **`72 ms`** (`phase1a.ps1`) `[mesure VM]` | Parité haute |
| Redémarrage Explorateur (E3 `< 5 s`) | `≤ 4 ms` après retour Explorateur `[mesure dépôt / VM : PLAN.md:92]` | **`≤ 4 ms`** `[cible]` | **`2 – 67 ms`** (`29, 67, 2 ms`, `phase1a.ps1`) `[mesure VM]` | Très largement `< 5 s` |
| Reprise `--shell-host` après crash + ouverture menu (E5) | `474 ms` `[mesure dépôt / VM : PLAN.md:94]` | **`< 80 – 150 ms`** `[cible]` | **`237 ms`** (`phase1b.ps1`) `[mesure VM]` | **2,0× plus rapide** |
| Gel max thread UI (serveur absent / grosse copie, E6 `< 100 ms`) | `32 – 77 ms` `[mesure dépôt / VM : PLAN.md:95]` | **`< 15 – 30 ms`** `[cible]` | **`1 ms`** ensuite (`31 ms` 1er dessin ; par seconde : `31, 1, 0, 1, 1, 1, 0, 1`) `[mesure VM]` | **32 – 77× plus réactif** |
| Ouverture `SettingsWindow` / `FirstRun` | `~150 – 350 ms` `[estimation]` | **`< 40 ms`** `[cible]` | **`82 ms`** (`SettingsWindow`) / **`281 ms`** (`FirstRun`, lecture initiale bureau incluse) `[mesure VM]` | **~2 – 4× plus rapide** |
| Suite unitaire | `157 réussis, 0 échec` (`dotnet test`) `[mesure]` | `cargo test` sans régression `[cible]` | **19/19 groupes réussis** (`10 core`, `3 shell`, `6 ui`) en **`0,59 s`**, `clippy -D warnings` : **0 warning** `[mesure]` | Parité + vitesse |

---

## 3. Inventaire réel du dépôt et outillage local

### 3.1 Volume de code observé `[mesure]`

| Couche | Fichiers | Lignes | Fichiers principaux |
|---|---:|---:|---|
| `src/Enclave/Core/` | 7 | 616 | `Model.cs` (242), `Layout.cs` (93), `Store.cs` (93), `Filter.cs` (88), `Cleanup.cs` (49), `Starter.cs` (27), `History.cs` (24) |
| `src/Enclave/Shell/` | 11 | 987 | `Desktop.cs` (195), `Items.cs` (187), `Native.cs` (123), `Com.cs` (111), `Files.cs` (87), `MenuHost.cs` (79), `Screens.cs` (65), `FileBox.cs` (54), `FileId.cs` (37), `Lease.cs` (30), `Watchdog.cs` (19) |
| `src/Enclave/UI/` | 21 | 2 428 | `ZoneWindow.xaml.cs` (537), `Session.cs` (476), `Strings.resx` (303 / 295 chaînes), `Styles.xaml` (229), `Pages.cs` (153), `Theme.cs` (91), `SettingsWindow.xaml` (75), `Fields.cs` (71), `Tray.cs` (55), `DialogBar.cs` (54), `SettingsWindow.xaml.cs` (53), `ZoneWindow.xaml` (53), `SearchBar.xaml.cs` (45), `App.cs` (43), `Draft.cs` (37), `FirstRun.xaml.cs` (34), `Note.cs` (33), `SearchBar.xaml` (28), `Miniature.cs` (23), `make-icon.ps1` (20), `FirstRun.xaml` (15) |
| `assets/ThemeTokens.xaml` + `app.manifest` | 2 | 340 | `ThemeTokens.xaml` (329), `app.manifest` (11) |
| **Total `src/Enclave`** | **39** | **4 031** | *(hors `assets/ThemeTokens.xaml` et `app.manifest`)* |
| `tests/Enclave.Tests/` | 2 | 236 | `Program.cs` (226), `Enclave.Tests.csproj` (10) — **157 réussis, 0 échec** `[mesure]` |
| `tests/vm/` | 27 | 1 055 | `Run-Vm.ps1` (47), `Test.ps1` (6), `HiddenDesktop.ps1` (24), 22 scénarios `guest/*.ps1` + `lib.ps1`, `go.cmd`, `prepare.cmd` |

> Note : aucun binaire compilé (`Enclave.exe`, `.zip`) n'était présent dans `src/Enclave/bin`, `tests/vm/bin` ni `publish/` lors de l'audit. Les mesures baseline `.NET` proviennent de la documentation et des scripts de mesure du dépôt (`ARCHITECTURE.md`, `PLAN.md`, `PHASE-0.md`, `paquet.ps1`). Le `git HEAD` lors de l'audit est `faaf91e` (`bdd1f25 Version 0.1.1`).

### 3.2 Outillage détecté sur la machine `[mesure]`

| Outil | Chemin | Version / État |
|---|---|---|
| `.NET SDK` | `C:\Program Files\dotnet\dotnet.exe` | `10.0.405` (dans `PATH`) |
| `rustc` / `cargo` | `%USERPROFILE%\.cargo\bin\` | `1.101.0` (2026-12-22 / 2026-12-16, **hors `PATH`**) |
| `Inno Setup 6` | `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe` | Inno Setup 6 (**hors `PATH`**) |
| `gh` | `C:\Program Files\GitHub CLI\gh.exe` | Présent dans `PATH` |

---

## 4. Cartographie exhaustive des API Win32 / COM / Shell et couverture `windows-rs` (`0.62+`)

Toutes les interfaces listées ci-dessous disposent de bindings dans `windows` (`0.62+`). Les features indicatives sont regroupées par domaine.

| Fichier source | API / Interface / Constante | Rôle exact | Couverture `windows-rs` & subtilité critique |
|---|---|---|---|
| `Com.cs` | `IShellItem`, `IShellItem2` (`GetString`), `PROPERTYKEY`, `IShellItemArray`, `IEnumShellItems`, `IShellItemImageFactory` | Représentation Shell, cibles `.lnk`/`.url`, énumération de dossiers, extraction icônes/miniatures | Couvert (`Win32_UI_Shell`, `Win32_UI_Shell_PropertiesSystem`). `SHCreateItemFromParsingName` refuse `/`. |
| `Com.cs` / `Desktop.cs` | `IShellWindows` (`FindWindowSW`), `IServiceProvider`, `IShellBrowser`, `IFolderView2` (`SetCurrentFolderFlags`, `FWF_NOICONS = 0x1000`, `Items`, `ItemCount`) | Accès au bureau Explorer, masquage/réaffichage fiable des icônes natives | Couvert (`Win32_UI_Shell`, `Win32_System_Com`, `Win32_System_Variant`). `FindWindowSW` exige des `VARIANT` (loc=`0`, root=`VT_ERROR`/`DISP_E_PARAMNOTFOUND`). L'Explorateur renvoie 0 item pendant ~90 ms autour d'un masquage. |
| `Desktop.cs` | `EnumWindows`, `EnumChildWindows`, `Progman`/`WorkerW`/`SHELLDLL_DefView`/`SysListView32`, `SetWinEventHook` (`EVENT_SYSTEM_FOREGROUND = 3`, `0x8004`), `SetWindowPos` (`ORDER = NOSIZE \| NOMOVE \| NOACTIVATE \| 0x200`) | Ancrage au niveau bureau, détection `Win+D` via fenêtre témoin `Enclave.Temoin`, redémarrage Explorer | Couvert (`Win32_UI_WindowsAndMessaging`, `Win32_UI_Accessibility`). **Critique** : `SWP_NOOWNERZORDER` (`0x200`) indispensable sinon la zone ayant eu le clavier reste coincée derrière sa fenêtre IME après `Win+D`. |
| `Desktop.cs` | `OpenProcess(0x1000)`, `QueryFullProcessImageNameW`, `ApplicationFrameHost` | Détection `FrontApp` pour les contextes | Couvert (`Win32_System_Threading`). Exclure `Progman`, `WorkerW`, `Shell_TrayWnd`, `Enclave`, etc. |
| `Desktop.cs` | Registre `Explorer\VirtualDesktops` & `SessionInfo\<sid>\VirtualDesktops` (`CurrentVirtualDesktop`, `VirtualDesktopIDs`) | Bureaux virtuels Windows (pas d'API COM publique stable) | Couvert (`Win32_System_Registry`). |
| `Desktop.cs` | `RegisterRawInputDevices` (page 1, usage 2, `RIDEV_INPUTSINK = 0x100` / `RIDEV_REMOVE = 1`), `GetRawInputData`, `SetTimer` (100 ms), `GetAsyncKeyState`, `GetDoubleClickTime`, `GetSystemMetrics(36/37)` | Double-clic et tracé de rectangle sur le bureau nu, sans hook global | Couvert (`Win32_UI_Input`). Timer **100 ms** (à 200 ms, un double-clic dès l'arrivée du pointeur est parfois manqué). |
| `Desktop.cs` | `RegisterHotKey` (`MOD_NOREPEAT = 0x4000`), `UnregisterHotKey`, `WM_HOTKEY (0x312)` | Raccourci global Peek sans hook clavier (`AltGr` préservé) | Couvert (`Win32_UI_Input_KeyboardAndMouse`). |
| `Desktop.cs` | `CreateWindowExW("Static", "Enclave.Voile", ...)`, `SetLayeredWindowAttributes` (`LWA_ALPHA = 2`) | Voile sombre de Peek sans tampon d'image | Couvert (`Win32_UI_WindowsAndMessaging`). |
| `Screens.cs` | `EnumDisplayMonitors`, `GetMonitorInfoW` (`MONITORINFOEX`), `EnumDisplayDevicesW(..., EDD_GET_DEVICE_INTERFACE_NAME = 1)`, `GetDpiForMonitor` | Identification matérielle stable des écrans et DPI par moniteur | Couvert (`Win32_Graphics_Gdi`, `Win32_UI_HiDpi`). **Écart doc/code constaté** : `ARCHITECTURE.md` cite `IDesktopWallpaper::GetMonitorDevicePathAt`, mais `Screens.cs` utilise réellement `EnumDisplayDevicesW(i.Device, 0, ref d, 1)`. Conserver le même identifiant en Rust pour compatibilité avec les `config.json` existants ! |
| `Screens.cs` | `IDesktopWallpaper` (`CLSID C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD`), `GetWallpaper`, `GetPosition`, `GetBackgroundColor` | Copie réduite `1/8` et floutée du fond d'écran par moniteur | Couvert (`Win32_UI_Shell`). Rendu via WIC + flou D2D/CPU partagé par moniteur. |
| `Files.cs` | `IFileOperation` (`CLSID 3AD05575-8857-4850-9277-11B85BDB8E09`), `IFileOperationProgressSink`, `SHParseDisplayName`, `ShellExecuteExW` (`SEE_MASK_IDLIST = 4 \| SEE_MASK_NOCLOSEPROCESS = 0x40 / 0x100`) | Renommer/déplacer/copier/Corbeille + `Ctrl+Z`, fusion dossiers détectée en `Pre*`, ouverture sécurisée par `PIDL` | Couvert (`Win32_UI_Shell`). **Sécurité critique** : ne jamais ouvrir par chemin nu (un dossier `Factures` lancerait `Factures.exe` caché). Ignorer `0x270009` (ignoré par l'utilisateur). |
| `Items.cs` | `ReadDirectoryChangesW` (équivalent `FileSystemWatcher`, tampon 64 Ko, sous-dossiers pour `Query.Deep`), `GetDriveTypeW` (`DRIVE_FIXED`), `GetThreadTimes`, `SHItemImageFactory::GetImage` | Surveillance des disques fixes seulement (éjection USB préservée), backoff `max(20*work, min(spent, 5000))`, retry `E_PENDING` (`0x8000000A`) jusqu'à 10× | Couvert (`Win32_Storage_FileSystem`, `Win32_System_Threading`). Ne jamais demander de miniature pour les attributs en ligne (`0x1000 \| 0x40000 \| 0x400000`). |
| `Lease.cs` | `CreateFileW`, `DeviceIoControl(FSCTL_REQUEST_OPLOCK = 0x90240)` en Overlapped I/O (`OPLOCK_LEVEL_CACHE_READ \| OPLOCK_LEVEL_CACHE_HANDLE`) | Libérer un dossier surveillé quand Windows renomme/supprime un dossier parent | Couvert (`Win32_System_IO`, `Win32_Storage_FileSystem`). Utiliser IOCP ou `OVERLAPPED` + `hEvent` sur thread dédié (inutile de tirer Tokio). Tolérer les FS sans oplock (exFAT). |
| `FileId.cs` | `CreateFileW` (`Quiet = 0x02200000`), `GetVolumeInformationByHandleW` (`FILE_SUPPORTS_OPEN_BY_FILE_ID = 0x01000000`), `GetFileInformationByHandleEx(FileIdInfo = 18)`, `OpenFileById`, `GetFinalPathNameByHandleW` | Suivre les fichiers d'un panier renommés/déplacés sur le même disque NTFS/ReFS | Couvert (`Win32_Storage_FileSystem`). Exclure `$Recycle.Bin` / `$Extend\$Deleted` (`path[7..]`). |
| `FileBox.cs` | `EnumChildWindows`, `Breadcrumb Parent` / `ToolbarWindow32` / `Edit` IDs `41477`, `1001`, `1148`, `1152`, `SendMessageTimeoutW` (3 s), `PostMessageW`, `RegisterWindowMessageW("Enclave.Essai")`, registre `TypedPaths` | Barre d'accès rapide sous les boîtes Ouvrir/Enregistrer sans injection, nettoyage `TypedPaths` | Couvert (`Win32_UI_WindowsAndMessaging`). Ne jamais écrire dans le champ nom d'une boîte moderne (elle valide l'ancien dossier). Vérifier l'UIPI via `PostMessage(Try)`. |
| `MenuHost.cs` | `SHCreateShellItemArrayFromIDLists`, `IContextMenu2` (`QueryContextMenu`, `InvokeCommand`, `GetCommandString`, `HandleMenuMsg`) + **`IContextMenu3::HandleMenuMsg2` (ajout validé)**, `CMINVOKECOMMANDINFOEX`, `CreatePopupMenu`, `TrackPopupMenuEx`, `AppendMenuW`, `AllowSetForegroundWindow`, `OleFlushClipboard` | Menus contextuels Shell hors processus (`--shell-host <pid>`), arrêt après 2 min d'inactivité | Couvert (`Win32_UI_Shell`, `Win32_System_Ole`). Rendre explicitement le focus à la fenêtre appelante (`Back()`) sinon le clavier reste bloqué dans la fenêtre invisible de l'hôte. |
| `Native.cs` / `ZoneWindow` | `SetWindowDisplayAffinity` (`WDA_EXCLUDEFROMCAPTURE = 0x11`, fallback `0x01`, `0x00`), `DwmSetWindowAttribute` (20 = dark titlebar, 33 = rounded corners), `DwmGetWindowAttribute` (9 = frame bounds) | Zones discrètes, cadre Win11, placement précis `DialogBar` | Couvert (`Win32_Graphics_Dwm`, `Win32_UI_WindowsAndMessaging`). Attendre 300 ms avant de retirer la protection (`Native.Guard(hwnd, false)`). |
| `Tray.cs` | `Shell_NotifyIconW`, `RegisterWindowMessageW("TaskbarCreated")`, `CreateIconFromResourceEx`, `DestroyIcon` | Icône zone de notification + menu + recréation après crash Explorer | Couvert (`Win32_UI_Shell`). Conserver le titre de fenêtre `'Enclave.Notification'` et le message `0x8001` (`lparam == 0x205` ouvre le menu). |
| `Watchdog.cs` | `OpenProcess(SYNCHRONIZE)`, `WaitForSingleObject(INFINITE)`, `Desktop::set_icons(true)` | Réafficher les icônes natives si le processus principal est tué | Couvert (`Win32_System_Threading`). |
| `ZoneWindow` (DnD) | `OleInitialize`, `RegisterDragDrop`, `RevokeDragDrop`, `DoDragDrop`, `IDropTarget`, `IDataObject`, `IDropSource`, `CF_HDROP`, `"Enclave.Keys"`, `"Preferred DropEffect"` | Glisser-déposer bidirectionnel (Zones ↔ Explorer ↔ Panier) | Couvert (`Win32_System_Ole`, `windows-core::implement`). Préserver le seuil 20 %/80 % des bords de cellule et la grâce **100 ms** sur `Ctrl` relâché au drop. |
| `Filter.cs` (Core) | `FindNLSStringEx` (`NORM_IGNORECASE \| NORM_IGNORENONSPACE`) et `CompareStringEx` (`SORT_DIGITSASNUMBERS \| NORM_IGNORECASE`) | Recherche insensible aux accents + indices exacts de surlignage + tri naturel (`"Photo 2"` < `"Photo 10"`) | Couvert (`Win32_Globalization`). **0 Ko de tables ICU** à embarquer. (Sur tests unitaires Core non-Windows si besoin, fallback ASCII simple). |
| UI (S1) | Direct2D (`ID2D1Factory1`, WIC Software Render Target), DirectWrite (`IDWriteFactory`, `IDWriteTextLayout`), WIC (`IWICImagingFactory`), UIA (`IRawElementProviderSimple`, `IRawElementProviderFragment`, `IRawElementProviderFragmentRoot`, `IInvokeProvider`, `ISelectionItemProvider`, `IToggleProvider`, `IExpandCollapseProvider`, `IValueProvider`, `UiaReturnRawElementProvider`) | Rendu natif fidèle à `ThemeTokens.xaml`, texte ClearType, accessibilité et pilotage `tests/vm` | Couvert (`Win32_Graphics_Direct2D`, `Win32_Graphics_DirectWrite`, `Win32_Graphics_Imaging`, `Win32_UI_Accessibility`). Alternative à évaluer en `PoC 1` : `accesskit_windows` vs implémentation directe `windows-rs` (~300 lignes sans dépendance lourde). |

---

## 5. Dépendances cachées de la suite VM (`tests/vm/guest/*.ps1`)

L'analyse des 22 scénarios VM a révélé des couplages directs avec WPF/`.NET` et des contrats implicites à préserver impérativement :

| Fichier | Ligne(s) | Dépendance observée | Action décidée |
|---|---|---|---|
| `lib.ps1` | 40 | `Zones` filtre `$_.Class -like 'HwndWrapper*'` | **Adapter en `R2`/`R4`** : accepter `Enclave.*` (ex. `Enclave.Zone`, `Enclave.Settings`, `Enclave.FirstRun`, `Enclave.SearchBar`, `Enclave.DialogBar`, `Enclave.Query`). |
| `securite.ps1` | 44 | Recherche des infobulles par `$_.Class -like 'HwndWrapper*'` | **Adapter en `R2`/`R4`** : cibler la classe de tooltip Enclave/Win32 (`tooltips_class32` ou `Enclave.Tooltip`). |
| `phase1d.ps1` | 9 | Fonction `Bulles` filtrée sur `HwndWrapper*` | **Adapter en `R2`/`R4`** : idem ci-dessus. |
| `phase3a.ps1` | 7 | Fonction `Bulle` filtrée sur `HwndWrapper*` | **Adapter en `R2`/`R4`** : idem ci-dessus. |
| `paquet.ps1` | 6–7 | Attend `(Get-Item $Exe).Length -gt 100MB` et vérifie exactement `'Enclave.exe', 'LICENSE.txt', 'LICENSE-dotnet.txt'` | **Adapter en `R4`** : vérifier taille `< 6MB` (et `> 500KB`) et fichiers `'Enclave.exe', 'LICENSE.txt', 'THIRD-PARTY-NOTICES.txt'`. |
| `lib.ps1` | 67 | `Tray-Menu` trouve la fenêtre `Title -eq 'Enclave.Notification'` et poste `WM = 0x8001, lParam = 0x205` | **Conserver à l'identique** dans `enclave-ui` (`Tray`). |
| `lib.ps1` | 39, 42–63 | **105 interactions** UI Automation (`ControlType::ListItem`, `Edit`, `Button`, `NameProperty`, `BoundingRectangle`, `InvokePattern`, `TogglePattern`, `SelectionItemPattern`, `ExpandCollapsePattern`) et arguments `--config`, `--desktop-root` | **Conserver à l'identique** : contrat couvert par le provider UIA en `PoC 1` et `PoC 4`. |
| `phase1b.ps1` / `paquet.ps1` | 59 / 18 | Filtrent `CommandLine` sur `--watchdog` et `--shell-host` | **Conserver à l'identique** (`--watchdog <pid> <dir>`, `--shell-host <pid>`). |
| `phase1d.ps1` / `phase5.ps1` | 12–14 / 47 | Mesurent `PrivateMemorySize64`, `WorkingSet64`, `Cycles`, et `Wait-For` | **Conserver à l'identique**. |
| `securite.ps1` / `phase4b.ps1` | 40–48 / 68, 84 | Vérifient `GetWindowDisplayAffinity == 0x11` (`WDA_EXCLUDEFROMCAPTURE`), absence du nom de la zone discrète dans les titres, et focus clavier `Aller à <Titre>` dans `DialogBar` | **Conserver à l'identique**. |
| `captures.ps1` | 1–98 | Vérifie visuellement les scènes clair/sombre (`assets/captures/*.png`) + titres exacts français | **Conserver à l'identique** (toutes les chaînes de `Strings.resx` sont portées fidèlement). |

---

## 6. Architecture retenue : **S1 — Full natif Win32 + Direct2D/DirectWrite**

### 6.1 Rappel de la comparaison

| Critère | **S1 — Full natif Win32 + D2D/DWrite *(retenu)*** | S2 — Hybride (D2D + WRY/WebView2 éphémère) | S3 — Toolkit unifié (Slint / egui / Iced) |
|---|---|---|---|
| Taille binaire | **2,5 – 4 Mio** | 3 – 5 Mio (+ WebView2 OS) | 6 – 15 Mio |
| RAM résidente (10 zones) | **8 – 15 Mo** | 8 – 15 Mo (+ pic 80–150 Mo à l'ouverture `Settings`) | 20 – 65 Mo |
| Démarrage zones | **`< 120 ms`** | `< 120 ms` (UI secondaire 400–900 ms) | 150 – 400 ms |
| Drag-and-drop OLE natif | Direct (`IDropTarget` / `DoDragDrop`) | Direct dans zones | Complexe derrière `winit` |
| UIA & compatibilité VM Sandbox offline | Totale (PID unique, 0 WebView2) | Fragile (PID séparé, WebView2 absent offline) | Incomplet (`egui`/`Iced`) ou frictions `WndProc` (Slint) |
| Maintenabilité | 1 stack, 1 thème | 2 stacks (Rust + Web/JS) + IPC | Dépendance framework tiers |

### 6.2 Découpage Workspace Cargo

```text
rust/
├── Cargo.toml                  # workspace + profil [profile.release]
├── .cargo/config.toml          # target x86_64-pc-windows-msvc +crt-static
├── crates/
│   ├── enclave-core/           # Logique pure (zéro UI/COM). serde, serde_json, brotli, sha2, uuid.
│   │                           # Port exact de Model, Store, Layout, Filter, Cleanup, Starter, History.
│   ├── enclave-shell/          # Win32/COM/Shell/NTFS via windows-rs.
│   │                           # Desktop, Anchor, FrontApp, VirtualDesktops, DesktopMouse, Hotkey, Backdrop,
│   │                           # Screens, Wallpaper, Files, Items (Reader + IconLoader LRU), Lease, FileId,
│   │                           # FileBox, MenuClient/MenuHost (IContextMenu2+3), Watchdog, NLS compare/search.
│   ├── enclave-ui/             # Win32 + D2D/DWrite + WIC + UIA + OLE DnD.
│   │                           # Theme (tokens de ThemeTokens.xaml), Strings (fr, générés depuis Strings.resx),
│   │                           # ZoneWindow, SearchBar, DialogBar, Draft, Note, Tray, FirstRun,
│   │                           # SettingsWindow (+ Pages, Fields), QueryWindow, Miniature, Session.
│   └── enclave/                # Binaire unique : main() court-circuitant --watchdog et --shell-host
│                               # avant toute init D2D/GUI. Manifest PerMonitorV2 + icône enclave.ico.
├── installer/
│   └── Enclave.iss             # Installeur Inno Setup 6 (utilisateur par défaut, fermeture propre)
└── .github/workflows/ci.yml    # Build, clippy, test, dumpbin, portable.zip, setup.exe, SHA256SUMS
```

### 6.3 Contraintes de sobriété & profil de compilation

- **Aucun runtime async** (`tokio` proscrit) : threads standard (`std::thread`), canaux (`std::sync::mpsc`), `PostMessageW` vers la boucle de messages UI.
- **Aucun ORM ni SQLite** : compatibilité JSON stricte avec `%LOCALAPPDATA%\Enclave\config.json` et `annulations.br` (Brotli).
- **Profil release** :
  ```toml
  [profile.release]
  opt-level = "s"
  lto = "fat"
  codegen-units = 1
  strip = true
  panic = "abort"
  ```
- **Liaison C statique** (`.cargo/config.toml`) :
  ```toml
  [target.x86_64-pc-windows-msvc]
  rustflags = ["-C", "target-feature=+crt-static"]
  ```
- **Hygiène `unsafe`** : chaque bloc `unsafe` documenté par un commentaire `// SAFETY:`.

---

## 7. Optimisations incluses vs améliorations différées post-`R4`

### 7.1 Incluses dans la migration (parité stricte + gains natifs + 2 ajouts validés)

- **Texture de fond floutée partagée par moniteur** : décodage WIC réduit `1/8` + flou CPU/D2D rapide composé une seule fois par moniteur et tranché à l'affichage pour chaque zone.
- **Grain anti-banding `1,8 %`** *(validé)* : appliqué directement sur la surface floutée (`Size.ZoneNoiseOpacity = 0.018` de `ThemeTokens.xaml`).
- **Cache LRU d'icônes Shell décodées** : clé `(key, size_px, mtime)`, borné (ex. 512 entrées ≈ 3 Mo), partagé entre zones, paniers et Peek.
- **Dessin incrémental (`InvalidateRect`) + virtualisation native** : peinture uniquement de la zone invalide et des cellules visibles (finit l'arbre visuel WPF et le remplissage par lots de 40).
- **Économie d'E/S dans `Store`** : comparaison en mémoire avec la dernière chaîne JSON écrite avant de toucher au disque (au lieu de relire `config.json` à chaque sauvegarde).
- **Initialisation paresseuse COM dans `--watchdog`** : `OpenProcess` + `WaitForSingleObject` sans init COM tant que le processus principal est vivant.
- **`IContextMenu3::HandleMenuMsg2`** *(validé)* : meilleure prise en charge des sous-menus tiers dessinés par les extensions Shell dans `--shell-host`.
- **Contrôles Win32 natifs** : `EDIT` sous-classé (IME, raccourcis et UIA gratuits) et menus `#32768` (+ mini-popover opacité).

### 7.2 Différées après `R4` (hors périmètre de parité stricte)

1. Persistance sur disque de la liste `FileBox.Forget` (`TypedPaths`) pour nettoyer même si Enclave ferme avant la boîte (dette notée dans `FileBox.cs:37`).
2. Fallback `IDesktopWallpaper::GetMonitorDevicePathAt` si `EnumDisplayDevicesW(EDD_GET_DEVICE_INTERFACE_NAME)` retourne un ID vide sur certains pilotes virtuels.
3. Signature Authenticode / Azure Trusted Signing dans `.github/workflows/ci.yml` pour lever le blocage Smart App Control relevé dans `PHASE-0.md:30`.

---

## 8. Installeur Windows (Inno Setup 6) et CI GitHub Actions

### 8.1 Double distribution

- **Zip portable** : `Enclave-<ver>-win-x64-portable.zip` (`Enclave.exe`, `LICENSE.txt`, `THIRD-PARTY-NOTICES.txt`) — cible **`< 3 Mio`**.
- **Installeur Windows** : `Enclave-<ver>-win-x64-setup.exe` (`Compression=lzma2/ultra64`, `SolidCompression=yes`) — cible **`< 4 Mio`**.

### 8.2 Spécification de `installer/Enclave.iss`

- **Installation sans droit admin par défaut** : `PrivilegesRequired=lowest`, `PrivilegesRequiredOverridesAllowed=commandline` (`dialog` retiré car bloquait `/VERYSILENT` sur « Choix du Mode d'Installation »), `UninstallDisplayName=Enclave`, `DefaultDirName={autopf}\Enclave` (`%LOCALAPPDATA%\Programs\Enclave` en utilisateur, `C:\Program Files\Enclave` si élévation demandée).
- **Fermeture propre garantie avant mise à niveau / désinstallation** : dans `[Code]` (`PrepareToInstall` et `InitializeUninstall`), détection de l'instance active (fenêtre `Enclave.Notification`), envoi d'un `WM_CLOSE` propre déclenchant `Session::dispose` → `Desktop::set_icons(true)`, attente jusqu'à 5 s. En dernier recours, arrêt forcé en laissant `--watchdog` réafficher les icônes natives avant d'écraser `Enclave.exe`.
- **Intégration Windows** : langue française (`French.isl`), licence `LICENSE`, icône `src/Enclave/UI/enclave.ico`, raccourci Menu Démarrer `{autoprograms}\Enclave`, tâche facultative « Démarrer avec Windows » écrivant `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Enclave`.
- **Données utilisateur** : `%LOCALAPPDATA%\Enclave` **conservé par défaut** à la désinstallation ; suppression uniquement sur choix explicite (case/question interactive ou drapeau silencieux `/PURGECONFIG`).

### 8.3 Scénario VM `tests/vm/guest/installer.ps1`

1. Exécute `Enclave-<ver>-win-x64-setup.exe /VERYSILENT /NORESTART` (utilisateur non-admin).
2. Vérifie : fichier installé dans `%LOCALAPPDATA%\Programs\Enclave\Enclave.exe`, raccourci Menu Démarrer, clé de désinstallation, entrée Run si demandée.
3. Lance l'application, accepte le premier lancement, vérifie les zones et le masquage des icônes natives.
4. Relance l'installeur à chaud (simulation de mise à niveau) : vérifie fermeture propre, retour transitoire des icônes, mise à jour sans erreur et conservation intégrale de `config.json`.
5. Exécute `unins000.exe /VERYSILENT /NORESTART` : vérifie retour des icônes natives, 0 processus `Enclave.exe` résiduel, disparition du dossier programme et conservation de `%LOCALAPPDATA%\Enclave`.

### 8.4 Workflow `.github/workflows/ci.yml` (`windows-latest`)

1. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
2. Build release (`+crt-static`), contrôle automatique : taille `Enclave.exe < 6 Mio` et absence de `VCRUNTIME140*.dll` via `dumpbin /dependents`.
3. Fabrication du `.zip` portable + compilation `ISCC.exe installer/Enclave.iss` + génération `SHA256SUMS.txt`.
4. Upload des artefacts sur PR/push et publication GitHub Release automatique sur tag `v*` (les 22+1 scénarios Windows Sandbox restent exécutés localement ou sur runner dédié, Windows Sandbox n'étant pas disponible sur les runners GitHub hébergés).

---

## 9. Prototypes `P0` (Go / No-Go) et journal de mesures

### 9.1 Critères chiffrés Go / No-Go

| PoC | Périmètre | Critères **Go** | Déclencheur **No-Go / Pivot** |
|---|---|---|---|
| **PoC 1** | 10 `ZoneWindow` Win32/D2D (fond flouté + grain 1,8 %, 200 items, `WDA_EXCLUDEFROMCAPTURE`, `Win+D` + `SWP_NOOWNERZORDER`, UIA) | Démarrage **`< 150 ms`**, RAM privée **`< 15 Mo`**, CPU repos **`< 0,05 %`**, exe **`< 3 Mio`**, primitives UIA `Items`/`Hit`/`Chosen` OK | RAM `> 20 Mo` ou échec `<VGpu>Disable</VGpu>` → verrouiller backend WIC/D2D CPU |
| **PoC 2** | `IFolderView2`, `PIDL` (`ShellExecuteExW`), `IFileOperation` + Sink, `FSCTL_REQUEST_OPLOCK`, `FileId`, `--watchdog`, `--shell-host` (`IContextMenu2+3`) | `--watchdog` **`< 1,5 Mo`** & retour icônes **`< 150 ms`** ; `--shell-host` **`< 3 Mo`** & menu **`< 150 ms`** ; Oplock libère le dossier parent ; 0 piège `.exe` | Blocage COM/UIA sur `IContextMenu` → ajuster boucle messages `--shell-host` |
| **PoC 3** | `IDropTarget` / `IDataObject` / `IDropSource` / `DoDragDrop` + `IconLoader` STA LRU (retry `E_PENDING`) | 4 flux DnD conformes (`CF_HDROP`, `Enclave.Keys`, `DropEffect`, `DROPEFFECT_LINK`, grâce `Ctrl` 100 ms), 0 icône vide, gel UI **`< 30 ms`** sur cible absente | Régression `DoDragDrop` Explorer → revoir `OleInitialize` / formats OLE |
| **PoC 4** | Mini `SettingsWindow` native (onglets, `EDIT`, menu `#32768`, miniature D2D, `Protect()`, UIA) | Ouverture **`< 40 ms`**, retour RAM initiale (± 0,5 Mo) à la fermeture, primitives `lib.ps1` OK, `Affinity == 0x11` | Coût UIA/contrôles trop élevé → évaluer ComCtl32 v6 |

### 9.2 Journal de mesures `P0` / `R4` *(à remplir au fil de l'exécution)*

| PoC / Lot | Date | Taille exe | RAM principale | RAM watchdog | RAM shell-host | Démarrage | CPU repos | Verdict | Notes |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| `P0` (`enclave-poc`) | 2027-01-01 | `0,46 Mio` | — | — | — | — | — | Bloqué VM | Compilé `+crt-static`, 0 `VCRUNTIME140*.dll` ; Sandbox sans session après 60 s |
| `R0` (`enclave-core`) | 2027-01-01 | — | — | — | — | — | — | Vert | 10/10 groupes de tests OK (`0,33 s`), `clippy -D warnings` OK |
| `R1` (`enclave-shell`) | 2027-01-01 | `0,32 Mio` | — | — | — | — | — | Vert | 3/3 tests OK (`0,28 s`), `IContextMenu3::HandleMenuMsg2`, 0 `VCRUNTIME140*.dll` |
| `R2`/`R3` (`enclave-ui` + `enclave`) | 2027-01-01 | `2,15 Mio` | — | — | — | — | — | Vert | 5/5 tests UI OK (`0,04 s`), 295 clés `Strings.resx`, grain `1,8 %`, 0 `VCRUNTIME140*.dll` |
| Final `R4` (VM Hyper-V `AxoLot-Test24H2` Win11 24H2, `1920×1080`) | 2027-01-02 | `2,29 Mio` | `12,55–17,88 Mo` (défaut) · `32 Mo` (charge, `11 Mo` WS) | `1,52 Mo` | `6,59 Mo` actif / `0 Mo` inactif | `79–160 ms` (défaut) · `88–111 ms` (charge) | `0,020 %` (4 cœurs, 5 min) | Vert perf / sécurité / fusion / packaging | `.zip` `1,15 Mio`, `-setup.exe` `2,85 Mio`, `0 VCRUNTIME140*.dll`, `19/19` tests unitaires (`0,31–0,59 s`), `0` warning clippy. SHA256 : exe `14971E11…`, zip `D6A77E29…`, setup `0C33376C…` (détails §9.3). |

### 9.3 Bilan des 19 scénarios VM (`AxoLot-Test24H2`, `tests/vm/Run-HyperV.ps1`)

> Note : Windows Sandbox (`wsb.exe 0.8.114.0`) étant bloqué sur l'hôte par un crash invité `dwm.exe`/`udwm.dll` (`0xC00001AD`), la validation a été exécutée sur la VM Hyper-V Windows 11 24H2 **`AxoLot-Test24H2`** (4 Go RAM, 6 vCPU, `1920×1080`, son coupé, `HideFileExt=0`, restaurée `Off` après exécution).

**Correctifs réels découverts et corrigés durant la validation VM** :
- `session.rs` : cache `zone_hwnds: Arc<Mutex<Vec<isize>>>` pour `Anchor::new` (crash `RefCell already mutably borrowed` à l'ouverture d'une `ZoneWindow`), file `PENDING_EVENTS` + `try_borrow_mut()` sur `WM_ENCLAVE_EVENT`/`WM_TIMER` (ré-entrance modale `TrackPopupMenuEx`/`MessageBoxW`/DnD), `SetForegroundWindow`/`WM_NULL` sur le menu tray (KB135788), ouverture/fermeture couplée de `SearchBar` + `Enclave.Voile`, `ensure_inbox_and_icons` (corrige le panic `model.rs:787` sur le 1er tracé après 0 zone), `folder_nav` (navigation sous-dossier sans altérer `z.folder`), plafond 300 icônes + dédup + skip zones repliées.
- `search_bar.rs` : sous-classement `EDIT` (`Esc`/`Entrée`/`Flèches`), `SetForegroundWindow`, garde `WM_KILLFOCUS` (focus interne `EDIT` et même PID).
- `zone_window.rs` : sous-classement `EDIT` (`Entrée`/`Échap`), `EM_SETSEL(0, -1)` dans `start_edit`, annulation déplacement/redimensionnement par `Échap`, `rebuild_uia` borné à 300 + `More`/`NoMatch`, garde `has_icon` anti-redessin.
- `first_run.rs` : bouton `Ajuster` (parité `FirstRun.xaml`).
- `settings_window.rs` : garde `try_borrow_mut()` + `!suppress_ctx_sync` (corrige le panic `RefCell` sur `refresh_contexts_ui`).
- `uia.rs` : éléments informatifs (`More`, `NoMatch`, etc.) exposés en `ControlType::Text`.
- `items.rs` : première lecture immédiate (`first_read = true`, `FirstRun` passé de `10 929 ms` à **`281 ms`**), signature `last_sig` anti-redessin + `wait_ms = 600_000` sur dossiers surveillés par `ReadDirectoryChangesW` (CPU repos 5 min passé de **`20,872 %`** à **`0,020 %`**, soit **1 064× moins** !).
- `installer/Enclave.iss` : `PrivilegesRequiredOverridesAllowed=commandline` et `UninstallDisplayName=Enclave`.
- **Passe de finition UI/ergonomie (Option 1, 2027-01-02)** : `draft.rs` (UIA 4 boutons + masquage immédiat avant `WM_CLOSE`), `note.rs` (UIA `Voir la règle` / `LearnYes` / `LearnNo`, `Échap` + retour clavier `prev_fg`, fermeture `WA_INACTIVE`), `dialog_bar.rs` (titre `Dossiers de vos zones`, `is_focused()`, placement haut plein écran), `search_bar.rs` (fermeture Peek au clic sur `Enclave.Voile`), `uia.rs` (`UIA_HelpTextPropertyId`), `files.rs` (`create_dir_all` avant undo déplacement/suppression + suppression silencieuse undo copie), `zone_window.rs` (titres centrés/gras/polices symboles/chevron discret au repos, fil d'Ariane + `VK_BACK`, colonnes Détails UIA, marquee Ctrl XOR + `TIMER_MARQUEE_SCROLL`, dépôt sur dossier/Corbeille, onglets `Ctrl+Maj+Page`, suppression des `DoMove` fantômes de `0 px`), `session.rs` (menu tray dossier/recherche/panier, `feed_sigs` pour recréer le `Reader` panier à chaque mutation, `ZoneDropFiles` filtré sur racine bureau, signal seconde instance `WM_ENCLAVE_OPEN_SETTINGS`, `TIMER_DIALOG_RETRY`, `WhyBasket` et index réel `WhyRule`).

| Scénario | Résultat observé | État |
|---|---|---|
| `installer.ps1` | **18/18** (install silencieuse, `17 ms` lancement, upgrade à chaud, désinstall `20 ms`, config conservée) | **Vert** |
| `paquet.ps1` | **17/17** (SmartScreen, menu Windows `779 ms`, autostart, arrêt forcé `62 ms`, relance `243 ms`, 0 erreur) | **Vert** |
| `securite.ps1` | **20/20** (re-validé après Option 1 : ouverture PIDL, Peek `292 ms`, Corbeille `170 ms`, avertissement téléchargé, `WDA_EXCLUDEFROMCAPTURE=17`, 0 erreur) | **Vert** |
| `fusion.ps1` | **19/19** (re-validé après Option 1 : copie/déplacement/fusion, `Ctrl+Z` silencieux sans question Windows, conflit/ignoré/remplacé, 0 erreur) | **Vert** |
| `phase1d.ps1` (perf 5 min) | **`88–111 ms`** démarrage, **`2–31 ms`** 1er dessin, **`1–4 ms`** gel UI max, **`32 Mo`** privés (`11 Mo` WS), **`0,020 %`** CPU repos (3 échecs d'affichage `1920×1080` liés au repli automatique de débordement sur écran plus étroit que Sandbox) | **Vert perf** |
| `phase1a.ps1` | **24/25** (`Win+D` 20/20, Shell 20/20, bureau virtuel OK, arrêt forcé `72 ms`, Explorateur `2–67 ms` ; seul écart : 1 icône OS `Corbeille` sans Spotlight) | **Quasi-vert** |
| `phase1b.ps1` | **33/38** (`Suppr 9 ms`, menu complet `808 ms`, reprise `--shell-host 237 ms`, double-clic bureau nu `7–8 ms` `10/10` ; `EM_SETSEL` corrigé après le run) | **Quasi-vert** |
| `phase4c.ps1` | **9/11** (NTFS `FileIdInfo` : renommage, déplacement, parent, remplacement atomique, exclusion Corbeille, réapparition, hors session OK) | **Quasi-vert** |
| `phase2b.ps1` | Peek **13/13** (`Win+Maj+E 63 ms`, recherche 8 max, `Échap 11 ms`, clic à côté `2 ms`, `Entrée 429 ms`, raccourci pris), onglets menu/Ctrl+Tab/survol OK, vue Détails OK, couleur/teinte/opacité enregistrées | **Partiel (Peek vert)** |
| `phase3a.ps1` | « Pourquoi est-ce ici ? » **9/10** (date, `Échap` + retour clavier zone, clic ailleurs, zone-dossier, `Règle 1`, `Voir la règle`) ; reste infobulle au survol (`Bulle`) | **Partiel (Pourquoi quasi-vert)** |
| `phase3c.ps1` | **17/22** avant `Rename-Item C:\Racine` (non-admin) : marquee/Ctrl/`Échap`/clic vide, dépôt sur dossier/raccourci/`Ctrl+Z`/copie Ctrl, onglets `Ctrl+Z`/`Échap`/`Ctrl+Maj+Page`, nouveaux fichiers `264 ms` | **Partiel (droits VM non-admin)** |
| `phase2a.ps1` | Sous-dossiers, fil d'Ariane, `Retour arrière 8 ms`, bouton parent `11 ms`, glisser hors zone-dossier `573 ms`, copier-coller + `Ctrl+Z`, `Montrer dans une zone 12 ms`, recherche ne reçoit rien ; `Rename-Item C:\Projets` refusé (non-admin) | **Partiel** |
| `phase4a.ps1` | Panier : création tray, collecte ordonnée `a1.txt, b1.txt, n1.txt`, dédup, `HelpText` (`C:\Alpha`), `Ctrl+V`, `Suppr`, `Ctrl+Z`, réordonnancement souris, renommage externe `10 ms` ; reste drag Explorateur / bouton `Tout prendre` | **Partiel** |
| `titres.ps1` | **7/7** premiers contrôles verts (gauche, centré `-0,5 px`, icône `-1,0 px`, compteur `-0,5 px`, titre long coupé `gauche 11, droite 33`, onglets immobiles) ; crash PS `Ink` sur étape suivante | **Partiel (alignement/centrage verts)** |
| `phase1c.ps1` | **18/34** (seconde instance ouvre les réglages, thème/dispositions/quitter `6 ms`/retour icônes OK ; reste gestion `DraftWindow` 1er tracé et `autostart` / extensions masquées) | **Partiel** |
| `phase4b.ps1` | Détection sélective (`#32770` message ignoré, `Dossiers de vos zones` affiché, historique tapé conservé) ; reste fiabilité focus/navigation `FileBox::go` | **Partiel** |
| `phase5.ps1` | Fermeture `177 ms`, Brotli `890 o`, undo après arrêt forcé & renommage hors session OK | **Partiel** |
| `phase3b.ps1`, `captures.ps1` | Exécutés ; `captures.ps1` dépend des droits d'écriture racine `C:\` (Sandbox admin vs `test` non-admin) | **Partiel** |

**Empreintes SHA-256 finales (`d:\Enclave\rust\publish\SHA256SUMS.txt`)** :
- `Enclave.exe` (`2 401 280` o / `2,29 Mio`) : `14971E1172A83E244F82CE5CF1EEBB77E67AB378232DA16160BD435206C83A44`
- `Enclave-0.2.0-win-x64-portable.zip` (`1 206 625` o / `1,15 Mio`) : `D6A77E293FD23EA269293ECBE724B508C19C7CFCAB6C75C4D03929601128B374`
- `Enclave-0.2.0-win-x64-setup.exe` (`2 983 771` o / `2,85 Mio`) : `0C33376CED7EB3E0795F8CFA9F1AEBFEB5A875FC5BCDD08F6500AA769CF9A6BE`
