# Phase 0 : résultats mesurés (27 décembre 2026)

Machine : Windows 11 26H2 (26300), trois écrans en 1440p, RTX 4070 Ti SUPER. Prototype jetable dans `spike/`.

## Décisions pour la phase 1
- **Ancrage** : fenêtres de premier niveau en bas de pile (`HWND_BOTTOM`), passées en `HWND_TOPMOST` tant que l'hôte du bureau est au-dessus d'une fenêtre témoin. Détection par `SetWinEventHook` (premier plan, réordonnancement) et contrôle toutes les 2 s. Aucun rattachement à l'Explorateur.
- **Icônes natives** : `IFolderView2.SetCurrentFolderFlags(FWF_NOICONS)`. Documenté, et fixe un état au lieu de l'inverser. Écrit aussi `HideIcons` dans le registre : si Enclave et sa surveillance meurent ensemble, les icônes restent masquées jusqu'au prochain lancement.
- **Rendu** : fenêtre opaque avec copie du fond réduite à 1/8 puis floutée, et `RenderMode.SoftwareOnly` (88 Mo de mémoire privée au lieu de 149).
- **Zones privées** : `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, compatible avec l'ancrage retenu.

## Pièges rencontrés
- Autour d'un masquage, l'Explorateur déclare 0 icône pendant environ 90 ms. Ne jamais enregistrer de positions à ce moment, et refuser un relevé vide.
- `SHCreateItemFromParsingName` refuse les chemins avec `/`.
- `Window.ContentRendered` ne se déclenche pas si la fenêtre n'a pas de contenu.
- Texte blanc sur fond d'écran clair : contraste à garantir en adaptant la teinte.

## Rejoué dans la VM (Windows 11 26100, un écran, sans carte graphique)
| Essai | Résultat |
|---|---|
| Zones visibles quand le bureau est montré | 10/10, en 15 ms au plus |
| Retour derrière les fenêtres ensuite | 6/10. La commande du Shell utilisée pour basculer échoue aussi sans zones. En phase 1, avec une bascule vérifiée à chaque fois : 20/20 avec Win+D et 20/20 avec la commande |
| Masquer et réafficher les icônes natives | 35 ms au plus |
| Icônes de retour après arrêt forcé | 6/6, en 31 à 47 ms |
| Redémarrage de l'Explorateur | 10/10, zones en place 4 ms au plus après son retour |
| Exclusion des captures | Non testée dans la VM (il faut une carte graphique), prouvée sur la vraie machine |

## Appris pendant la phase 1
- Cliquer sur le bureau n'émet aucun événement de premier plan sur 26100. L'écoute de la souris s'arme donc quand le pointeur est au-dessus du bureau nu, vérifié toutes les 200 ms.
- `SetWindowPos` déplace aussi la fenêtre propriétaire. La zone qui avait eu le clavier restait derrière après Win+D : `SWP_NOOWNERZORDER` corrige.
- La vue de l'Explorateur a du retard sur les fichiers : relire jusqu'à ce que les chemins attendus concordent, 5 s au plus.
- Smart App Control bloque un programme non signé. Il est désactivé dans la VM jetable uniquement : Enclave devra être signé avant toute publication.

## Reste à prouver sur la vraie machine
- Débranchement d'un écran, écrans d'échelles différentes, écran 4K.
- Fluidité du redimensionnement en rendu logiciel.
