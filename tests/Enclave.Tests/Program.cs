using Enclave.Core;
using Monitor = Enclave.Core.Monitor;

int ok = 0, ko = 0;
void Check(string what, bool good) { if (good) ok++; else { ko++; Console.WriteLine($"ÉCHEC : {what}"); } }
static Monitor Mon(string id, double x, double y, double w, double h, double scale = 1, bool primary = false) => new(id, new(x, y, w, h), new(x, y, w, h - 48 * scale), scale, primary);
static Zone Z(string t, Box px, Monitor m, bool inbox = false) { var z = new Zone { Title = t, IsInbox = inbox }; Layout.Remember(z, px, m); return z; }
static Item It(string key, bool folder = false, double days = 0, long size = 0, string target = "") => new(key, Path.GetFileName(key), folder, key.StartsWith("::"), Modified: DateTime.Now.AddDays(-days), Size: size, Target: target);
static string Temp() { var d = Path.Combine(Path.GetTempPath(), "enclave-" + Guid.NewGuid().ToString("N")); Directory.CreateDirectory(d); return d; }

// E1 : 20 allers-retours de résolution et d'échelle, position et taille identiques au pixel.
{
    var a = Mon("A", 0, 0, 2560, 1440, 1, true); var rnd = new Random(7); var zones = new List<Zone>(); var want = new List<Box>();
    for (int i = 0; i < 200; i++) { var b = new Box(rnd.Next(0, 2100), rnd.Next(0, 1100), rnd.Next(140, 450), rnd.Next(90, 290)); zones.Add(Z($"z{i}", b, a)); want.Add(b); }
    var before = Store.Write(new Config { Zones = zones });
    for (int k = 0; k < 20; k++) { Layout.Place(zones, [Mon("A", 0, 0, 1280, 720, 1.5, true)]); Layout.Place(zones, [Mon("A", 0, 0, 1920, 1080, 1, true)]); }
    var back = Layout.Place(zones, [a]);
    Check("E1 position exacte après 20 allers-retours", zones.Select((z, i) => back[z.Id].Box == want[i]).All(x => x));
    Check("E1 le calcul ne modifie jamais le modèle", Store.Write(new Config { Zones = zones }) == before);
    foreach (var s in new[] { 1.25, 1.5, 1.75, 2.25 }) { var m = Mon("A", -300, 40, 3840, 2160, s, true); var b = new Box(1111, 777, 433, 301); var z = Z("x", b, m); Check($"aller-retour exact à l'échelle {s}", Layout.Wanted(z, m) == b); }
}
// E2 : l'écran B va et vient, les zones de A ne bougent pas, même déplacées entre-temps.
{
    var a = Mon("A", 0, 0, 1920, 1080, 1.25, true); var b = Mon("B", 1920, 0, 2560, 1440);
    var za = Z("a", new(20, 20, 500, 400), a); var za2 = Z("a2", new(1300, 500, 500, 400), a); var zb = Z("b", new(2000, 100, 600, 500), b); var zb2 = Z("b2", new(4000, 900, 400, 400), b); Zone[] all = [za, za2, zb, zb2];
    var two = Layout.Place(all, [a, b]); Layout.Remember(za, new(700, 30, 500, 400), a); var one = Layout.Place(all, [a]);
    Check("E2 zone de A inchangée quand B part", one[za.Id].Box == new Box(700, 30, 500, 400) && one[za2.Id].Box == two[za2.Id].Box);
    var vis = all.Select(z => Layout.Visible(z, one[z.Id].Box, a.Scale, z.Collapsed || one[z.Id].ForcedCollapsed)).ToList();
    Check("E2 aucun chevauchement sans B", vis.SelectMany((r, i) => vis.Skip(i + 1).Select(r.Overlaps)).All(x => !x));
    Check("E2 zones de B dans l'écran restant", vis.All(r => r.X >= 0 && r.Right <= 1920 && r.Bottom <= 1080));
    var again = Layout.Place(all, [a, b]); Check("E2 zones de B exactement à leur place au retour", again[zb.Id].Box == two[zb.Id].Box && again[zb2.Id].Box == two[zb2.Id].Box);
    Check("écran reconnu même si Windows le déplace", Layout.Place([zb], [a, Mon("B", -2560, 0, 2560, 1440)])[zb.Id].Box == new Box(-2480, 100, 600, 500));
}
// Écran trop plein : enroulement forcé, jamais de disparition.
{
    var a = Mon("A", 0, 0, 1280, 720, 1, true); var gone = Mon("G", 1280, 0, 1280, 720); var zones = Enumerable.Range(0, 12).Select(i => Z($"g{i}", new(1300, 20, 600, 400), gone)).ToList();
    var p = Layout.Place(zones, [a]); Check("toutes les zones sont affichées", p.Count == 12 && p.Values.Any(x => x.ForcedCollapsed));
    Check("aucun écran : pas d'exception", Layout.Place(zones, []).Count == 0);
}
// Enroulement : une zone du bas garde son bord bas.
{
    var a = Mon("A", 0, 0, 1920, 1080, 1, true); var low = Z("bas", new(100, 700, 300, 300), a); var o = Layout.Wanted(low, a);
    Check("zone du bas enroulée vers le bas", Layout.Visible(low, o, 1, true) == new Box(100, 966, 300, 34));
}
// Aimantation.
{
    var work = new Box(0, 0, 1920, 1032); var other = new Box(500, 100, 300, 300);
    Check("colle au bord d'une zone", Layout.SnapMove(new(805, 104, 200, 200), [other], work, 8, 10) == new Box(808, 100, 200, 200));
    Check("ne colle pas de loin", Layout.SnapMove(new(850, 640, 200, 200), [other], work, 8, 10) == new Box(850, 640, 200, 200));
    Check("colle au bord de l'écran", Layout.SnapMove(new(3, 600, 200, 200), [other], work, 8, 10).X == 8);
    Check("taille alignée sur une voisine", Layout.SnapSize(new(900, 100, 200, 294), [other], work, 8, 10).H == 300);
}
// Répartition : chaque élément apparaît une fois et une seule.
{
    var inbox = new Zone { IsInbox = true }; var docs = new Zone { Items = ["C:\\b\\A.pdf", "C:\\b\\disparu.txt"] }; var c = new Config { Zones = [docs, inbox] };
    string[] here = ["C:\\b\\a.pdf", "C:\\b\\z.txt", "C:\\b\\b.txt", "::{CORBEILLE}"]; var d = c.Distribute(here.Select(k => It(k)), DateTime.Now);
    Check("rien ne manque, rien en double", d.Values.SelectMany(x => x).Count() == 4 && d[docs.Id].Count == 1 && d[inbox.Id].Count == 3);
    c.Assign(["C:\\b\\z.txt", "C:\\b\\a.pdf"], inbox); Check("ranger retire de l'ancienne zone", docs.Items.SequenceEqual(["C:\\b\\disparu.txt"]) && inbox.Items.Count == 2);
    var o = new Zone { Items = ["1", "2", "3", "4"] }; var oc = new Config { Zones = [o, inbox] }; oc.Assign(["1"], o, 3); Check("réordonner dans la même zone", string.Join("", o.Items) == "2314");
    c.Rename("c:\\B\\z.txt", "C:\\b\\y.txt"); Check("un fichier renommé garde sa zone", inbox.Items[0] == "C:\\b\\y.txt");
}
// Enregistrement : panne, sauvegardes, version future.
{
    var dir = Temp(); var s = new Store(dir); Check("premier lancement", s.Load() == (null, null));
    var c = new Config { Zones = [new Zone { Title = "Été \"n°1\"", IsInbox = true }] }; s.Save(c); Check("relecture fidèle", Store.Write(s.Load().Config!) == Store.Write(c));
    s.Backup(); File.WriteAllText(Path.Combine(dir, "config.json"), "{ \"version\": 1, \"zones\": [ {"); var (r, msg) = s.Load();
    Check("fichier tronqué : sauvegarde restaurée avec message", r?.Zones[0].Title == "Été \"n°1\"" && msg != null); Check("fichier illisible conservé", Directory.GetFiles(dir, "config-illisible-*").Length == 1);
    s.Backup(); Check("une configuration illisible n'est jamais sauvegardée", Directory.GetFiles(Path.Combine(dir, "sauvegardes")).Length == 1);
    for (int i = 0; i < 15; i++) { s.Save(new Config { Zones = [new Zone { Title = $"v{i}", IsInbox = true }] }); s.Backup(); Thread.Sleep(3); }
    Check("10 sauvegardes au plus", Directory.GetFiles(Path.Combine(dir, "sauvegardes")).Length == 10);
    foreach (var f in Directory.GetFiles(Path.Combine(dir, "sauvegardes")).Append(Path.Combine(dir, "config.json"))) File.WriteAllText(f, "x");
    bool threw = false; try { s.Load(); } catch (InvalidDataException) { threw = true; } Check("tout illisible : erreur claire, pas de remise à zéro", threw && File.ReadAllText(Path.Combine(dir, "config.json")) == "x");
    foreach (var bad in new[] { "null", "{\"version\":99}", "{\"version\":1,\"zones\":null}", "{\"version\":1,\"zones\":[{\"w\":0}]}", "{\"version\":1,\"zones\":[{\"title\":\"sans À trier\"}]}" }) { bool no = false; try { Store.Read(bad); } catch (System.Text.Json.JsonException) { no = true; } Check($"refusé : {bad}", no); }
    s.SaveSnapshot(c, "Réunion : a/b?"); Check("instantané nommé et relu", s.Snapshots().FindAll(x => x.Name.Length > 0) is [{ Name: "Réunion - a-b-" } one] && s.LoadSnapshot(one).Zones.Count == 1); Directory.Delete(dir, true);
}
// Annulation.
{
    var before = new Config { Zones = [new Zone { IsInbox = true }, new Zone { Items = ["C:\\b\\a.txt"] }] }; var r = new History(); r.Push(new("x", Store.Write(before))); r.Rename("C:\\b\\a.txt", "C:\\b\\b.txt");
    Check("un renommage extérieur suit dans l'historique", Store.Read(r.Pop()!.Before).Zones[1].Items is ["C:\\b\\b.txt"]);
    var h = new History(); Check("rien à annuler", h.Pop() is null); for (int i = 0; i < 60; i++) h.Push(new($"{i}", "")); Check("dernière action d'abord", h.NextLabel == "59" && h.Pop()!.Label == "59" && h.NextLabel == "58"); int n = 0; while (h.Pop() != null) n++; Check("50 actions gardées", n == 49);
}
// Annulation après une fermeture.
{
    static string Of(params string[] items) => Store.Write(new Config { Zones = [new Zone { Id = Guid.Empty, Title = "À trier", IsInbox = true }, new Zone { Id = new(1, 0, 0, new byte[8]), Title = "Été", Items = [.. items] }] });
    var dir = Temp(); var file = Path.Combine(dir, "annulations.br"); var s = new Store(dir); Check("pas d'historique au premier lancement", s.LoadHistory() is []); s.SaveHistory([]); Check("rien à garder, rien d'écrit", !File.Exists(file)); s.Save(Store.Read(Of()));
    var h = new History(); h.Push(new("ancienne", Of("a"))); h.Push(new("fichiers", Of("b"), () => true)); h.Push(new("Déplacer « Été »", Of("c"))); h.Push(new("dernière", Of("d")));
    Check("gardées : celles d'après la dernière opération de fichiers", h.Kept().Select(x => x.Label).SequenceEqual(["Déplacer « Été »", "dernière"]));
    h.Rename("c", "c2"); h.Rename("c2", "c3"); s.SaveHistory(h.Kept()); var back = new History(new Store(dir).LoadHistory());
    Check("relue à l'identique, renommages compris", back.Pop() is { Label: "dernière", UndoFiles: null } d && d.Before == Of("d") && back.Pop() is { Label: "Déplacer « Été »" } m && m.Before == Of("c3") && back.Pop() is null);
    h.Pop(); h.Pop(); Check("opération de fichiers en tête : rien ne survit", h.Kept() is []); h.Pop(); Check("une fois annulée, les précédentes comptent de nouveau", h.Kept() is [{ Label: "ancienne" }]);
    s.SaveHistory(Enumerable.Range(0, 50).Select(i => new Step($"{i}", Of($"{i}"))).ToArray()); Check("50 actions en moins de 10 Ko", new FileInfo(file).Length < 10_000); var full = new History(new Store(dir).LoadHistory()); full.Push(new("50", Of())); Check("50 au plus, relues comprises", full.Kept() is { Length: 50 } k && k[0].Label == "1" && k[^1].Label == "50");
    var good = File.ReadAllBytes(file); byte[] Pack(string json) { using var o = new MemoryStream(); using (var z = new System.IO.Compression.BrotliStream(o, System.IO.Compression.CompressionLevel.Fastest, true)) z.Write(System.Text.Encoding.UTF8.GetBytes(json)); return o.ToArray(); }
    foreach (var (what, data) in new[] { ("vide", (byte[])[]), ("tronqué", good[..(good.Length / 2)]), ("au hasard", [1, 2, 3, 250, 7]), ("null", Pack("null")), ("étape nulle", Pack("[null]")), ("étape incomplète", Pack("[[\"x\"]]")), ("disposition invalide", Pack("[[\"x\",\"{}{\"]]")), ("zones absentes", Pack("[[\"x\",\"{\\\"zones\\\":[null]}\"]]")) })
    { File.WriteAllBytes(file, data); var t = new Store(dir); Check($"historique illisible ignoré : {what}", t.LoadHistory() is [] && t.Load() is ({ Zones.Count: 2 }, null)); t.SaveHistory([new("après", Of())]); Check($"puis remplacé : {what}", new Store(dir).LoadHistory() is [{ Label: "après" }]); }
    File.Delete(Path.Combine(dir, "config.json")); Check("sans configuration, l'historique ne compte pas", new Store(dir).LoadHistory() is []); Directory.Delete(dir, true);
}
// Premier lancement.
{
    var m = Mon("A", 0, 0, 1920, 1080, 1, true); var items = Enumerable.Range(0, 30).Select(i => It($"C:\\b\\{i}.lnk")).Concat([It("C:\\b\\d.pdf"), It("C:\\b\\Projets.v2", folder: true), It("::{645FF040}")]).ToList();
    var z = Starter.Propose(items, m, k => k); Check("zones proposées selon le contenu", string.Join("|", z.Select(x => x.Title)) == "Programs|Documents|Folders|Inbox");
    var p = Layout.Place(z, [m]).Values.Select(x => x.Box).ToList(); Check("proposées sans chevauchement et dans l'écran", p.SelectMany((r, i) => p.Skip(i + 1).Select(r.Overlaps)).All(x => !x) && p.All(r => r.X >= 0 && r.Bottom <= 1032));
    var alone = Starter.Propose([], m, k => k); Starter.Arrange(alone, 7, m); Check("« À trier » seule : à la taille de son contenu", alone[0].H == 218);
    Check("bureau vide : seulement « À trier »", Starter.Propose([], m, k => k) is [{ IsInbox: true }]);
}
// Règles : la main l'emporte, puis la première règle qui correspond, puis « À trier ». Rien n'est écrit.
{
    var now = DateTime.Now; var inbox = new Zone { IsInbox = true }; var bills = new Zone(); var docs = new Zone { Items = ["C:\\b\\main.pdf"] }; var folder = new Zone { Folder = "C:\\x" };
    var c = new Config { Zones = [inbox, bills, docs, folder], Rules = [new() { Zone = folder.Id, If = new() { Kind = Kind.Documents } }, new() { Zone = Guid.NewGuid(), If = new() { Kind = Kind.Documents } }, new() { Zone = bills.Id }, new() { Zone = bills.Id, If = new() { Name = "facture, devis" } }, new() { Zone = docs.Id, If = new() { Extensions = "pdf; .DOCX" } }] };
    Item[] here = [It("C:\\b\\main.pdf"), It("C:\\b\\Facturé mai.pdf"), It("C:\\b\\note.pdf"), It("C:\\b\\a.docx"), It("C:\\b\\b.png"), It("C:\\b\\dossier.pdf", folder: true), It("::{645FF040}")];
    var before = Store.Write(c); var d = c.Distribute(here, now); string Of(Zone z) => string.Join("|", d[z.Id].Select(i => i.Name));
    Check("première règle qui correspond, accents ignorés", Of(bills) == "Facturé mai.pdf"); Check("placement à la main d'abord, puis la règle", Of(docs) == "main.pdf|a.docx|note.pdf");
    Check("le reste dans « À trier », zone-dossier jamais visée", d[inbox.Id].Count == 3 && d[folder.Id].Count == 0 && d.Values.Sum(l => l.Count) == here.Length); Check("une règle n'écrit rien", Store.Write(c) == before);
    c.Assign(["C:\\b\\note.pdf"], inbox); Check("remis à la main dans « À trier », il y reste malgré la règle", c.Distribute(here, now)[inbox.Id].Any(i => i.Name == "note.pdf"));
    c.Remove(bills); Check("supprimer une zone retire ses règles", c.Rules.Count == 3 && c.Distribute(here, now).Values.Sum(l => l.Count) == here.Length);
}
// Critères, un par un.
{
    var now = DateTime.Now; bool M(Filter f, Item i) => f.Matches(i, now); var pdf = It("C:\\b\\Été 2.pdf", days: 10, size: 3 << 20); var lnk = It("C:\\b\\Jeu.url", target: "steam://rungameid/10");
    Check("type", M(new() { Kind = Kind.Documents }, pdf) && !M(new() { Kind = Kind.Media }, pdf) && M(new() { Kind = Kind.Folders }, It("C:\\b\\x", folder: true)) && M(new() { Kind = Kind.Archives }, It("C:\\b\\x.ZIP")));
    Check("date récente et ancienne", M(new() { Days = 11 }, pdf) && !M(new() { Days = 7 }, pdf) && M(new() { Days = -7 }, pdf) && !M(new() { Days = -30 }, pdf) && !M(new() { Days = -7 }, new Item("::{x}", "Corbeille", false, true)));
    Check("taille", M(new() { Megabytes = 2 }, pdf) && !M(new() { Megabytes = 5 }, pdf) && M(new() { Megabytes = -5 }, pdf) && !M(new() { Megabytes = -5 }, It("C:\\b\\x", folder: true)));
    Check("cible de raccourci", M(new() { Target = "Steam" }, lnk) && !M(new() { Target = "epic" }, lnk)); Check("tous les critères à la fois", !M(new() { Name = "ete", Extensions = "png" }, pdf) && M(new() { Name = "ete", Extensions = "png, *.pdf" }, pdf));
    Check("filtre vide", new Filter { Name = " , " }.IsEmpty && !new Filter { Days = 1 }.IsEmpty);
    Check("règle devinée d'après le contenu", Filter.Guess([pdf, pdf, lnk]).Extensions == "pdf" && Filter.Guess([It("a.png"), It("b.jpg"), It("c.gif")]).Kind == Kind.Media && Filter.Guess([]).IsEmpty && Filter.Guess([It("a.lnk"), It("b.lnk")]).Kind == Kind.Programs);
}
// Recherche et tri.
{
    Check("recherche sans accents ni majuscules, tous les mots", Search.Match("Relevé bancaire Été.pdf", "ete releve") && !Search.Match("Relevé.pdf", "releve mai") && Search.Match("x", "")); Check("passages surlignés sans recouvrement", Search.Marks("Été été.txt", "été et").Count == 1 && Search.Marks("Un Deux", "deux un") is [(0, 2), (3, 4)]);
    Check("caractères spéciaux cherchés tels quels", Search.Match("a@b#{x}[1].txt", "@b #{ [1]") && !Search.Match("abc", "*")); Check("début du nom d'abord", Search.Rank("Projet", "pro") == 0 && Search.Rank("Mon projet", "pro") == 1 && Search.Rank("Repro", "pro") == 2); Check("le texte exact passe avant les mots épars", Search.Rank("doc 39.txt", "doc 39") < Search.Rank("doc 139.txt", "doc 39") && Search.Rank("Mon doc 39", "doc 39") < Search.Rank("doc 139.txt", "doc 39"));
    Item[] l = [It("C:\\Photo 10.png", days: 1, size: 5), It("C:\\photo 2.png", days: 3, size: 9), It("C:\\Z", folder: true, days: 2)]; string S(Sort s) => string.Join("|", Sorting.Apply(l, s).Select(i => i.Name));
    Check("tri par nom, dossiers d'abord, nombres en ordre", S(Sort.Name) == "Z|photo 2.png|Photo 10.png"); Check("tri par date et par taille", S(Sort.Date) == "Photo 10.png|Z|photo 2.png" && S(Sort.Size).StartsWith("photo 2"));
}
// Onglets : une seule place pour le groupe, rien de perdu.
{
    var m = Mon("A", 0, 0, 1920, 1080, 1, true); var a = Z("a", new(20, 20, 300, 300), m, true); var b = Z("b", new(400, 20, 500, 400), m); var x = Z("c", new(1000, 20, 300, 300), m); var c = new Config { Zones = [a, b, x] };
    c.Merge(a, b); Check("réunies à la place de la cible", c.Fronts().SequenceEqual([a, x]) && Layout.Wanted(a, m) == new Box(400, 20, 500, 400) && c.Tabs(b).SequenceEqual([b, a]));
    c.Merge(b, x); Check("un groupe entier rejoint une zone", c.Tabs(x).SequenceEqual([x, b, a]) && c.Fronts().SequenceEqual([b]) && c.Zones.Count == 3); c.Merge(x, a); Check("se réunir avec soi-même ne fait rien", c.Tabs(x).Count == 3);
    Layout.Remember(b, new(10, 10, 200, 200), m); c.Share(b); Check("un groupe bouge d'un bloc", new[] { a, b, x }.All(z => Layout.Wanted(z, m) == new Box(10, 10, 200, 200)));
    c = Store.Read(Store.Write(c)); (a, b, x) = (c.Zones.First(z => z.Title == "a"), c.Zones.First(z => z.Title == "b"), c.Zones.First(z => z.Title == "c")); Check("onglets relus à l'identique", c.Fronts().SequenceEqual([b]));
    c.Order(a, x); Check("onglet placé avant un autre", c.Tabs(a).SequenceEqual([a, x, b]) && c.Fronts().SequenceEqual([b])); c.Order(a, null); Check("onglet mis en dernier", c.Tabs(a).SequenceEqual([x, b, a])); c.Order(a, a); Check("onglet laissé à sa place", c.Tabs(a).SequenceEqual([x, b, a]) && c.Zones.Count == 3);
    c.Split(b); Check("détacher l'onglet affiché en montre un autre", c.Fronts().Count == 2 && c.Tabs(a).Count == 2); c.Remove(x); Check("le dernier onglet redevient une zone", a.Group is null && c.Zones.Count == 2);
}
// Raccourci clavier.
{
    bool Ok(int mods, int key) => new Shortcut(mods, key).Allowed; const int alt = Shortcut.Alt, ctrl = Shortcut.Ctrl, shift = Shortcut.Shift, win = Shortcut.Win;
    Check("raccourcis acceptés", new Settings().Peek.Allowed && Ok(ctrl | shift, 0x45) && Ok(alt, 0x20) && Ok(0, 0x78)); Check("AltGr, Win+Espace et lettre seule refusés", !Ok(ctrl | alt, 0x45) && !Ok(ctrl | alt | shift, 0x78) && !Ok(win, 0x20) && !Ok(shift, 0x45) && !Ok(0, 0x45) && !Ok(ctrl, 0));
}
// Remettre une zone supprimée, sans toucher au reste.
{
    var inbox = new Zone { IsInbox = true }; var a = new Zone { Title = "a", W = 300, Group = Guid.NewGuid() }; var b = new Zone { Title = "b", Group = a.Group, W = 300, Items = ["C:\\b\\1.txt", "C:\\b\\2.txt"] }; var x = new Zone { Title = "x" };
    var c = new Config { Zones = [inbox, a, b, x], Rules = [new() { Zone = b.Id }], Contexts = [new() { Title = "travail", Zones = { [b.Id] = Act.Hide } }] }; var past = Store.Write(c);
    c.Remove(b); c.Remove(x); c.Assign(["C:\\b\\2.txt"], a); a.W = 500; var n = new Zone { Title = "nouvelle" }; c.Zones.Add(n); var same = System.Text.Json.JsonSerializer.Serialize(new[] { inbox, a, n });
    Check("zones disparues trouvées, « À trier » jamais en double", c.Missing(Store.Read(past)).Select(z => z.Title).SequenceEqual(["b", "x"]) && c.Missing(new Config { Zones = [new Zone { IsInbox = true }] }).Count == 0);
    c.Bring(Store.Read(past)); var back = c.Zones.Find(z => z.Id == b.Id)!;
    Check("remises sans changer les autres", c.Zones.Select(z => z.Title).SequenceEqual(["", "a", "b", "x", "nouvelle"]) && System.Text.Json.JsonSerializer.Serialize(new[] { inbox, a, n }) == same && Store.Read(Store.Write(c)).Zones.Count == 5); Check("un élément rangé ailleurs depuis y reste", back.Items.SequenceEqual(["C:\\b\\1.txt"]) && a.Items.Count == 1);
    Check("onglet dont le groupe a disparu : zone seule, avec règle et contexte", back.Group is null && back.W == 300 && c.Rules is [{ } r] && r.Zone == b.Id && c.Contexts[0].Zones[b.Id] == Act.Hide); c.Bring(Store.Read(past)); Check("deux fois : rien de plus", c.Zones.Count == 5 && c.Rules.Count == 1);
}
// Une configuration de la phase 1 se lit telle quelle.
{
    var c = Store.Read("{\"version\":1,\"welcomed\":true,\"settings\":{\"theme\":\"dark\",\"openOnHover\":false},\"zones\":[{\"title\":\"À trier\",\"isInbox\":true,\"w\":300,\"h\":200}]}");
    Check("titres : à gauche et semi-gras par défaut, choix gardés", c.Settings is { TitleAlign: TitleAlign.Left, TitleBold: false, TitleItalic: false, TitleFont: null } && Store.Read(Store.Write(new Config { Settings = { TitleAlign = TitleAlign.Center, TitleBold = true, TitleItalic = true, TitleFont = "Georgia" } })).Settings is { TitleAlign: TitleAlign.Center, TitleBold: true, TitleItalic: true, TitleFont: "Georgia" });
    Check("configuration de la phase 1", c.Rules.Count == 0 && c.Settings.Peek.Allowed && !c.Settings.OpenOnHover && c.Fronts().Count == 1 && !c.Zones[0].IsFeed);
    foreach (var bad in new[] { "{\"version\":1,\"rules\":[{\"if\":null}]}", "{\"version\":1,\"zones\":[{\"isInbox\":true,\"folder\":\"C:\\\\x\"}]}" }) { bool no = false; try { Store.Read(bad); } catch (System.Text.Json.JsonException) { no = true; } Check($"refusé : {bad}", no); }
}
// Pourquoi ici, effet d'une règle avant de l'appliquer, règle apprise.
{
    var now = DateTime.Now; var inbox = new Zone { Title = "À trier", IsInbox = true }; var f = new Zone { Title = "Factures" }; var c = new Config { Zones = [inbox, f] }; Item[] all = [It(@"C:\d\a.pdf"), It(@"C:\d\b.PDF"), It(@"C:\d\c.pdf"), It(@"C:\d\d.pdf"), It(@"C:\d\x.txt"), It(@"C:\d\dossier.pdf", folder: true)];
    var rule = new Rule { Zone = f.Id, If = new() { Extensions = "pdf" } }; var effect = c.Effect([rule], all, now);
    Check("effet d'une règle montré sans l'appliquer", effect.Select(e => e.Item.Name).SequenceEqual(["a.pdf", "b.PDF", "c.pdf", "d.pdf"]) && effect.All(e => e.From == inbox && e.To == f) && c.Rules.Count == 0 && c.Distribute(all, now)[f.Id].Count == 0);
    var day = new DateTime(2026, 3, 12); c.Assign([all[0].Key], f, now: day); Check("pourquoi : à la main, avec la date", c.Why(all[0], now) == (Reason.ByHand, null, day) && c.Why(all[4], now).Reason == Reason.Nowhere && c.Effect([rule], all, now).Count == 3);
    c.Rename(all[0].Key, @"C:\d\z.pdf"); Check("la date suit un renommage", c.Placed[@"c:\D\Z.pdf"] == day); c.Rename(@"C:\d\z.pdf", all[0].Key); c = Store.Read(Store.Write(c)); (inbox, f) = (c.Zones[0], c.Zones[1]); Check("la date est enregistrée, sans tenir compte de la casse", c.Placed[@"c:\D\A.pdf"] == day);
    c.Assign([all[1].Key], f); Check("rien à apprendre après deux rangements", c.Learn([all[1]], f, now) is null); c.Assign([all[2].Key], f); var learned = c.Learn([all[2]], f, now);
    Check("règle apprise au troisième", learned is { If.Extensions: "pdf" } && learned.Zone == f.Id && c.Effect([learned], all, now).Select(e => e.Item.Name).SequenceEqual(["d.pdf"])); c.Remember(learned!); c.Assign([all[3].Key], f); Check("proposée une seule fois", c.Learn([all[3]], f, now) is null && Store.Read(Store.Write(c)).Learn([all[3]], f, now) is null);
    c.Settings.Asked.Clear(); c.Rules.Add(rule); Check("rien à proposer si une règle le fait déjà", c.Learn([all[3]], f, now) is null && c.Why(It(@"C:\d\e.pdf"), now) == (Reason.ByRule, rule, null));
    c.Rules.Clear(); Check("ni pour un dossier, ni dans « À trier »", c.Learn([all[5]], f, now) is null && c.Learn([all[2]], inbox, now) is null); c.Assign([all[0].Key], inbox); c.Zones[0].Items.Clear(); c.Assign([all[1].Key], f); Check("dates des éléments sortis oubliées", !c.Placed.ContainsKey(all[0].Key));
    var old = new Config { Zones = [inbox, new Zone { Items = [all[4].Key] }] }; Check("rangé au premier lancement : pas de date inventée", old.Why(all[4], now) == (Reason.ByHand, null, null));
}
// Contextes : rien n'est écrit, tout revient à la fin.
{
    var inbox = new Zone { Title = "À trier", IsInbox = true }; var a = new Zone { Title = "a" }; var b = new Zone { Title = "b" }; var d = Guid.NewGuid(); var c = new Config { Zones = [inbox, a, b] }; Situation S(string app = "", Guid desk = default, params string[] screens) => new(app, desk, screens.Length == 0 ? ["A"] : screens);
    var photo = new Context { App = "Photoshop, gimp.exe", Zones = { [a.Id] = Act.Show, [b.Id] = Act.Hide, [inbox.Id] = Act.Hide } }; c.Contexts.Add(photo); var before = Store.Write(c);
    Check("contexte éteint : sans effet", c.Shape(a, S("photoshop")) == default); photo.On = true;
    Check("contexte en cours", c.Shape(a, S("photoshop")) == default && c.Shape(b, S("GIMP")).Away && !c.Shape(inbox, S("photoshop")).Away); Check("contexte fini", c.Shape(a, S("word")).Away && c.Shape(b, S("word")) == default && c.Shape(inbox, S()) == default); photo.On = false; Check("rien d'écrit", Store.Write(c) == before);
    c.Contexts = [new() { On = true, Desktop = d, Screen = Context.ManyScreens, Zones = { [a.Id] = Act.Roll } }, new() { On = true, Screen = "B", Zones = { [a.Id] = Act.Hide } }];
    Check("toutes les conditions comptent", c.Shape(a, S("", d, "A", "C")).Rolled && c.Shape(a, S("", d, "A")) == default && c.Shape(a, S("", default, "A", "C")) == default); Check("le premier contexte gagne", c.Shape(a, S("", d, "A", "B")) == (false, true) && c.Shape(a, S("", default, "B")) == (true, false));
    c.Contexts = [new() { On = true, Zones = { [a.Id] = Act.Show } }]; Check("sans condition, un contexte ne cache rien", c.Shape(a, S("x")) == default); c = Store.Read(Store.Write(c)); Check("contexte relu", c.Contexts[0].Zones[a.Id] == Act.Show); c.Remove(c.Zones[1]); Check("zone supprimée : retirée des contextes", c.Contexts[0].Zones.Count == 0);
}
// Ménage : cassé, injoignable, identique, oublié.
{
    var d = Temp(); string F(string name, string text, int days = 0) { var p = Path.Combine(d, name); File.WriteAllText(p, text); if (days > 0) { File.SetCreationTime(p, DateTime.Now.AddDays(-days)); File.SetLastWriteTime(p, DateTime.Now.AddDays(-days)); } return p; }
    Item R(string p, string target = "") => new(p, Path.GetFileName(p), false, Modified: File.GetLastWriteTime(p), Size: new FileInfo(p).Length, Target: target); var big = new string('x', 70000); var arrived = F("arrivé hier.txt", "vieux contenu", 200); File.SetCreationTime(arrived, DateTime.Now.AddDays(-1)); var letter = "QRSTUVWXYZ".First(l => !Directory.Exists($@"{l}:\"));
    Item[] all = [R(F("ok.lnk", "1", 300), F("cible.exe", "exe")), R(F("cassé.lnk", "22"), Path.Combine(d, "parti.exe")), R(F("absent.lnk", "333"), $@"{letter}:\jeu.exe"), R(F("web.url", "4444"), "steam://run/1"), R(F("vide.lnk", "55555"), ""), R(F("var.lnk", "666666"), @"%windir%\explorer.exe"),
        R(F("rapport.txt", "même contenu")), R(F("rapport - Copie.txt", "même contenu")), R(F("autre.txt", "Même contenu")), R(F("gros1.bin", big + "a")), R(F("gros2.bin", big + "b")), R(F("gros3.bin", big + "a")), R(F("vide1.txt", "")), R(F("vide2.txt", "")), R(F("oublié.txt", "seul", 91)), R(F("récent.txt", "seule", 89)), R(arrived)];
    var found = Cleanup.Scan(all, DateTime.Now, TimeSpan.FromSeconds(5)); string Of(Flaw f) => string.Join(", ", found.Where(x => x.Flaw == f).Select(x => x.Item.Name + (f == Flaw.Twin ? " = " + x.Detail : "")));
    Check($"raccourci cassé : {Of(Flaw.Broken)}", Of(Flaw.Broken) == "cassé.lnk"); Check($"disque absent : injoignable, pas cassé : {Of(Flaw.Unreachable)}", Of(Flaw.Unreachable) == "absent.lnk"); Check($"identiques : {Of(Flaw.Twin)}", Of(Flaw.Twin) == "rapport - Copie.txt = rapport.txt, gros3.bin = gros1.bin"); Check($"oubliés : {Of(Flaw.Old)}", Of(Flaw.Old) == "oublié.txt");
    var t = System.Diagnostics.Stopwatch.StartNew(); var slow = Cleanup.Scan([R(all[1].Key, @"\\127.0.0.1\partage-absent\x.exe")], DateTime.Now, TimeSpan.FromSeconds(1)); Check("partage absent : injoignable", slow is [{ Flaw: Flaw.Unreachable }] && t.Elapsed.TotalSeconds < 3); Directory.Delete(d, true);
}
// Panier : des références à des fichiers de plusieurs dossiers, jamais des fichiers déplacés.
{
    var inbox = new Zone { IsInbox = true, Title = "À trier" }; var p = new Zone { Title = "p", Basket = [] }; var q = new Zone { Title = "q", Basket = [@"C:\a\1"] }; var c = new Config { Zones = [inbox, p, q] };
    Config.Collect([@"C:\a\1", @"D:\b\2", @"c:\A\1", @"C:\a\3"], p); Check("panier sans doublon", p.Basket.SequenceEqual([@"C:\a\1", @"D:\b\2", @"C:\a\3"]));
    Config.Collect([@"C:\a\1"], p, 2); Check("panier réordonné", p.Basket.SequenceEqual([@"D:\b\2", @"C:\a\1", @"C:\a\3"])); Config.Collect([@"E:\x"], p, 1); Check("ajout à une place", p.Basket![1] == @"E:\x");
    Check("un fichier du bureau reste dans sa zone", c.Distribute([It(@"C:\a\1")], DateTime.Now)[inbox.Id].Count == 1);
    Check("un renommage suit dans tous les paniers", c.Rename(@"C:\A\1", @"C:\a\un") && p.Basket.Contains(@"C:\a\un") && q.Basket.SequenceEqual([@"C:\a\un"]) && !c.Rename(@"C:\rien", @"C:\x"));
    c = Store.Read(Store.Write(c)); (p, q) = (c.Zones[1], c.Zones[2]); Check("panier relu à l'identique", p.IsFeed && p.Basket!.Count == 4 && p.Basket[0] == @"D:\b\2");
    c.Release([@"C:\A\UN"], p); Check("retiré d'un seul panier", p.Basket.Count == 3 && q.Basket!.Count == 1); c.Release([@"C:\a\un"]); Check("un fichier parti quitte tous les paniers", q.Basket!.Count == 0);
    p.Basket = [@"C:\a", @"C:\b", @"C:\c"]; inbox.Items.Add(@"C:\c"); Check("suivi dans les paniers seulement, sans doublon", c.Rename(@"C:\c", @"C:\A", true) && p.Basket.SequenceEqual([@"C:\b", @"C:\A"]) && c.Zones[0].Items.All(k => k != @"C:\A"));
    p.Ids = new() { [@"C:\b"] = "00" }; Check("identifiants relus", Store.Read(Store.Write(c)).Zones[1].Ids![@"C:\b"] == "00");
    foreach (var bad in new[] { "{\"version\":1,\"zones\":[{\"title\":\"À trier\",\"isInbox\":true},{\"basket\":[null]}]}", "{\"version\":1,\"zones\":[{\"isInbox\":true,\"basket\":[]}]}" }) { bool no = false; try { Store.Read(bad); } catch (System.Text.Json.JsonException) { no = true; } Check($"refusé : {bad}", no); }
    Check("réglage absent d'une ancienne configuration : allumé", Store.Read("{\"version\":1,\"settings\":{\"snap\":false}}").Settings is { Dialogs: true, Snap: false });
}
// Identifiant de fichier : retrouvé après un renommage ou un déplacement, jamais après un effacement.
{
    var dir = Temp(); Directory.CreateDirectory(Path.Combine(dir, "sous")); string a = Path.Combine(dir, "a é.txt"), b = Path.Combine(dir, "b.txt"), d = Path.Combine(dir, "sous", "b.txt"); File.WriteAllText(a, "a"); var id = Enclave.Shell.FileId.Of(a);
    string? Find(string? was = null) => Enclave.Shell.FileId.Find(id!, was ?? a); bool At(string? found, string path) => string.Equals(found, Path.GetFullPath(path), StringComparison.OrdinalIgnoreCase);
    Check("identifiant lu", id is { Length: 48 }); Check("retrouvé sur place", At(Find(), a)); File.Move(a, b); Check("retrouvé renommé", At(Find(), b)); File.WriteAllText(a, "autre"); Check("un autre fichier du même nom a un autre identifiant", Enclave.Shell.FileId.Of(a) != id);
    File.Move(b, d); Check("retrouvé déplacé", At(Find(), d)); var dirId = Enclave.Shell.FileId.Of(Path.Combine(dir, "sous")); Directory.Move(Path.Combine(dir, "sous"), Path.Combine(dir, "ailleurs")); Check("retrouvé dans un dossier renommé", At(Find(), Path.Combine(dir, "ailleurs", "b.txt")) && At(Enclave.Shell.FileId.Find(dirId!, d), Path.Combine(dir, "ailleurs")));
    File.Delete(Path.Combine(dir, "ailleurs", "b.txt")); Check("effacé : introuvable", Find() is null); Check("identifiant abîmé ou d'un autre disque : refusé", Enclave.Shell.FileId.Find("zz", a) is null && Enclave.Shell.FileId.Find(new string('Z', 48), a) is null && Enclave.Shell.FileId.Find(new string('0', 48), a) is null && Enclave.Shell.FileId.Of(@"\\serveur\x") is null);
}
// Textes : chaque clé utilisée existe, chaque clé existante sert.
{
    var src = Path.Combine(Root(), "src", "Enclave"); var code = string.Concat(Directory.GetFiles(src, "*", SearchOption.AllDirectories).Where(f => Path.GetExtension(f) is ".cs" or ".xaml" && !f.Contains(@"\obj\")).Select(File.ReadAllText));
    var keys = System.Xml.Linq.XDocument.Load(Path.Combine(src, "UI", "Strings.resx")).Descendants("data").Select(d => (string)d.Attribute("name")!).ToHashSet();
    var used = System.Text.RegularExpressions.Regex.Matches(code, @"\{ui:Text (\w+)\}|L\.T\(""(\w+)""").Select(m => m.Groups[1].Value + m.Groups[2].Value).ToHashSet();
    Check("textes tous définis", used.Count > 40 && used.IsSubsetOf(keys)); Check("aucun texte inutilisé", keys.All(k => code.Contains($"\"{k}\"") || code.Contains($"Text {k}}}")));
}
Console.WriteLine($"{ok} réussis, {ko} échec(s)"); return ko;
static string Root() { var d = AppContext.BaseDirectory; while (!File.Exists(Path.Combine(d, "PROMPT.md"))) d = Path.GetDirectoryName(d)!; return d; }
