# Audit de la concurrence

Relevé du 27 décembre 2026. **Méthode** : pages des éditeurs, documentation, journaux de version et tickets publics ; code source lu pour PecoFence. **Limite** : aucun de ces logiciels n'a été installé ni essayé. Ce qui vient d'un éditeur est déclaratif.

## 1. Les acteurs

| Logiciel | Licence et prix | Technique | Activité | Position |
|---|---|---|---|---|
| **Stardock Fences 7** | Propriétaire, abonnement d'un an ; 9,99 $/an selon un concurrent, montant non vu chez Stardock | Non publiée | 7.0 en novembre 2026, 7.01 en décembre | La référence, la plus connue |
| **PecoFence 0.5.7** | Libre, Apache 2.0 | Rust, environ 255 000 lignes hors code généré | 2 162 étoiles, 2 046 commits en 30 jours, une personne fait environ 97 % des commits | Le plus complet des gratuits |
| **Desktop Frames+** | Libre, MIT | C#, .NET 8 | 709 étoiles, actif en décembre 2026 | Profils automatiques et personnalisation |
| **NoFences** | Libre, MIT | C# | 697 étoiles, dernier code en avril 2024 | Zones simples, presque à l'arrêt |
| **DeskFrame** | Libre, MIT | C#, WPF | 550 étoiles, dernier code en mars 2026 | Dossiers affichés sur le bureau |
| **iTop Easy Desktop** | Gratuit limité, Pro 11,99 $ | Non publiée | Version 5 | Grand public, beaucoup d'ajouts |

Aussi cités par AlternativeTo : Nimi Places, Portals, SideSlide, Coodesker, Tokri. Non étudiés en détail.

## 2. Fonctions comparées

✓ annoncée · ~ partielle ou différente · ✗ absente du code ou annoncée absente · ? pas trouvée dans les pages lues

| Fonction | Fences 7 | PecoFence | Desktop Frames+ | DeskFrame | iTop | **Enclave (visé)** |
|---|---|---|---|---|---|---|
| Zones sur le bureau | ✓ | ✓ | ✓ | ~ dossiers | ✓ | Phase 1 |
| Enroulement | ✓ | ✓ | ✓ | ✓ | ? | Phase 1 |
| Double-clic pour masquer | ✓ | ✓ | ? | ✓ | ✓ | Phase 1 |
| Instantanés ou sauvegardes | ✓ | ✓ | ✓ | ? | ✓ | Phase 1 |
| Annulation par Ctrl+Z | ? | ✓ | ? | ? | ? | Phase 1 |
| Dossier en direct | ✓ | ✓ | ✓ | ✓ | ✓ | Phase 2 |
| Onglets | ✓ | ✓ | ✓ | ? | ? | Phase 2 |
| Règles de rangement | ✓ | ✓ | ✓ | ~ filtres | ✓ | Phase 2 |
| Zones au premier plan (Peek) | ✓ | ✓ | ~ | ~ | ? | Phase 2 |
| Recherche dans toutes les zones | ? | ✓ | ✓ | ~ une zone | ✓ | Phase 2 |
| Zones intelligentes | ? | ✓ | ? | ? | ? | Phase 2 |
| Aperçu d'une règle avant application | ? | ~ ligne de commande | ? | ? | ? | Phase 3 |
| Explication « pourquoi ici » | ? | ? | ? | ? | ? | Phase 3 |
| Zones selon l'application lancée | ? | ? | ✓ profils | ? | ? | Phase 3 |
| Zone absente des captures d'écran | ~ mode confidentialité, autre principe | ✗ | ? | ? | ~ mot de passe | Phase 3 |
| Ménage des raccourcis cassés et doublons | ? | ? | ? | ? | ? | Phase 3 |
| Sans statistiques d'usage | ? | ✗ actives par défaut | ~ facultatives | ? | ? | Dès la phase 1 |

## 3. Pannes récurrentes

D'après les tickets les plus commentés et les journaux de version.

| Panne | Où | Ce qu'on en retient |
|---|---|---|
| Position dégradée par Windows, puis enregistrée | PecoFence #340, Desktop Frames+ #49 (19 commentaires), DeskFrame #65 et #72, forums Stardock | Seul un geste enregistre |
| Zones qui sautent en branchant un écran | PecoFence, retour n° 319 | Une position par écran, pas par combinaison d'écrans |
| Zones qui disparaissent avec Win+D | NoFences #2 (16 commentaires), Desktop Frames+ #26, DeskFrame #46, PecoFence #74 | Testé dès la phase 0 |
| Clavier perturbé, AltGr perdu | Desktop Frames+ #86 et #103 | Aucun hook clavier |
| Gel sur raccourci réseau | Desktop Frames+ #93 et #127 | Rien de lent sur le thread d'interface |
| Plantage dû à une extension de menu tierce | PecoFence #167 | Menus dans un processus séparé |
| Disposition perdue à la mise à jour | PecoFence #301 | Sauvegarde avant migration |
| Alerte antivirus | NoFences #12 et #67 | Signature du programme à prévoir avant publication |

## 4. Où se placer

**À égalité, sans discuter :** zones, dossiers en direct, onglets, règles, Peek. Sans elles, Enclave n'est pas une alternative.

**Devant, parce que c'est la plainte n° 1 :** la stabilité des positions et la sûreté des fichiers.

**À part, faute de concurrent trouvé :** règles qui s'expliquent, ménage assisté, zones absentes des partages d'écran.

**Volontairement absent :** widgets, plugins, IA, fonds d'écran. PecoFence et iTop y consacrent beaucoup d'effort ; ce n'est pas la promesse d'Enclave.

**Risque principal :** PecoFence est gratuit, complet et avance très vite. Enclave ne gagnera pas au nombre de fonctions, seulement par la fiabilité et la simplicité.

## Sources

[Fences](https://www.stardock.com/products/fences/) et son [historique](https://www.stardock.com/products/fences/history) · [Fences sur Wikipédia](https://en.wikipedia.org/wiki/Fences_(software)) · [PecoFence](https://github.com/DayuanJiang/PecoFence) et son [comparatif](https://pecofence.jiang.jp/compare/) · [Desktop Frames+](https://github.com/limbo666/DesktopFramesPlus) · [DeskFrame](https://github.com/PinchToDebug/DeskFrame) · [NoFences](https://github.com/Twometer/NoFences) · [iTop Easy Desktop](https://www.itopvpn.com/itop-easy-desktop) · [comparatif de Protagonist Labs](https://protagonistlabs.app/frostpane/fences-alternatives/), éditeur d'un concurrent · [AlternativeTo](https://alternativeto.net/software/fences/)
