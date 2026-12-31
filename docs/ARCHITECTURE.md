# Architecture

Pour qui développe Enclave. Le *pourquoi* des fonctions est dans le [PRD](PRD.md), l'apparence dans [DESIGN](../DESIGN.md), les mesures dans [PHASE-0](../PHASE-0.md).

## Vue d'ensemble

Un seul exécutable, trois modes :

| Mode | Rôle | Durée de vie |
|---|---|---|
| *(aucun)* | L'application : zones, icône de notification, réglages | Toute la session |
| `--watchdog <pid>` | Attend la fin de l'application, puis réaffiche les icônes natives | Celle de l'application |
| `--shell-host` | Affiche les menus contextuels de Windows, hors du processus principal | Démarré au premier clic droit, arrêté après 2 min sans usage |

```
src/Enclave/
  Core/    logique pure : modèle, dispositions, filtres, règles, enregistrement, annulation. Ni WPF, ni Win32.
  Shell/   Windows : bureau, icônes, fichiers, écrans, menus. Le seul endroit avec du P/Invoke.
  UI/      WPF : zones, recherche, premier lancement, réglages, thème.
tests/
  Enclave.Tests/   programme de tests de Core, sans dépendance, lancé sur la machine réelle
  vm/              essais complets dans Windows Sandbox (voir PROMPT-TESTS)
```

**Règle de dépendance :** `UI` utilise `Shell` et `Core`, `Shell` utilise `Core`, `Core` n'utilise rien.

## Les cinq décisions qui tiennent tout

### 1. La configuration est la seule vérité, et seul un geste l'écrit
Le modèle garde la position **voulue** ; les fenêtres montrent une position **calculée**. Le calcul va toujours du modèle vers l'écran. Seules les fins de geste (déplacer, redimensionner) font le chemin inverse. Un événement système relance le calcul et n'écrit jamais.

### 2. Une position appartient à un écran
Une zone retient l'identifiant matériel de son écran (`IDesktopWallpaper.GetMonitorDevicePathAt`), le coin le plus proche et sa distance à ce coin, en unités indépendantes du DPI. Si l'écran manque, elle est affichée à une place libre de l'écran principal, sans modifier le modèle.

### 3. Les zones sont des fenêtres ordinaires, au niveau du bureau
Elles restent en bas de pile. Quand Windows montre le bureau, il passe au-dessus d'une fenêtre témoin : les zones deviennent alors prioritaires, puis redescendent. Aucun rattachement à l'Explorateur, donc rien à réparer s'il redémarre, hormis retrouver sa nouvelle fenêtre.

### 4. Les fichiers restent où ils sont
Une zone classique contient des **clés** (noms Shell complets), pas des fichiers. Un élément du bureau sans zone est montré dans « À trier ». Les vraies opérations passent par `IFileOperation`, avec les mêmes questions que l'Explorateur, et la Corbeille.

### 5. Rien de lent sur le thread d'interface
Icônes, cibles de raccourcis et contenu des dossiers sont lus sur des threads dédiés. L'interface affiche d'abord le nom, puis l'icône dès qu'elle est lue.

## Les zones de la phase 2

| Sujet | Fonctionnement |
|---|---|
| **Contenu** | Un `Reader` par source : le bureau, un dossier ou une recherche. Il lit sur son propre thread, surveille le dossier et prévient l'interface. `Changed` nul veut dire « dossier introuvable ». |
| **Surveillance** | Seuls les disques fixes sont surveillés, car une surveillance empêcherait d'éjecter une clé USB. Les autres sont relus toutes les 10 s. L'attente entre deux lectures vaut au moins 20 fois le temps de calcul de la dernière : une grosse recherche ne prend jamais plus de 5 % d'un cœur. Le temps passé à attendre ne compte que jusqu'à 5 s : mesurée à l'horloge, une veille ou un disque endormi pendant une lecture laissait la zone sans mise à jour jusqu'à 10 min. |
| **Dossiers parents** | Surveiller un dossier empêche Windows de renommer ou de supprimer ceux qui le contiennent. `Lease` pose donc un verrou opportuniste (`FSCTL_REQUEST_OPLOCK`) : Windows prévient avant le renommage et attend qu'Enclave ait tout fermé, puis la zone relit. Sur un disque sans ces verrous (exFAT), le renommage reste refusé. |
| **Règles** | Évaluées à l'affichage par `Config.Distribute`, sans rien écrire. Ordre : liste de la zone (posé à la main), puis première règle vraie, puis « À trier ». Supprimer une règle rend tout comme avant. |
| **Onglets** | Des zones de même `Group`, avec la même place. `Front` désigne celle qui est affichée ; il n'y a qu'une fenêtre par groupe. Leur ordre est celui de `Config.Zones` ; il change en tirant un onglet dans sa barre, ou par Ctrl+Maj+Page préc./suiv. |
| **Dépôt sur un élément** | Un dossier, un raccourci vers un dossier local ou la Corbeille reçoivent vraiment les fichiers (`Session.Put`), avec Ctrl+Z. Dans une zone classique, les bords de la cellule servent encore à ranger à côté. Déposer sur un programme n'est pas géré. |
| **Sélection au rectangle** | Part d'un endroit vide. Ctrl inverse, Maj ajoute, Échap abandonne ; dépasser un bord fait défiler. Une ligne sortie de l'écran garde son état, car la liste ne crée que les cellules visibles. |
| **Affichage** | 300 éléments au plus par zone ; filtre et recherche portent sur la totalité. Les cellules sont créées par tranches de 40 quand le défilement s'en approche, et le champ de renommage seulement pendant un renommage : avec un dossier de 2 000 fichiers, la mémoire est passée de 167 à 81 Mo. |
| **Peek** | `RegisterHotKey`, donc aucun hook. Les zones passent au premier plan au-dessus d'un voile, qui est une fenêtre noire de Windows à opacité fixe : WPF retire la transparence à ses propres fenêtres opaques. Peek se referme dès qu'une autre application passe devant. |

## La phase 3

| Sujet | Fonctionnement |
|---|---|
| **Pourquoi est-ce ici ?** | `Config.Why` répond avec les mêmes fonctions que l'affichage : l'explication ne peut pas diverger du résultat. La date d'un placement à la main est dans `placed`, séparée des zones. |
| **Effet d'une règle** | L'éditeur travaille sur une copie. `Config.Effect` répartit le bureau deux fois, avec et sans le changement, et liste les différences. Rien n'est écrit avant « Appliquer ». |
| **Règles apprises** | `Config.Learn` compte les fichiers de même extension rangés à la main dans une zone ; au troisième, une carte propose la règle. La question est notée dans les réglages, hors de portée de Ctrl+Z : elle n'est jamais reposée. |
| **Contextes** | Trois sources : fenêtre au premier plan (l'événement déjà écouté pour l'ancrage), bureau virtuel (registre) et écrans. `Config.Shape` dit quelles zones cacher ou enrouler. La disposition est calculée **avant**, comme si le contexte n'existait pas : une zone ne peut donc pas bouger. Peek suspend les contextes. |
| **Zones discrètes** | `SetWindowDisplayAffinity`, posé avant le premier contenu affiché. Un onglet discret protège toute la fenêtre. La recherche, l'éditeur de recherche, les réglages et les cartes d'Enclave sont protégés tant qu'une zone discrète existe, même s'ils étaient déjà ouverts, et ses infobulles sont supprimées, car ce sont des fenêtres à part. Le titre de l'éditeur ne nomme pas une zone discrète : la barre des tâches le montrerait. Restent visibles dans une capture : les menus, les notifications et la boîte de Windows qui choisit un dossier, qui peuvent citer un nom de zone, de dossier ou de fichier. |
| **Ménage** | `Cleanup.Scan` lit, ne modifie rien. Un thread par disque ou serveur, 5 s pour répondre ; sans réponse, la cible est « injoignable ». Un fichier présent seulement en ligne n'est jamais lu, car le lire le téléchargerait. |
| **Historique** | Chaque vignette est dessinée depuis le JSON d'un instantané ou d'une sauvegarde, avec le calcul de disposition réel. Aucune image n'est stockée. |
| **Zones remises** | `Config.Bring` remet, depuis une disposition passée, seulement les zones supprimées depuis, avec leurs règles et leur rôle dans les contextes. Un élément rangé ailleurs entre-temps y reste. |

Dernière application utilisée : le bureau, la barre des tâches, le menu Démarrer et Enclave ne comptent pas, sinon regarder ses zones terminerait le contexte.

Si un autre logiciel tient déjà le raccourci de Peek, Windows lui donne la touche et Enclave ne la voit jamais. Enclave le signale au lancement ; dans les réglages, le champ ne change pas.

## La phase 4

| Sujet | Fonctionnement |
|---|---|
| **Boîtes Ouvrir et Enregistrer** | L'événement de premier plan déjà écouté pour l'ancrage signale la boîte ; `FileBox.Is` la reconnaît à ses contrôles. `DialogBar` se colle dessous, sans jamais prendre le clavier d'elle-même : le raccourci de Peek le lui donne. Aucun code n'est injecté : Enclave envoie à la boîte les messages d'un clic et d'une frappe. |
| **Aller au dossier** | Par la **barre d'adresse** de la boîte, jamais par le champ du nom : la boîte Enregistrer de Windows ignore un texte posé là, puis valide l'ancien nom dans l'ancien dossier. En cas d'échec, la boîte ne bouge pas. Les boîtes d'avant Vista n'ont pas de barre d'adresse ; là, le champ du nom marche, et il est rétabli ensuite. |
| **Limites de la barre** | Rien si le logiciel tourne en administrateur, car Windows interdit de lui écrire, ni avec les boîtes que certains logiciels dessinent eux-mêmes. Le nom d'une zone discrète y figure, donc la barre est alors exclue des captures. |
| **Historique d'adresses** | En se fermant, une boîte note dans l'historique de l'Explorateur (`TypedPaths`) les dossiers choisis dans la barre, comme si on les avait tapés. `FileBox.Forget` les retire aussitôt, sauf ceux qui y étaient déjà avant. Rien n'est retiré si Enclave se ferme avant la boîte. |
| **Panier** | `Zone.Basket` est une liste de chemins. Les fichiers restent dans leur dossier et dans leur zone ; seul un vrai déplacement les retire du panier. Suppr retire du panier, jamais du disque. |
| **Contenu d'un panier** | Ses fichiers viennent de partout : pas de surveillance, une relecture toutes les 10 s. Seules les dates sont lues, et un fichier inchangé n'est pas décrit à nouveau : 0,031 % du processeur au repos avec 200 fichiers. |
| **Fichier de panier renommé ou déplacé ailleurs** | `Zone.Ids` garde l'identifiant que Windows donne à chaque fichier. Si un chemin ne répond plus, `FileId.Find` demande au disque où est passé le fichier, et le panier prend son nouveau chemin, y compris après un arrêt d'Enclave. Dans la Corbeille, sur un autre disque, sur un partage réseau ou sur une clé en FAT, il est compté comme introuvable. |
| **Tout prendre** | Un glisser ordinaire qui emporte tous les fichiers : il marche vers une zone, l'Explorateur ou un autre logiciel. Déplacé ailleurs, un fichier quitte le panier à la relecture suivante ; déplacé par Enclave, il en part dans la même action que le déplacement, pour qu'un seul Ctrl+Z rende tout. |
| **Souris et Ctrl** | Tirer un élément déjà sélectionné capture la souris dès l'appui, sinon un geste rapide sort de la zone avant d'avoir commencé. Ctrl relâché depuis moins de 100 ms compte encore au lâcher : si l'interface était occupée, Windows ne lit la touche qu'ensuite, et la copie annoncée deviendrait un déplacement. |
| **Titres des zones** | Alignement, police, gras et italique sont globaux : `Theme.Apply` en fait des ressources que toutes les fenêtres suivent. Centré veut dire centré sur la zone, pas sur la place que laissent les icônes. Une police absente ou faite de dessins (Wingdings) laisse la place à celle d'Enclave. |
| **Démarrage** | La configuration et le moteur de rendu de WPF se chargent à côté : la première fenêtre attendait ce moteur 130 à 860 ms. Une fenêtre qui ne sert pas d'emblée, comme la carte de tracé, n'est créée qu'au premier usage. Précompiler `Enclave.dll` (ReadyToRun) n'apporte rien de mesurable : écarté. |
| **Interface libre au lancement** | Les zones se remplissent l'une après l'autre : ensemble, elles figeaient l'interface 200 à 370 ms. Juste après un lancement, Windows met parfois 200 ms ou plus à répondre quand une fenêtre s'ouvre, même dans un programme de quelques lignes : aucune infobulle de fichier dans les 5 premières secondes. Une zone discrète attend quand même la réponse de Windows (jusqu'à 450 ms mesurés), pour ne jamais se montrer sans protection. |

## Circulation

```
geste ──► Session.Modifier() ──► instantané pour Ctrl+Z ──► modèle ──► enregistrement différé (0,5 s)
                                                              │
événement système (écran, DPI) ──────────────► calcul ◄───────┘──► fenêtres
bureau ou dossier modifié ──► Reader ──► relecture ──► listes, puis règles, reste dans « À trier »
```

## Données

Dossier `%LOCALAPPDATA%\Enclave` (ou `--config <dossier>`) :

| Fichier | Contenu |
|---|---|
| `config.json` | Version, réglages, règles, contextes, zones et leurs éléments, dates de placement. Les champs des phases 2 à 4 sont facultatifs : un fichier de la phase 1 se lit sans conversion |
| `sauvegardes\` | 10 dernières versions, une au plus toutes les 10 min, et une avant chaque migration |
| `instantanes\` | Dispositions nommées par l'utilisateur ou prises avant une action de masse |
| `annulations.br` | Jusqu'à 50 actions annulables par Ctrl+Z, compressées (Brotli) : 3 Mo de dispositions presque identiques tiennent en moins de 10 Ko |
| `icones-masquees` | Présent tant qu'Enclave masque les icônes natives |

Écriture dans un fichier temporaire, vidage sur disque, puis remplacement atomique. À la lecture, un fichier illisible est mis de côté et la dernière sauvegarde valide est restaurée, avec un message.

### Annulation
- **Une action, une disposition d'avant.** `Session.Modify` la garde dans `History` ; `Store` l'écrit juste avant la configuration. Une coupure entre les deux laisse au pire une annulation sans effet.
- **Ce qui survit à une fermeture** : les actions faites depuis la dernière opération sur des fichiers (`History.Kept`). Renommer, déplacer ou jeter un fichier ne s'annule plus ensuite, car le disque a pu changer entre-temps.
- **Fichiers renommés hors d'Enclave** : reportés dans tout l'historique en un seul passage par rafale. Un passage par fichier prenait 19 ms, donc figeait l'interface quand on en renommait beaucoup.
- **Dossier versé dans un autre du même nom** : Windows ne dit pas qu'il fusionne. Enclave regarde donc avant l'action si le dossier d'arrivée existe ; Ctrl+Z ne retire alors que ce qui y a été ajouté. Sur le bureau, ce dossier reste dans sa zone.
- **Fichier remplacé** : après « Remplacer », Windows ne garde pas l'ancien contenu. Ctrl+Z retire la copie, ou la ramène d'où elle vient, sans pouvoir rendre l'ancien.
- **Historique illisible** : ignoré sans message, puis réécrit à la première action. La disposition n'en dépend pas.

## Sûreté

- **Icônes natives** : masquées par `IFolderView2` (`FWF_NOICONS`). Réaffichées à la fermeture, par la surveillance après un plantage, et au lancement suivant si les deux ont été tués.
- **Relevé vide** : autour d'un masquage, l'Explorateur annonce 0 élément pendant environ 90 ms. Un relevé vide n'est jamais pris pour un bureau vide.
- **Fichiers du bureau** : lus sur le disque. La vue de l'Explorateur ne sert qu'aux éléments sans fichier, comme la Corbeille : après trois raccourcis puis trois fichiers créés coup sur coup, elle ignorait encore ces derniers 25 s plus tard.
- **Ouverture** : un élément s'ouvre par son identifiant Windows, jamais par son chemin. Pour un chemin sans extension, Windows essaie d'abord `.exe`, `.cmd`… : ouvrir le dossier `Factures` lançait `Factures.exe` posé à côté, même caché.
- **Menus** : une extension tierce qui plante emporte l'hôte, pas les zones. L'hôte rend le premier plan à la zone quand le menu se ferme, sinon le clavier resterait dans sa fenêtre invisible.
- **Souris sur le bureau** : lue par *raw input*, seulement quand le pointeur est au-dessus du bureau nu (contrôle toutes les 100 ms, car Windows n'annonce pas un clic sur le bureau ; à 200 ms, un double-clic fait dès l'arrivée du pointeur était parfois manqué). Aucun hook clavier ; le clavier n'est lu que dans les fenêtres d'Enclave.

## Rendu

Fenêtre opaque qui peint une copie réduite et floutée du fond d'écran, puis les voiles de `ThemeTokens.xaml`. Rendu logiciel : 88 Mo de mémoire privée au lieu de 149 pendant la phase 0.

## Version à télécharger

`Pack.ps1` fabrique une archive d'un seul exécutable, .NET compris : rien à installer. Au premier lancement, .NET dépose ses bibliothèques natives dans `%TEMP%\.net\Enclave`. Le script embarque le .NET 10 le plus récent installé sur la machine, car le SDK peut avoir un correctif de sécurité de retard. **Un correctif de .NET n'arrive donc chez l'utilisateur qu'avec une nouvelle archive.**

| Mesuré en VM, 9 lancements de chaque | Zones affichées (médiane) | Mémoire privée, programme et gardien |
|---|---|---|
| Archive (code précompilé) | 613 ms | 43 + 13 Mo |
| Compilation ordinaire | 1 035 ms | 39 + 8 Mo |

L'exécutable n'est pas compressé : l'archive pèse 59 Mo dans les deux cas, et chaque démarrage paierait la décompression. `tests/vm/guest/paquet.ps1` rejoue le parcours d'un visiteur : archive venue d'Internet, avertissement de Windows, premier lancement, suppression.

## Choix écartés

| Écarté | Raison |
|---|---|
| Rattacher les zones à la fenêtre de l'Explorateur | Fragile à chaque version de Windows, et empêche l'exclusion des captures |
| Fenêtres WPF transparentes | Inutiles avec une copie du fond, et sans flou |
| Hook clavier ou souris global | Cause de la perte d'AltGr chez un concurrent |
| Un fichier par zone, ou une base de données | Un seul petit JSON suffit et se restaure d'un bloc |
| Déplacement natif des fenêtres (`WM_MOVING`) | Dernier pas perdu, et aimantation impossible à garantir : la zone capture elle-même la souris |
| Écrire le résultat d'une règle dans la zone | Impossible ensuite de distinguer un choix de l'utilisateur d'un effet de règle, ni de tout défaire en supprimant la règle |
| Index de recherche de Windows | Dépend d'un service qui peut être arrêté ou ne pas couvrir le dossier ; un parcours borné suffit |
| Interface COM des bureaux virtuels | Non documentée, elle change à chaque version de Windows ; le registre suffit pour savoir lequel est affiché |
| Écrire le dossier dans le champ du nom d'une boîte Enregistrer | Essayé en VM : la boîte se ferme et enregistre dans l'ancien dossier |
| Panier qui copie ou déplace les fichiers dans un dossier à lui | Contredit la promesse : aucun fichier ne bouge sans action de l'utilisateur |
| Contexte qui déplace des zones | La place d'une zone est à l'utilisateur ; montrer, cacher et enrouler suffisent |
| Copie de l'ancien fichier avant un remplacement | Rendrait l'ancien par Ctrl+Z, au prix de la place des gros fichiers ; l'Explorateur ne le fait pas non plus |
| Bibliothèque de tests | Un programme de vérification suffit à la logique pure |
