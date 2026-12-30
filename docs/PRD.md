# PRD : Enclave

**Enclave range les icônes du bureau Windows dans des zones, et ne les bouge jamais sans toi.**

## Problème
Le bureau se remplit et devient illisible. Les logiciels qui le rangent existent, mais leur plainte la plus fréquente est de perdre la disposition après un changement d'écran, une veille ou une mise à jour (voir [l'audit](AUDIT-CONCURRENCE.md)).

## Utilisateurs
1. **La personne au bureau encombré** : veut ranger en deux minutes, sans rien configurer.
2. **La personne à plusieurs écrans** : branche et débranche un écran, et veut tout retrouver à sa place.
3. **La personne qui partage son écran** : ne veut pas montrer certains fichiers en réunion.

## Promesse
> Le bureau ne bouge jamais tout seul, et aucun fichier n'est déplacé ou perdu sans action de l'utilisateur.

Si une fonction contredit la promesse, la promesse gagne.

## Fonctions

| Réf. | Fonction | Phase |
|---|---|---|
| F1 | Créer, nommer, déplacer, redimensionner, verrouiller, supprimer une zone, avec aimantation | 1 |
| F2 | Glisser-déposer, sélection multiple, ouverture, renommage, menu contextuel de Windows | 1 |
| F3 | Enroulement d'une zone à son titre | 1 |
| F4 | Double-clic sur le bureau vide pour tout masquer | 1 |
| F5 | Annulation par Ctrl+Z | 1 |
| F6 | Positions enregistrées par écran, instantanés nommés et automatiques | 1 |
| F7 | Premier lancement avec aperçu, refusable | 1 |
| F8 | Zone « À trier » : rien ne disparaît jamais | 1 |
| F9 | Zones-dossier | 2 |
| F10 | Onglets | 2 |
| F11 | Filtre à la frappe, Peek et recherche globale | 2 |
| F12 | Règles de rangement et zones intelligentes | 2 |
| F13 | Vues, thème, couleur et opacité par zone | 2 |
| F14 | Règles transparentes et règles apprises | 3 |
| F15 | Contextes | 3 |
| F16 | Zones discrètes | 3 |
| F17 | Ménage assisté | 3 |
| F18 | Historique visuel | 3 |
| F19 | Boîtes Ouvrir et Enregistrer des autres logiciels : aller au dossier d'une zone en un clic | 4 |
| F20 | Zone panier : rassembler des fichiers de plusieurs dossiers sans les déplacer, puis tout ressortir en un geste | 4 |
| F21 | Annulation par Ctrl+Z des actions sur les zones, même après une fermeture ou un redémarrage | 5 |
| F22 | Titres des zones : alignement, police, gras, italique | 5 |
| F23 | Remettre seulement les zones supprimées, depuis une disposition passée | 5 |

## Une fonction est terminée quand
elle est utile sans réglage, s'utilise à la souris et au clavier, s'annule, survit à un redémarrage, gère le cas vide, l'erreur et 200 éléments, reste lisible en clair, sombre et contraste élevé, et respecte la réduction des animations.

## Exigences mesurables

| Réf. | Exigence |
|---|---|
| E1 | Position et taille identiques après 20 changements de résolution et d'échelle |
| E2 | Une zone déplacée sur un écran ne bouge pas quand un autre est débranché ou rebranché |
| E3 | Zones visibles après Win+D, de retour en moins de 5 s après un redémarrage de l'Explorateur |
| E4 | Icônes natives de retour en moins de 3 s si Enclave est tué |
| E5 | Enclave intact si l'hôte des menus s'arrête brutalement |
| E6 | Interface jamais figée plus de 100 ms avec un raccourci vers un serveur absent |
| E7 | AltGr intact partout |
| E8 | 10 zones et 200 éléments : affichage en moins de 2 s, moins de 0,1 % du processeur au repos, moins de 120 Mo |
| E9 | Contenu du dossier Bureau inchangé, hors actions de l'utilisateur |

## Contraintes
Windows 11, compatible Windows 10 22H2. Aucun droit administrateur, aucune injection dans l'Explorateur, aucun réseau, aucune télémétrie, aucun compte. 25 réglages au plus.

## Hors périmètre
Widgets, plugins, IA, fonds d'écran, synchronisation cloud, mot de passe sur une zone, animations décoratives.

## Risques

| Risque | Réponse |
|---|---|
| Une mise à jour de Windows change la structure du bureau | Tout est isolé dans `Shell/`, et les essais en VM se relancent en une commande |
| Un défaut fait croire à une perte de fichiers | Les fichiers ne sont jamais déplacés par une zone classique ; « À trier » rattrape tout |
| PecoFence couvre déjà beaucoup | Se battre sur la fiabilité et la simplicité, pas sur le nombre de fonctions |
