# Enclave — Direction artistique et système d'identité visuelle

Version 2.0 · Filiation : **Sector** (`F:\SplitScreen\SplitScreen`) / écosystème **GuloLab** · Cible : **Windows 11 / 10 22H2 (WPF, .NET 10)**.

---

## 1. Parti pris créatif

**Concept directeur : « Territoire ancré, verre calme ».**  
Là où **Sector** découpe l'espace en cases rigides pour contraindre des fenêtres actives, **Enclave** trace un périmètre protecteur autour de fichiers qui doivent rester en place. Le langage visuel traduit cette promesse par une architecture géométrique précise (grille 8 px, rayons 8/4 px, enceinte à becs d'ancrage, double liseré et filet spéculaire supérieur), une retenue chromatique stricte (base graphite/ardoise commune à Sector, accent **Indigo minéral / Pervenche** en 3 valeurs lumineuses) et une lisibilité garantie sur tout fond d'écran grâce à une copie floutée **opaque** doublée d'un voile calibré et d'un grain anti-banding discret. Aucun effet décoratif, aucune animation gratuite : chaque pixel indique un état réel (verrouillé, enroulé, filtré, exclu des captures).

### Comparatif Sector vs Enclave

| Dimension | Sector | Enclave |
|---|---|---|
| **Métaphore** | *Trancher / diviser* un écran large en cellules | *Délimiter / rassembler / ancrer* des fichiers dans un périmètre sûr |
| **Silhouette de logo** | `S-Interlock` : deux rubans en « S » qui se croisent en tension | `E-Enclave` : enceinte à becs d'ancrage retenant une barre centrale et une tuile d'ancrage |
| **Accent officiel** | Sarcelle `#0F766E` / Jade `#14B8A6` (web `#38BDF8`) | Indigo `#4338CA`–`#5B52F0` / Pervenche `#6366F1`–`#818CF8` / Clair `#A5B4FC`–`#C7D2FE` |
| **Rapport au fond d'écran** | Superposition temporaire déclenchée au glisser ou par raccourci | Surfaces permanentes (95 % du temps à l'écran) posées sur le bureau |
| **Tonalité** | Instrument d'agencement, réactif et géométrique | Coffret de rangement architectural, stable et rassurant |
| **Stack UI** | .NET 10 WinForms (Windows) / Avalonia (Linux) | .NET 10 WPF (Windows 11 / 10 22H2) |

---

## 2. Identité couleur et système de tokens

### 2.1 Arbitrage de l'accent

Couleurs déjà occupées dans GuloLab (`F:\GuloLab\packages\ui\node_modules\@gulolab\data\src\sites.ts` et `Widgets.cs`) : **Orange cuivre** `#EA7A24` (GuloLab, GulOS, CROW), **Émeraude** `#34D399` (AxoLot), **Sarcelle / Jade** `#0F766E` / `#14B8A6` (Sector app), **Bleu ciel** `#38BDF8` (Sector web).

| Piste | Teinte (clair / sombre) | Cohabitation avec Sector (16 px) | Décision |
|---|---|---|---|
| **Piste A — Indigo minéral / Pervenche** | `#4F46E5` / `#818CF8` (`#4338CA` texte clair) | **Excellente** : séparation nette sur le cercle chromatique (~80° d'écart avec le Sarcelle `#14B8A6`), zéro confusion dans le tray | **Retenue** |
| **Piste B — Ambre minéral** | `#B45309` / `#F59E0B` | Risquée : collision directe avec l'Orange `#EA7A24` de GuloLab/CROW et avec la couleur sémantique `Warning` (`#FDE047` / `#B45309`) | Écartée |

### 2.2 Table complète des tokens et contrastes WCAG AA

Tous les ratios sont calculés en luminance relative sRGB (formule W3C WCAG 2.1). Seuil texte courant : **≥ 4,5:1**.

#### Accent & Centre de contrôle (base neutre alignée Sector)

| Token | Sombre | Ratio (Sombre) | Clair | Ratio (Clair) | Contraste élevé |
|---|---|---|---|---|---|
| `Accent` (icône, repère) | `#6366F1` | — | `#4F46E5` | — | `Highlight` |
| `AccentText` (liens, focus, bouton principal) | `#818CF8` | **6,24:1** / `Window` · **5,80:1** / `Card` | `#4338CA` | **7,55:1** / `Window` · **7,90:1** / `Card` | `Highlight` |
| `AccentHover` / `AccentPressed` | `#939DF9` / `#A5AEFA` | — | `#3730A3` / `#312E81` | — | `Highlight` |
| `AccentPrimaryFill` (alt. bouton profond) | `#4F46E5` | **6,29:1** avec `#FFFFFF` | `#4338CA` | **7,90:1** avec `#FFFFFF` | `Highlight` |
| `OnAccent` (texte sur `AccentText`) | `#111315` | **6,24:1** | `#FFFFFF` | **7,90:1** | `HighlightText` |
| `Window` / `Content` | `#111315` | — | `#F8FAFC` | — | `Window` |
| `Nav` | `#14171B` | — | `#F1F5F9` | — | `Window` |
| `NavHover` | `#1B2027` | — | `#E2E8F0` | — | `HotTrack` |
| `NavSelected` | `#1E2233` | **15,07:1** (`Text`) · **6,15:1** (`Muted`) | `#E0E7FF` | **15,11:1** (`Text`) · **6,15:1** (`Muted`) | `Highlight` |
| `Card` / `CardHover` | `#171B20` / `#1C2229` | — | `#FFFFFF` / `#F8FAFC` | — | `Window` |
| `Border` / `Divider` | `#252D36` / `#202730` | — | `#E2E8F0` / `#E2E8F0` | — | `WindowFrame` |
| `Subtle` / `SubtleHover` / `SubtlePressed` | `#1E242B` / `#27303A` / `#191F26` | — | `#FFFFFF` / `#F1F5F9` / `#E2E8F0` | — | `Control` |
| `ControlBorder` | `#303A46` | — | `#CBD5E1` | — | `ActiveBorder` |
| `Text` | `#F8FAFC` | **17,80:1** / `Window` · **16,53:1** / `Card` | `#111315` | **17,80:1** / `Window` · **18,62:1** / `Card` | `WindowText` |
| `Muted` | `#94A3B8` | **7,26:1** / `Window` · **6,75:1** / `Card` | `#475569` | **7,24:1** / `Window` · **7,58:1** / `Card` | `WindowText` |
| `Disabled` | `#64748B` | Désactivé (exempt WCAG) | `#94A3B8` | Désactivé | `GrayText` |
| `KbdFill` / `KbdBorder` | `#1E242B` / `#334155` | — | `#F1F5F9` / `#CBD5E1` | — | `Control` |
| `Ok` / `OkFill` | `#34D399` / `#12362A` | **6,88:1** | `#047857` / `#D1FAE5` | **4,84:1** | `WindowText` / `Window` |
| `Warning` / `WarningFill` | `#FDE047` / `#3B3116` | **9,73:1** | `#B45309` / `#FEF3C7` | **4,51:1** | `WindowText` / `Window` |
| `Danger` / `DangerFill` | `#FCA5A5` / `#3F1D21` | **7,85:1** | `#DC2626` / `#FEE2E2` | **4,83:1** / `#FFFFFF` (`#B91C1C` **5,30:1** sur `DangerFill`) | `WindowText` / `Window` |

> **Note WCAG** : en mode clair, `Light.Danger` (`#DC2626`) reste aligné sur Sector pour le texte destructeur sur fond blanc (**4,83:1**). Pour un texte posé sur `Light.DangerFill` (`#FEE2E2`), utiliser `Light.DangerOnFill` (`#B91C1C`, **5,30:1**).

#### Zones posées sur le bureau (pires cas : `#FFFFFF` en sombre, `#000000` en clair)

| Token | Sombre | Pire cas mesuré (`#FFFFFF`) | Clair | Pire cas mesuré (`#000000`) | Contraste élevé |
|---|---|---|---|---|---|
| `ZoneBodyScrim` | `#AD111315` (68 %) | `Text` **6,12:1** | `#C2F8FAFC` (76 %) | `Text` **10,01:1** | `WindowBrush` (100 %) |
| `ZoneBodyScrim` (min. `0.62`) | 62 % | `Text` **4,97:1** | 62 % | `Text` **6,69:1** | `WindowBrush` (100 %) |
| `ZoneHeaderScrim` | `#D1111315` (82 %) | `Text` **10,28:1** | `#DBF8FAFC` (86 %) | `Text` **12,89:1** | `WindowBrush` (100 %) |
| `ZoneMuted` (méta, onglet inactif) | `#E2E8F0` | **5,19:1** corps · **8,82:1** en-tête | `#334155` | **5,57:1** corps · **7,18:1** en-tête | `WindowTextBrush` |
| `ZoneAccentText` (onglet actif, lien) | `#A5B4FC` | **5,39:1** en-tête | `#4338CA` | **5,47:1** en-tête | `HighlightBrush` |
| `ZoneOuterBorder` / `ZoneInnerHighlight` | `#73000000` / `#1AFFFFFF` | — | `#29111315` / `#BFFFFFFF` | — | `ActiveBorderBrush` (2 px) |
| `ZoneActiveBorder` / `ZoneSnapGuide` | `#818CF8` | — | `#4338CA` | — | `HighlightBrush` (2 px) |
| `ZoneSelectionFill` / `ZoneDropFill` | `#33818CF8` / `#386366F1` | — | `#264F46E5` / `#294F46E5` | — | `HighlightBrush` |
| `FilterBarFill` / `MatchHighlightFill` | `#E6171B20` / `#40818CF8` | — | `#F0FFFFFF` / `#334F46E5` | — | `WindowBrush` / `HighlightBrush` |
| `PeekBackdrop` / `Opacity.PeekDimmed` | `#6B0B0E13` (42 %) / `0.35` | — | `#52111315` (32 %) / `0.35` | — | Aucun |
| `IconLabelShadow` | `#D9000000` (85 %) | — | `#99FFFFFF` (60 %) | — | Aucun |

### 2.3 Matériaux, élévations et micro-finitions

- **Frosted Graphite** : texture de zone composée de 4 couches (copie floutée du fond d'écran, voile calibré + tint optionnel, double bordure + filet spéculaire supérieur `1 px` `Size.ZoneTopSpecularHeight`, et **grain anti-banding `1,8 %`** `Size.ZoneNoiseOpacity` pour éviter les aplats en bandes sur les dégradés 4K).
- **3 niveaux d'élévation** (ombres portées neutres, jamais colorées) :
  1. **Niveau 1 — Zone posée** : `Elevation.ZoneShadowBlur = 18`, opacité `0.32`.
  2. **Niveau 2 — Flyout / Popover** (« Pourquoi est-ce ici ? », menu contextuel) : `Elevation.FlyoutShadowBlur = 24`.
  3. **Niveau 3 — Overlay Peek** (barre de recherche globale, zones rappelées au premier plan) : `Elevation.PeekShadowBlur = 36`, opacité `0.48`.
- **Touches clavier (`<kbd>`)** : hauteur `20–22 DIP`, rayon `4 px`, bordure `1 px` `KbdBorder`, fond `KbdFill`, police `Font.Mono` `10–11 px` (ex. `Ctrl+Maj+E`, `Échap`).
- **Mouvement fonctionnel uniquement** : `Hover 90 ms`, `RollUp 140 ms`, `Peek 120 ms` — **forcés à `0 ms`** dès que `SystemParameters.ClientAreaAnimation == false`.

### 2.4 Règles de teinte personnalisable par zone

8 teintes calibrées (aucun sélecteur RGB libre en mode standard). La teinte s'applique uniquement en **liseré 2 px** (bord gauche ou filet haut d'en-tête), en soulignement d'onglet actif et en **tint subtil de 8 à 12 %** dans `ZoneBodyScrim`. Curseur d'opacité borné à **[62 % ; 100 %]** (`Size.ZoneMinOpacity = 0.62`).

| Nom | Sombre (`ZoneTint.Dark.*`) | Clair (`ZoneTint.Light.*`) | Usage typique |
|---|---|---|---|
| **Graphite** | `#64748B` | `#475569` | Neutre, défaut discret |
| **Indigo** | `#818CF8` | `#4F46E5` | Défaut Enclave, zones principales |
| **Sarcelle** | `#2DD4BF` | `#0F766E` | Outils, dev, utilitaires |
| **Ardoise Bleue** | `#60A5FA` | `#2563EB` | Documentation, références |
| **Émeraude** | `#34D399` | `#059669` | Validé, actif, finance |
| **Ambre** | `#FBBF24` | `#B45309` | « À trier », attention |
| **Prune** | `#C084FC` | `#7E22CE` | Création, médias |
| **Terracotta** | `#FB923C` | `#C2410C` | Prioritaire, temporaire |

---

## 3. Système de logo : `E-Enclave` (v2)

### 3.1 Évolution depuis la v1 et comparaison des pistes

La piste initiale en « C + pilule simple » (v1) était propre mais trop élémentaire face à la tension architecturale de `S-Interlock`. La **v2 `E-Enclave`** passe à **3 pièces verrouillées dans la grille `64×64`** :
1. **Enceinte à becs d'ancrage** (`x: 8..56`, `y: 6..58`, bras `11 u`) : deux crans de retenue symétriques à droite (`y: 6..22` et `y: 42..58`) matérialisent le verrouillage spatial et donnent une silhouette sculptée reconnaissable instantanément.
2. **Barre d'enclave centrale** (`x: 25`, `y: 27`, `16×10`, `rx=3`) : forme l'axe du « E » avec une gouttière gauche de `6 u`.
3. **Tuile d'ancrage** (`x: 46`, `y: 27`, `10×10`, `rx=3`) : alignée au pixel sur la colonne des deux becs (`x: 46..56`, gouttières de `5 u` de tous les côtés), elle évoque l'icône posée et maintenue dans son enclave.

| Piste | Métaphore & géométrie | Verdict |
|---|---|---|
| **`E-Enclave` v2 (3 pièces à becs)** | Enceinte à becs d'ancrage + barre centrale + tuile `10×10` alignée sur les becs | **Retenue** : équilibre architectural, profondeur par 3 dégradés/opacités, paire idéale avec `S-Interlock` |
| `E-Enclosure` v1 (2 pièces) | Cadre « C » simple + pilule centrale | Remplacée (jugée trop simple) |
| `Corner-Anchors` | 4 équerres + carré central | Écartée (trop proche de l'imaginaire capture de **CROW**) |
| `Nested-Frames` | Deux carrés imbriqués | Écartée (générique, pas de lecture « E ») |

### 3.2 Déclinaisons et fichiers (`F:\Enclave\assets\`)

| Fichier | Usage | Spécification |
|---|---|---|
| [`assets/logo.svg`](assets/logo.svg) | Marque vectorielle nue, doc, petit format | `64×64`, 3 dégradés linéaires : Cadre `#4338CA→#5B52F0`, Barre `#6366F1→#818CF8`, Tuile `#A5B4FC→#C7D2FE` |
| [`assets/app-icon.svg`](assets/app-icon.svg) | Icône d'application Windows 11 (`.ico` `32–256 px`, Démarrer, barre des tâches) | `256×256`, tuile squircle `rx=52` graphite-indigo `#1B2030→#0E1118`, micro-grille `24×24`, halo radial Indigo, rebord spéculaire et `E-Enclave` ombré |
| [`assets/logo-mono-dark.svg`](assets/logo-mono-dark.svg) | Tray mode clair, impression sombre | `64×64`, `#111315` avec hiérarchie `1.00 / 0.74 / 0.46` |
| [`assets/logo-mono-light.svg`](assets/logo-mono-light.svg) | Tray mode sombre, fond foncé | `64×64`, `#FFFFFF` avec hiérarchie `1.00 / 0.74 / 0.46` |
| [`assets/logo-wordmark.svg`](assets/logo-wordmark.svg) | En-tête de doc / README (clair) | `268×64`, `E-Enclave` dégradé + `Enclave` en `Space Grotesk` Bold 38 px, `-0.03em` |
| [`assets/social-preview.svg`](assets/social-preview.svg) | Aperçu GitHub / partage `1280×640` | Fond `#111315` + micro-grille `32×32` masquée, halos Indigo, mini-barre Peek, zone `Projets \| Docs \| Outils` avec 6 icônes vectorielles typées, `À trier · 3` enroulée, `Privé` (œil barré) et `Récents · 7 jours` |

### 3.3 Adaptation Windows (`.ico` & tray)

- **Exécutable (`enclave.ico`)** : embarquer `app-icon.svg` rasterisé pour **`32×32`, `48×48`, `256×256`**, et `logo.svg` (monogramme nu, sans tuile) pour **`16×16` et `24×24`** afin de préserver un contraste maximal sur la barre des tâches.
- **Tray** : `logo-mono-light.svg` sur barre des tâches sombre, `logo-mono-dark.svg` sur barre claire (`SystemUsesLightTheme`). État « zones masquées » : opacité réduite à `45 %`.

---

## 4. Direction artistique des 4 écrans clés

### 4.1 Zones posées sur le bureau (en DIP à 96 dpi)

- **Boîte externe** : rayon `8 px`, double bordure (`ZoneOuterBorder` `1 px` + `ZoneInnerHighlight` `1 px`) + filet spéculaire supérieur `1 px`.
- **Barre de titre** (`34 px`, compacte `30 px`) : fond `ZoneHeaderScrim`, séparateur bas `1 px`. Supporte les **onglets** (`Projets` actif souligné `2 px` + `Docs` + `Outils`), le **fil d'Ariane** cliquable (`Bureau › Projets`) pour les zones-dossier, et l'état **enroulé** (chevron `\uE70D`). Titre à gauche en semi-gras par défaut ; un réglage global le centre sur la zone ou le met à droite, en gras, en italique ou dans une autre police (onglets et fil d'Ariane restent à gauche).
- **Vues** : *Icônes* (cellule `88×84 DIP`, icône `40×40`, libellé `12 px` 2 lignes max avec `IconLabelShadow`), *Liste* (`28 DIP/ligne`), *Détails* (Nom / Modifié / Taille).
- **États métier** (lisibles sans texte) :
  - **Enroulée** : réduite à `34 px` + chevron `\uE70D`.
  - **Verrouillée** : cadenas `\uE72E` (`11 px`) à droite du titre (position figée).
  - **Discrète / privée** (`WDA_EXCLUDEFROMCAPTURE`) : **œil barré `\uED1A`** + bordure pointillée `4 3` (**jamais de cadenas** ; mention explicite : *« Masquée des captures et partages d'écran — ce n'est pas un chiffrement. »*).
  - **« À trier »** : liseré gauche `3 px` Ambre (`#FDE047` / `#B45309`) + pilule de compteur opaque (`WarningFill`).
  - **Zone-dossier / intelligente** : icône `\uE8B7` (fil d'Ariane) ou `\uE721` (sous-libellé `Font.Mono` `10 px`, ex. `7 jours · 12 éléments`).
  - **Filtre à la frappe** : bandeau `28 px` `FilterBarFill` en haut du corps (`Entrée` ouvre, `Échap` rétablit), correspondances surlignées par `MatchHighlightFill`.
  - **Popover « Pourquoi est-ce ici ? »** : carte flottante niveau 2 (`Elevation.FlyoutShadowBlur = 24`), icône info, explication en une phrase (ex. *« Règle Factures : extension .pdf »*) + action *Voir la règle*.
  - **Aimantation & drop** : guide magnétique `1 px` `ZoneSnapGuide` (seuil `10 DIP`) ; drop-target `ZoneDropFill` + contour `2 px` `ZoneActiveBorder`.

### 4.2 Overlay Peek

- Voile `PeekBackdrop` (`42 %` sombre / `32 %` clair) couvrant l'écran actif.
- Barre de recherche flottante (`560×44 DIP`, rayon `8 px`, élévation niveau 3, contour `1 px` `ZoneActiveBorder`) avec touches `<kbd>Échap</kbd>`.
- Correspondances encadrées + surlignées (`MatchHighlightFill`) ; éléments non correspondants atténués à `35 %` (`Opacity.PeekDimmed`).

### 4.3 Centre de contrôle (6 pages alignées Sector, ≤ 25 options)

- Barre latérale `240 DIP` (`Nav`) : *Accueil*, *Zones & écrans*, *Règles*, *Historique*, *Ménage*, *Options*, avec barre d'accent verticale `3×16 DIP` sur l'item actif.
- **Accueil** : bandeau d'état (zones actives, compteurs *zones / règles / instantanés*, actions *Masquer les zones* / *Créer une zone*), aperçu multi-écrans.
- **Frise d'historique visuel** : rangée de cartes miniatures (`160×100 DIP`, ratio réel de l'écran) ; **1 clic** prévisualise sans rien modifier, **2e clic / Restaurer** applique l'instantané.
- **Règles transparentes** : prévisualisation avant application, badges `<kbd>` et comptage local des règles apprises (sans IA).
- **Ménage assisté** : 3 groupes distincts (*Injoignables* — jamais nommées « cassées » —, *Raccourcis cassés*, *Doublons / oubliés 90 jours*), cases décochées par défaut, action unique *Mettre à la Corbeille*.

### 4.4 Premier lancement

Aperçu non intrusif de 3–4 zones proposées par type sur le vrai fond d'écran flouté ; 3 choix explicites : *Accepter* (bouton principal `AccentText`), *Ajuster*, *Partir d'un bureau inchangé*.

---

## 5. Kit de démarrage WPF

Le dictionnaire complet, valide XML et sans dépendance externe est fourni dans [`assets/ThemeTokens.xaml`](assets/ThemeTokens.xaml) (palettes `Dark.*`, `Light.*`, `ZoneTint.*`, `Brand.*`, `Kbd*`, `FilterBar*`, `MatchHighlight*`, `Elevation.*`, glyphes et métriques).

### Planche de revue visuelle interactive
Ouvrir [`assets/brand-preview.html`](assets/brand-preview.html) dans un navigateur (supporte aussi `?theme=light` et `?theme=dark`) pour inspecter :
1. **`E-Enclave` vs `S-Interlock`**, `app-icon.svg`, wordmarks et barres des tâches Windows 11 claire/sombre.
2. **Scènes de bureau haute fidélité** sur `#000000`, dégradé saturé et `#FFFFFF` (vraies icônes SVG typées, filtre à la frappe, fil d'Ariane, popover « Pourquoi est-ce ici ? », `À trier`, `Privé`, guide d'aimantation).
3. **Maquette complète du Centre de contrôle** (navigation, bandeau d'état, frise d'historique visuel, règles transparentes).
4. **Maquette de l'overlay Peek** (recherche globale, surlignage, atténuation `35 %`).
5. **Palette des 8 teintes**, niveaux d'élévation et **`social-preview.svg` v2**.
