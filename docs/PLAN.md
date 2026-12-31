# Plan de développement

## Phase 5 : une annulation qui survit à la fermeture (F21 du [PRD](PRD.md)), terminée

| Étape | Contenu | Preuve | État |
|---|---|---|---|
| 1 | `Core` : historique enregistré à côté de `config.json`, relu au lancement, 50 actions au plus | Tests automatisés : aller-retour, huit sortes de fichiers illisibles, fichier renommé entre-temps | Fait |
| 2 | Ctrl+Z et « Annuler : … » du menu après une relance | VM : `phase5`, après une fermeture normale et après un arrêt forcé | Fait |
| 3 | Démarrage, mémoire et renommages en rafale avec un historique plein | VM : `phase5`, démarrages avec et sans historique comparés dans la même VM | Fait |

### Choix de la phase 5
- **Seulement les zones et leur disposition.** Une opération sur des fichiers (déplacer, renommer, Corbeille) ne s'annule plus après une fermeture : le disque a pu changer entre-temps.
- **L'historique relu s'arrête à la dernière opération sur des fichiers.** Remonter plus loin rendrait une disposition qui cite d'anciens noms.
- **Un historique illisible est ignoré**, sans bloquer le lancement ni toucher à la disposition.

## Phase 4 : ailleurs que sur le bureau (F19 et F20 du [PRD](PRD.md)), terminée

| Étape | Contenu | Preuve | État |
|---|---|---|---|
| 1 | Essai des boîtes de Windows : quelle voie change de dossier sans rien valider | VM : quatre sortes de boîtes, trois méthodes | Fait |
| 2 | `Core` : panier, renommage suivi, fichiers partis | Tests automatisés | Fait |
| 3 | Zone panier : rassembler, ranger, tout ressortir, annuler, fichiers perdus, 200 fichiers | VM : `phase4a`, disque comparé avant et après | Fait |
| 4 | Barre des boîtes Ouvrir et Enregistrer, clavier compris | VM : `phase4b`, boîtes modernes, anciennes et celle d'Edge | Fait |
| 5 | Tous les scénarios des phases 1 à 3 rejoués, mesures comprises | Tableau de résultats | Fait |
| 6 | Deux limites levées : un panier suit ses fichiers renommés ou déplacés n'importe où sur leur disque ; la barre ne laisse rien dans l'historique d'adresses | Tests automatisés, VM : `phase4c` et `phase4b` | Fait |

### Choix de la phase 4
- **La barre se montre seule, près de la boîte.** Une fonction qu'il faut aller chercher ne sert pas ; un réglage l'éteint.
- **Aucune barre sans zone-dossier ni zone intelligente** : qui n'a que des zones ordinaires ne voit rien de nouveau.
- **Le nom du fichier n'est jamais touché** et le clavier y revient : on clique le dossier, on tape le nom.
- **Un fichier sorti d'un panier n'y est pas suivi** : glissé vers l'Explorateur ou une autre zone, il quitte le panier, comme avant.
- **Une règle ne vise pas un panier** : son contenu est un choix fait à la main.
- **Glisser vers l'Explorateur suit la règle de Windows** : déplacement sur le même disque, copie sinon, Ctrl pour forcer la copie.

## Phase 3 : la signature (F14 à F18 du [PRD](PRD.md)), terminée

| Étape | Contenu | Preuve | État |
|---|---|---|---|
| 1 | `Core` : explication, effet d'une règle, apprentissage, contextes, recherche du ménage | Tests automatisés | Fait |
| 2 | « Pourquoi est-ce ici ? », aperçu avant « Appliquer », règle proposée après trois rangements | VM : `phase3a` | Fait |
| 3 | Zones discrètes | VM : valeur de protection relue dans Windows, captures d'écran | Fait |
| 4 | Ménage assisté | VM : `phase3a`, fichiers comparés avant et après | Fait |
| 5 | Contextes : application, bureau virtuel, écrans | VM : `phase3b` | Fait |
| 6 | Historique visuel | VM : `phase3b` | Fait |
| 7 | Gestes qui manquaient : sélection au rectangle, dépôt sur un dossier ou la Corbeille, ordre des onglets, dossier parent libre | VM : `phase3c` | Fait |
| 8 | Tous les scénarios des phases 1 et 2 rejoués, mesures comprises | Tableau de résultats | Fait |

### Choix de la phase 3
- **Une question, une seule fois.** Refusée ou ignorée, une règle proposée ne l'est plus jamais, même après Ctrl+Z ou un redémarrage.
- **Un contexte ne change que ce qu'on voit.** Il n'écrit rien dans les zones et n'en déplace aucune. « À trier » n'est jamais cachée, sinon un nouveau fichier passerait inaperçu.
- **« Oublié » veut dire ni modifié ni arrivé depuis 90 jours.** Windows ne note pas de façon fiable la dernière ouverture ; la page le dit.
- **Le Ménage ne regarde que le bureau**, pas les zones-dossier.

## Phase 2 : le meilleur des concurrents (F9 à F13 du [PRD](PRD.md)), terminée

| Étape | Contenu | Preuve | État |
|---|---|---|---|
| 1 | `Core` : filtre commun aux règles et aux recherches, onglets, tri, raccourci clavier | Tests automatisés | Fait |
| 2 | Zones-dossier : contenu en direct, sous-dossiers, retour, vraies opérations de fichiers | VM : disque comparé avant et après | Fait |
| 3 | Zones intelligentes et règles de rangement | VM : fichier créé, zone relevée | Fait |
| 4 | Onglets : réunir, détacher, changer d'onglet, déposer dans un onglet caché | VM : souris et clavier simulés | Fait |
| 5 | Filtre à la frappe, Peek, recherche sur toutes les zones | VM : clavier simulé par-dessus une application | Fait |
| 6 | Apparence : vues, couleur, opacité, teinte des icônes, tri | VM : captures d'écran | Fait |
| 7 | Mesures E1 à E9 rejouées, zones de la phase 2 comprises | Tableau de résultats | Fait |

### Choix de la phase 2
- **Une règle n'écrit rien.** Elle est évaluée à l'affichage : l'effacer rend tout comme avant. Un élément posé à la main est dans la liste de sa zone, et cette liste passe toujours avant les règles.
- **Une règle ne déplace jamais un fichier** : elle ne vise qu'une zone classique, pas une zone-dossier.
- **Les onglets d'un groupe partagent leur place** : c'est un seul rectangle à l'écran, donc les garanties de disposition de la phase 1 ne changent pas.
- **300 éléments affichés au plus par zone**, avec le nombre des autres et un lien vers le dossier. La recherche et le filtre portent sur la totalité.
- **Raccourci de Peek par défaut : Win+Maj+E.** Ctrl+Maj+E, proposé dans DESIGN, est déjà pris dans VS Code.

## Phase 1 : le socle (terminée)

Objectif : un Enclave utilisable tous les jours (F1 à F8 du [PRD](PRD.md)). Chaque étape laisse un programme qui fonctionne.

| Étape | Contenu | Preuve | État |
|---|---|---|---|
| 1 | `Core` : modèle, dispositions par écran, enregistrement sûr, annulation, répartition des éléments | Tests automatisés | Fait |
| 2 | `Shell` : bureau, écrans, fond, icônes natives, surveillance | VM : retour des icônes après arrêt forcé | Fait |
| 3 | Zones affichées avec les vraies icônes, ancrage, thème | VM : capture d'écran, Win+D, bureau virtuel, redémarrage de l'Explorateur | Fait |
| 4 | Gestes : déplacer, redimensionner, aimanter, enrouler, renommer, verrouiller, créer sur le bureau, tout masquer | VM : souris et clavier simulés | Fait |
| 5 | Fichiers : sélection, ouverture, glisser-déposer, renommage, Corbeille, menu du Shell isolé | VM : contenu des dossiers avant et après | Fait |
| 6 | Ctrl+Z, instantanés, premier lancement, icône de notification, réglages | VM : scénario complet | Fait |
| 7 | Mesures E1 à E9 | Tableau de résultats | Fait |

## Mesures des exigences (29 décembre 2026, version de la phase 4)

| | Exigence | Mesure | État |
|---|---|---|---|
| E1 | 20 changements de résolution et d'échelle | Position identique, écrans simulés | Tenu en logique, à voir sur la vraie machine |
| E2 | Écran débranché puis rebranché | Position identique, écrans simulés | Tenu en logique, à voir sur la vraie machine |
| E3 | Win+D, redémarrage de l'Explorateur | 20/20 et 3/3, zones en place 4 ms au plus après le retour de l'Explorateur | Tenu |
| E4 | Icônes de retour après arrêt forcé, moins de 3 s | 154 ms au plus | Tenu |
| E5 | Arrêt brutal de l'hôte des menus | Zones intactes, menu suivant en 474 ms | Tenu |
| E6 | Jamais figée plus de 100 ms avec un serveur absent | 32 ms au plus, premier dessin compris ; sur 48 lancements avec un jeu ouvert, 72 ms au pire | Partiel : la VM n'a pas de réseau, le serveur y échoue donc aussitôt. Autre arrêt, mesuré en phase 4 et présent depuis la phase 1 : 100 à 260 ms, pas à chaque fois, quand Windows ouvre sa fenêtre de progression pendant une grosse copie. Remesuré le 31/12/2026 : 77 ms au plus sur 5 copies de 6 000 fichiers |
| E7 | AltGr intact | Aucun hook clavier dans le code | Tenu par conception, non mesuré |
| E8 | Moins de 2 s, 0,1 % du processeur, 120 Mo | 1,55 s ; 0,034 % d'un processeur à 4 cœurs sur 5 min, avec un contexte actif et une zone discrète ; 75 Mo | Tenu. Démarrage, avec un jeu ouvert : 1,48 s en médiane et 1,57 s au pire sur 48 lancements. La version précédente dépassait 2 s 7 fois sur 96 |
| E9 | Bureau inchangé hors actions de l'utilisateur | Contenu identique avant et après | Tenu |

## Règles de travail
- Compilation et tests de logique sur la machine réelle, plafonnés à 30 % : `tests\Limit.ps1`.
- Tout le reste dans la VM invisible et muette : `tests\vm\Run-Vm.ps1`.
- Un défaut est reproduit par un test avant d'être corrigé.

## Ce que la VM ne prouve pas
Un seul écran, pas de carte graphique, pas de OneDrive. Le débranchement d'un écran est testé avec des écrans simulés. Une vérification à la main reste nécessaire sur la vraie machine.
