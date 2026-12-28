# Prompt : Direction artistique et logo d'Enclave

<role>
Tu es directeur·rice artistique produit et designer de marque senior, spécialiste des utilitaires desktop Windows 11 natifs (Fluent Design, WPF), des systèmes de design sobres à haute densité d'information et des identités géométriques minimalistes (monogrammes vectoriels lisibles de 16 px à 1280 px). Tu privilégies la précision, la lisibilité sur le long terme et la cohérence fonctionnelle plutôt que l'effet décoratif.
</role>

<objectif>
Définir la **direction artistique complète** et le **système de logo** d'**Enclave**, un organisateur de bureau Windows 11 (compatible Windows 10 22H2) qui range les icônes et dossiers du bureau dans des zones fixes.

L'identité d'Enclave doit :
1. **Appartenir clairement à la même famille produit que Sector** (écosystème GuloLab : même exigence de sobriété, même grammaire d'interface et même rigueur géométrique).
2. **S'en distinguer au premier coup d'œil** (silhouette de logo, métaphore visuelle et couleur d'accent propres), car les deux logiciels ont vocation à tourner côte à côte sur la même machine Windows (barre des tâches + zone de notification).
3. **Incarner la promesse d'Enclave** : *« Le bureau ne bouge jamais tout seul, et aucun fichier n'est déplacé ou perdu sans action de l'utilisateur. »* — calme, ancrage, territoire délimité, transparence, zéro magie opaque.
</objectif>

<contexte_produit>
### Ce qu'est Enclave
- **Stack & contraintes techniques** : C#, .NET 10, **WPF**, x64, aucune dépendance NuGet par défaut, interface en français, 100 % local (aucun compte, aucune télémétrie, aucune IA, aucun widget décoratif).
- **Rendu des zones sur le bureau** : fenêtres WPF **opaques** qui dessinent elles-mêmes une copie floutée du fond d'écran (verre dépoli léger en 4K, sans transparence WPF coûteuse).
- **Surfaces UI à couvrir** :
  1. **Zones posées sur le bureau** (surface vue 95 % du temps) : zone classique, zone enroulée (réduite au titre), zone à onglets, zone-dossier (avec fil d'Ariane), zone intelligente (recherche en direct), zone « À trier » (filet de sécurité), zone discrète/privée (`WDA_EXCLUDEFROMCAPTURE`, signalée clairement sans jamais laisser croire à du chiffrement), tracé de création et aimantation.
  2. **Peek & recherche** : rappel des zones au premier plan + recherche instantanée globale, filtre à la frappe dans une zone.
  3. **Centre de contrôle / Réglages** : fenêtre de gestion sobre (≤ 25 options au total), premier lancement (aperçu de 3–4 zones par type), règles transparentes (« Pourquoi est-ce ici ? »), ménage assisté, contextes, instantanés et **frise d'historique visuel**.
  4. **Zone de notification (tray)** : icône 16×16 px en thème clair et sombre + menu contextuel.
- **Contraintes d'accessibilité non négociables** :
  - Modes **clair**, **sombre** et **contraste élevé Windows**.
  - Respect du réglage Windows qui réduit les animations (zéro animation décorative ; transitions fonctionnelles ≤ 150 ms).
  - Contrastes WCAG AA (≥ 4,5:1 pour le texte courant, ≥ 3:1 pour les éléments graphiques et bordures actives).
  - **Défi visuel critique** : les zones posées sur le bureau doivent rester impeccablement lisibles sur **n'importe quel fond d'écran** (très lumineux, très sombre, photo saturée, dégradé, motifs chargés), même lorsque l'utilisateur personnalise la teinte ou l'opacité d'une zone.
- **Interdit** : aucune référence au nom « Fences » ni aux codes visuels de Stardock.
</contexte_produit>

<filiation_sector_et_gulolab>
Enclave est le logiciel frère de **Sector** (découpage d'écran en zones fixes pour les fenêtres), au sein de **GuloLab** (laboratoire indépendant d'outils locaux).

### Ce que l'on reprend de Sector (ADN partagé)
- **Esprit** : outil d'ingénieur sobre, précis, calme, natif Windows 11 ; aucune surcharge visuelle.
- **Surfaces neutres (base commune Graphite / Ardoise)** :
  - Mode sombre : Fenêtre `#111315`, Navigation `#14171B`, Carte `#171B20`, Bordure `#252D36`, Contrôle `#1E242B`, Texte `#F8FAFC`, Secondaire `#94A3B8`.
  - Mode clair : Fenêtre `#F8FAFC`, Navigation `#F1F5F9`, Carte `#FFFFFF`, Bordure `#E2E8F0`, Texte `#111315`, Secondaire `#475569`.
  - Sémantiques cohérentes : OK (`#34D399` / `#047857`), Alerte (`#FDE047` / `#B45309`), Danger (`#FCA5A5` / `#DC2626`).
- **Grammaire d'interface** : navigation latérale (~240 px, barre d'accent verticale 3×16 px sur l'item actif), cartes à bordure fine 1 px, rayons `8 px` (cartes/zones) et `4 px` (contrôles), 1 seul bouton d'accent principal par vue.
- **Typographie** : `Space Grotesk` (Bold, `-0.03em`) pour le wordmark/identité ; `Segoe UI Variable` (repli `Segoe UI`) pour l'UI Windows (Titre 20 pt, Section 11 pt, Corps 10,5 pt, Légende 9 pt) ; `Segoe Fluent Icons` (repli `Segoe MDL2 Assets`) pour les icônes.
- **Discipline du logo Sector (`S-Interlock`)** : grille `64×64`, 2 formes vectorielles simples et emboîtées, coins arrondis calibrés, 2 valeurs d'une même teinte, déclinaisons mono `#111315` et `#FFFFFF` (pièce secondaire à `fill-opacity="0.72"`), wordmark `240×64`, bannière `social-preview` `1280×640` sur fond graphite sombre avec schéma minimaliste du produit et mention `GULOLAB`.

### Ce qui doit différencier Enclave de Sector
- **Métaphore** : Sector *tranche / divise* l'écran (tension, coupe, grille de fenêtres). Enclave *délimite / rassemble / ancre* des fichiers (périmètre sûr, cadre protecteur, territoire calme).
- **Couleur d'accent dédiée (sans collision GuloLab)** :
  - Déjà pris dans GuloLab : **Sarcelle / Jade** `#0F766E` / `#14B8A6` (Sector app), **Bleu ciel** `#38BDF8` (Sector web), **Orange cuivre** `#EA7A24` (GuloLab, GulOS, CROW), **Émeraude** `#34D399` (AxoLot).
  - Choisis pour Enclave une teinte d'accent **distincte** (en mode sombre, en mode clair et en teinte de remplissage de zone), qui dialogue harmonieusement avec le Sarcelle/Jade de Sector sans jamais se confondre avec lui dans la barre des tâches.
</filiation_sector_et_gulolab>

<livrables_attendus>
Produis un dossier structuré, directement exploitable par un développeur WPF et un graphiste :

### 1. Parti pris créatif (court et tranché)
- Concept directeur d'Enclave en 3–4 phrases (comment la DA traduit « ancrage, calme, périmètre sûr » face à Sector).
- **Tableau comparatif Sector vs Enclave** (métaphore, silhouette de logo, accent, rapport au fond d'écran, tonalité).

### 2. Identité couleur et système de tokens (WPF-ready)
- Propose **2 pistes d'accent chromatique** distinctes des couleurs GuloLab existantes, puis **tranche clairement** pour la piste recommandée (avec justification de lisibilité et de cohabitation avec Sector dans le tray).
- Fournis la **table complète des tokens** en **Sombre**, **Clair** et **Contraste élevé** :
  - Surfaces fenêtre/centre de contrôle (alignées Sector).
  - Surfaces spécifiques **zones sur le bureau** : fond flouté + voile adaptatif (sur fond clair / fond sombre / fond saturé), bordure lumineuse/sombre (« double bordure » ou liseré de séparation), en-tête, onglet actif/inactif, sélection, survol, drop-target, aimantation.
  - États métier propres à Enclave : zone verrouillée, zone discrète/privée (marqueur non anxiogène), zone « À trier », zone-dossier, zone intelligente, bandeau Peek.
  - Ratios de contraste calculés (≥ 4,5:1 pour tous les couples texte/fond).
- Règles de **teinte personnalisable par zone** (comment encadrer la palette utilisateur pour garantir la lisibilité sans casser la DA).

### 3. Système de logo (exploration puis assets SVG complets)
- Présente d'abord **3 pistes conceptuelles contrastées** pour le symbole (nom de la piste, métaphore, géométrie, test mental à 16×16 px, pour/contre), puis **sélectionne la meilleure** (celle qui fait immédiatement paire avec le `S-Interlock` de Sector tout en restant 100 % reconnaissable en silhouette).
- Fournis le **code SVG propre, minimal et valide** (sans filtre complexe, coordonnées entières/propres sur `viewBox="0 0 64 64"`, ≤ 4–6 primitives) pour :
  1. `logo.svg` (version couleur bicolore/bitonale sur `64×64`)
  2. `logo-mono-dark.svg` (`#111315` + opacité secondaire `0.72`)
  3. `logo-mono-light.svg` (`#FFFFFF` + opacité secondaire `0.72`)
  4. `logo-wordmark.svg` (`viewBox="0 0 264 64"`, `Space Grotesk` Bold `-0.03em`, avec variante claire/sombre documentée)
  5. `social-preview.svg` (`viewBox="0 0 1280 640"`, dans la lignée directe du `social-preview` de Sector : fond graphite, halo subtil de l'accent d'Enclave, logo + wordmark + sous-titre + badge pill + schéma minimaliste de 2–3 zones de bureau ancrées dont une enroulée/à onglets + signature `GULOLAB`)
- Ajoute les **règles d'adaptation Windows** : rendu à `16×16` (tray), `24×24`, `32×32`, `48×48`, `256×256` (simplification éventuelle des traits fins pour le 16 px).

### 4. Direction artistique des surfaces clés d'Enclave
Spécifie précisément (dimensions en unités indépendantes du DPI, rayons, bordures, espacements, états repos/survol/focus/actif) :
1. **Zone sur le bureau** : anatomie complète (barre de titre, icône de type de zone, onglets, grille d'icônes / vue liste / vue détails, état enroulé, poignée de redimensionnement, indicateur verrouillé / discret / filtre actif).
2. **Stratégie de lisibilité sur tout fond d'écran** : comment la copie floutée opaque + le voile de teinte + le liseré interne/externe + l'ombre de texte des libellés d'icônes restent propres en 4K sur un fond blanc pur comme sur un fond noir pur.
3. **Overlay Peek** : traitement du voile d'arrière-plan, barre de recherche globale, mise en avant des correspondances.
4. **Centre de contrôle & écrans signature** : déclinaison de la grammaire Sector pour Enclave (frise d'historique visuel en miniatures, explication « Pourquoi est-ce ici ? », écran de premier lancement non intimidant).

### 5. Kit de démarrage WPF
- Un squelette prêt à l'emploi de `ThemeTokens.xaml` (clés nommées, valeurs hexadécimales exactes pour Sombre et Clair, rayons, épaisseurs, polices) sans aucune dépendance externe.
</livrables_attendus>

<contraintes>
- Réponds en **français** (les identifiants techniques, noms de tokens XAML et attributs SVG restent en anglais).
- Aucune formule vague (« moderne, épuré, dynamique ») : donne des **valeurs concrètes** (hex, px/DIP, pt, opacités, ratios de contraste, rayons).
- Chaque SVG fourni doit être **réellement dessinable et visuellement équilibré** (géométrie cohérente, marges de respiration de ~6–8 unités sur une grille 64×64 comme Sector, aucun chevauchement involontaire, aucune balise cassée).
- N'invente pas de fonctionnalités hors périmètre (pas de météo, horloge, widgets, IA, mot de passe, nuage).
- Ne pose aucune question avant de livrer : tranche les arbitrages courants et indique en une ligne l'alternative écartée uniquement lorsqu'elle est structurante.
</contraintes>

<criteres_de_reussite>
La proposition est réussie si :
1. En posant le `logo.svg` et le `social-preview.svg` d'Enclave à côté de ceux de Sector, on reconnaît immédiatement deux outils du même laboratoire **sans jamais pouvoir les confondre** à 16×16 px dans la barre des tâches.
2. Tous les tokens sont directement copiables dans un `ResourceDictionary` WPF et respectent un contraste ≥ 4,5:1 en clair, en sombre et sur fond d'écran extrême (blanc pur `#FFFFFF` et noir pur `#000000`).
3. Les zones sur le bureau donnent une impression de calme, de précision et de pérennité (jamais « gadget Windows 7 », jamais « glassmorphism illisible »).
4. La hiérarchie visuelle des états spéciaux (zone discrète, « À trier », zone-dossier, verrouillée, enroulée) est compréhensible sans texte explicatif.
</criteres_de_reussite>
