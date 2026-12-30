using System.Globalization;
using System.Resources;
using System.Windows;
using System.Windows.Markup;
using System.Windows.Media;
using Enclave.Core;
using Microsoft.Win32;
namespace Enclave.UI;

/// <summary>Textes de l'interface, dans Strings.resx.</summary>
static class L
{
    static readonly ResourceManager R = new("Enclave.UI.Strings", typeof(L).Assembly);
    public static readonly CultureInfo French = CultureInfo.GetCultureInfo("fr-FR");
    public static string T(string key, params object?[] a) => R.GetString(key) is { } s ? a.Length == 0 ? s : string.Format(French, s, a) : throw new MissingManifestResourceException(key);
    /// <summary>Taille arrondie comme dans l'Explorateur.</summary>
    public static string Size(long bytes)
    {
        double v = bytes; string[] units = ["o", "Ko", "Mo", "Go", "To"]; int u = 0; while (v >= 1000 && u < units.Length - 1) { v /= 1024; u++; }
        return string.Format(French, v < 10 && u > 0 ? "{0:0.#} {1}" : "{0:0} {1}", v, units[u]);
    }
    public static string Keys(Shortcut s) => s.Key == 0 ? T("PeekNone") : string.Join("+", new[] { (Shortcut.Win, "Win"), (Shortcut.Ctrl, "Ctrl"), (Shortcut.Alt, "Alt"), (Shortcut.Shift, "Maj") }.Where(m => (s.Mods & m.Item1) != 0).Select(m => m.Item2).Append(s.Key switch { 0x20 => T("KeySpace"), >= 0x70 and <= 0x87 => $"F{s.Key - 0x6F}", _ => $"{(char)s.Key}" }));
    public static string Kind(Kind k) => T(k switch { Core.Kind.Programs => "Programs", Core.Kind.Documents => "Documents", Core.Kind.Media => "Media", Core.Kind.Archives => "Archives", Core.Kind.Folders => "Folders", _ => "AnyKind" });
    /// <summary>Un filtre en mots : « type Documents, extension pdf ».</summary>
    public static string Describe(Filter f) => string.Join(", ", new[]
    {
        f.Kind != Core.Kind.Any ? T("SayKind", Kind(f.Kind)) : "", f.Extensions.Length > 0 ? T("SayExtension", f.Extensions) : "", f.Name.Length > 0 ? T("SayName", f.Name) : "",
        f.Days > 0 ? T("SaySince", f.Days) : f.Days < 0 ? T("SayBefore", -f.Days) : "", f.Megabytes > 0 ? T("SayOver", f.Megabytes) : f.Megabytes < 0 ? T("SayUnder", -f.Megabytes) : "", f.Target.Length > 0 ? T("SayTarget", f.Target) : "",
    }.Where(t => t.Length > 0).DefaultIfEmpty(T("SayAll")));
}
/// <summary>Un nom, et le texte cherché à y surligner.</summary>
public readonly record struct LabelText(string Name, string Match);
/// <summary>Posé sur un TextBlock : affiche un nom avec les passages trouvés surlignés.</summary>
static class Label
{
    public static readonly DependencyProperty OfProperty = DependencyProperty.RegisterAttached("Of", typeof(LabelText), typeof(Label), new(default(LabelText), (d, e) =>
    {
        var t = (System.Windows.Controls.TextBlock)d; var (name, match) = (LabelText)e.NewValue; if (string.IsNullOrEmpty(match)) { t.Text = name; return; }
        t.Inlines.Clear(); int at = 0;
        foreach (var (start, length) in Core.Search.Marks(name, match))
        {
            t.Inlines.Add(name[at..start]); var hit = new System.Windows.Documents.Run(name.Substring(start, length)) { FontWeight = FontWeights.SemiBold }; hit.SetResourceReference(System.Windows.Documents.TextElement.BackgroundProperty, "MatchHighlightFillBrush"); t.Inlines.Add(hit); at = start + length;
        }
        t.Inlines.Add(name[at..]);
    }));
    public static void SetOf(DependencyObject d, LabelText v) => d.SetValue(OfProperty, v);
    public static LabelText GetOf(DependencyObject d) => (LabelText)d.GetValue(OfProperty);
}
[MarkupExtensionReturnType(typeof(string))]
public sealed class TextExtension(string key) : MarkupExtension { public override object ProvideValue(IServiceProvider s) => L.T(key); }

/// <summary>Copie les jetons « Dark.* » ou « Light.* » vers les clés sans préfixe utilisées par l'interface.</summary>
static class Theme
{
    public static bool Animations => SystemParameters.ClientAreaAnimation;
    static bool Reg(string name) => Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", name, 1) is int v && v != 0;
    public static bool LightTaskbar => Reg("SystemUsesLightTheme");

    public static void Apply(Settings s)
    {
        var choice = s.Theme;
        var app = Application.Current.Resources; var tokens = app.MergedDictionaries[0]; bool contrast = SystemParameters.HighContrast;
        string from = choice == ThemeChoice.Light || (choice == ThemeChoice.Auto && Reg("AppsUseLightTheme")) ? "Light." : "Dark.";
        foreach (string key in tokens.Keys.OfType<string>().Where(k => k.StartsWith(from, StringComparison.Ordinal)).ToList())
        {
            var name = key[from.Length..];
            app[name] = contrast && name.EndsWith("Brush", StringComparison.Ordinal) ? HighContrast(name[..^5]) : tokens[key];
        }
        foreach (Window w in Application.Current.Windows) Frame(w);
        app["IconTintBrush"] = Brushes.Transparent; app["IconTintShown"] = Visibility.Collapsed; // une zone teintée remplace ces deux valeurs chez elle
        app["SelectedTextBrush"] = contrast ? SystemColors.HighlightTextBrush : app["TextBrush"]; // texte posé sur NavSelectedBrush
        app["ZoneLine"] = new Thickness(contrast ? 2 : 1);
        string? font = string.IsNullOrWhiteSpace(s.TitleFont) || s.TitleFont.IndexOfAny(['#', '/', '\\']) >= 0 ? null : s.TitleFont.Replace(",", ",,"); // un nom, jamais un chemin
        if (font != null && new Typeface(font).TryGetGlyphTypeface(out var face) && face.Symbol) font = null; // Wingdings et autres dessins : un titre doit rester lisible
        app["TitleFont"] = font != null ? new FontFamily($"{font}, {tokens["Font.Text"]}") : tokens[s.TitleBold || s.TitleItalic ? "Font.Text" : "Font.TextSemibold"]; // la police semi-grasse n'a pas d'italique ; police désinstallée : la suivante prend le relais
        app["TitleWeight"] = s.TitleBold ? FontWeights.Bold : font != null ? FontWeights.Normal : FontWeights.SemiBold; app["TitleStyle"] = s.TitleItalic ? FontStyles.Italic : FontStyles.Normal;
        app["TitleAlign"] = s.TitleAlign switch { TitleAlign.Center => TextAlignment.Center, TitleAlign.Right => TextAlignment.Right, _ => TextAlignment.Left };
    }
    /// <summary>Barre de titre de Windows assortie au thème.</summary>
    public static void Frame(Window w)
    {
        if (w.WindowStyle == WindowStyle.None) return;
        int dark = Application.Current.Resources["WindowColor"] is Color { R: < 128 } ? 1 : 0; Shell.Native.DwmSetWindowAttribute(new System.Windows.Interop.WindowInteropHelper(w).EnsureHandle(), 20, ref dark, 4);
    }
    static Brush HighContrast(string n) => n switch
    {
        "Accent" or "AccentText" or "AccentHover" or "AccentPressed" or "AccentPrimaryFill" or "NavSelected" or "ZoneActiveBorder" or "ZoneSnapGuide" => SystemColors.HighlightBrush,
        "ZoneSelectionFill" or "ZoneDropFill" or "ZoneHoverFill" or "ZoneInnerHighlight" or "MatchHighlightFill" => Brushes.Transparent, // la sélection se lit à son contour
        "OnAccent" or "OnAccentPrimaryFill" => SystemColors.HighlightTextBrush, "Disabled" => SystemColors.GrayTextBrush,
        "Border" or "Divider" or "ControlBorder" or "ZoneOuterBorder" => SystemColors.WindowFrameBrush,
        "Text" or "Muted" or "Ok" or "Warning" or "Danger" or "DangerOnFill" or "ZoneMuted" or "ZoneAccentText" => SystemColors.WindowTextBrush,
        _ => SystemColors.WindowBrush,
    };
}
