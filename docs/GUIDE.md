# Guide d'utilisation

Les actions sur les zones et les fichiers s'annulent avec `Ctrl+Z`. Les images montrent un bureau de démonstration : fichiers, photos et fond d'écran sont fictifs.

## Le premier lancement

![La fenêtre « Ranger votre bureau » montre une maquette du bureau avec les zones proposées](../assets/captures/premier-rangement-clair.png)

Enclave regarde ce qu'il y a sur ton bureau et propose des zones.

- **Accepter** crée ces zones.
- **Ajuster** permet d'en décocher ou d'en renommer.
- **Garder mon bureau tel quel** ne range rien.

Aucun fichier ne bouge : seul l'affichage change. Ce qui n'est rangé nulle part reste visible dans la zone **À trier**, qui ne se supprime pas.

## Les zones

![Un bureau rangé en zones : Travail, Outils, Personnel, À trier, Photos, Projets et un panier](../assets/captures/bureau-clair.png)

| Pour… | Fais ceci |
|---|---|
| Créer une zone | Trace un rectangle sur le bureau vide, puis choisis le type de zone |
| La déplacer | Tire son titre. `Alt` suspend l'aimantation |
| L'enrouler à son titre | Double-clic sur le titre |
| Changer son nom, sa couleur, son opacité (au curseur, de 62 à 100 %) ou son affichage | Clic droit sur le titre |
| Réunir deux zones en onglets | Dépose le titre de l'une sur le titre de l'autre. Tire un onglet dehors pour le détacher |
| Filtrer une zone | Clique dedans et tape. Les accents ne comptent pas |
| Tout masquer ou tout montrer | Double-clic sur le bureau vide |

Quatre sortes de zones :

- **Classique** : des éléments du bureau, rangés à ta façon.
- **Dossier** : le contenu d'un vrai dossier. Ce que tu y déposes y est vraiment déplacé, ou copié s'il vient d'un autre disque, comme dans l'Explorateur.
- **Intelligente** : une recherche toujours à jour, par exemple les documents reçus depuis 30 jours.
- **Panier** : des fichiers de plusieurs dossiers, rassemblés sans être déplacés. **Tout prendre** les sort d'un coup.

## Retrouver un fichier : Peek

![Peek : les zones passent devant un document et la recherche « pla » trouve deux fichiers](../assets/captures/peek-clair.png)

`Win+Maj+E` amène les zones devant tes fenêtres. Tape quelques lettres pour chercher dans toutes les zones à la fois, `Entrée` pour ouvrir, `Échap` pour refermer. Le raccourci se change dans les réglages.

## Ranger automatiquement : les règles

![Une règle « devis, facture » vers la zone Travail, avec la liste des deux fichiers qui changeraient de zone](../assets/captures/regles-clair.png)

Clic droit sur le titre d'une zone, puis **Ajouter une règle…**. Enclave montre d'abord ce qui changerait. Rien ne bouge avant **Appliquer**.

Ce que tu ranges à la main l'emporte toujours sur une règle. Pour savoir pourquoi un élément est dans une zone : clic droit sur lui, puis **Pourquoi est-ce ici ?**

## Enregistrer dans le bon dossier

![Une boîte Enregistrer de Windows avec, dessous, la barre d'Enclave et ses dossiers](../assets/captures/boite-clair.png)

Quand un logiciel ouvre une boîte **Ouvrir** ou **Enregistrer**, Enclave affiche dessous les dossiers de tes zones. Un clic y amène la boîte, sans changer le nom du fichier.

Cette barre ne paraît pas pour un logiciel lancé en administrateur, ni pour ceux qui dessinent leur propre boîte.

## Changer selon le moment : les contextes

![Le contexte « Réunion » : avec Teams ou Zoom, la zone Travail s'enroule et la zone Personnel se cache](../assets/captures/contextes-clair.png)

Un contexte montre, cache ou enroule des zones selon l'application utilisée, le bureau virtuel ou les écrans branchés. Aucune zone ne change de place, et tout revient quand le contexte se termine.

## Revenir en arrière : les dispositions

![La page Dispositions : trois vignettes du bureau et l'aperçu de celle qui est choisie](../assets/captures/dispositions-clair.png)

Enclave enregistre la disposition avant chaque changement important. Clique sur une vignette pour la voir en grand, puis :

- **Restaurer** revient à cette disposition ;
- **Remettre la zone supprimée** ne remet que ce qui manque, sans toucher au reste.

## Faire le tri : le ménage

![La page Ménage : un raccourci cassé, un doublon et un fichier oublié, aucun coché](../assets/captures/menage-clair.png)

Enclave signale les raccourcis cassés, les doublons et les fichiers oubliés depuis 90 jours. Rien n'est coché d'avance, et ce que tu retires va dans la Corbeille.

## Cacher une zone des captures d'écran

Clic droit sur le titre, puis **Cacher des captures d'écran**. La zone reste visible sur ton écran, mais disparaît des captures et des partages d'écran.

Ce n'est pas un chiffrement : les fichiers restent lisibles par tous les programmes.

## Raccourcis

| Touches | Effet |
|---|---|
| `Win+Maj+E` | Peek |
| `Ctrl+Z` | Annuler |
| `Entrée` | Ouvrir |
| `F2` | Renommer |
| `Suppr` | Mettre à la Corbeille. Dans un panier : retirer du panier seulement |
| `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | Copier, couper, coller |
| `Ctrl+Tab` | Onglet suivant |
| `Retour arrière` | Dossier parent, dans une zone-dossier |
| `Échap` | Refermer un filtre ou une recherche |

## Où sont mes réglages ?

Dans `%LOCALAPPDATA%\Enclave`. Les réglages d'Enclave s'ouvrent depuis son icône près de l'horloge, qui sert aussi à le quitter : les icônes du bureau reviennent aussitôt.
