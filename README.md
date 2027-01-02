<p align="center"><img src="assets/logo.svg" width="96" height="96" alt="Logo d'Enclave"></p>

<h1 align="center">Enclave</h1>

<p align="center"><b>Range les icônes du bureau Windows dans des zones, et ne les bouge jamais sans toi.</b><br>
Pour Windows 11. Prévu aussi pour Windows 10 22H2, pas encore essayé. En français, local, sans compte ni suivi.</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/captures/bureau-sombre.png">
  <img src="assets/captures/bureau-clair.png" alt="Un bureau Windows rangé en zones : Travail, Outils, Personnel, À trier, Photos, Projets et un panier">
</picture>

> **Version 0.2 (Rust natif).** Exécutable autonome d'environ **2,3 Mio** sans runtime `.NET`, disponible en installeur Windows (sans droit administrateur) ou en archive portable. Testée en machine virtuelle Windows 11, pas encore sur de vrais PC. Si quelque chose cloche, [dis-le ici](https://github.com/GuloLab/Enclave/issues).

## L'essayer

Télécharge la dernière version depuis la [page des releases](https://github.com/GuloLab/Enclave/releases/latest) (Windows 11, ou Windows 10 22H2, 64 bits) :

- **Installeur (recommandé)** : lance `Enclave-0.2.0-win-x64-setup.exe`. Aucun droit administrateur requis, installation dans `%LOCALAPPDATA%\Programs\Enclave` avec raccourci Menu Démarrer.
- **Version portable** : décompresse `Enclave-0.2.0-win-x64-portable.zip` dans un dossier que tu garderas, puis lance `Enclave.exe`.

Le programme n'est pas signé : si Windows affiche « Windows a protégé votre ordinateur », choisis *Informations complémentaires*, puis *Exécuter quand même*. Au premier lancement, Enclave propose un rangement : rien ne change sur le bureau tant que tu n'as pas accepté.

Si le **Contrôle intelligent des applications** de Windows est activé, il bloque les programmes non signés sans permettre d'exception : cette version ne s'y lancera pas.

**Pour l'enlever** : passe par *Paramètres → Applications → Applications installées → Enclave* (pour l'installeur), ou décoche *Démarrer avec Windows*, quitte Enclave depuis son icône près de l'horloge et supprime son dossier (pour la version portable). Les icônes du bureau reviennent, tes fichiers n'ont pas bougé. Les réglages restent dans `%LOCALAPPDATA%\Enclave`, à supprimer aussi si tu ne comptes pas revenir.

## Ce qu'il fait

- **Des zones sur le bureau** : créer, nommer, déplacer, enrouler, verrouiller. Un double-clic sur le bureau vide masque tout.
- **Une disposition qui tient** : chaque position appartient à un écran. Débrancher un écran ou changer de résolution ne déplace rien pour de bon.
- **Zones-dossier, onglets et zones intelligentes** : un vrai dossier affiché sur le bureau, ou une recherche toujours à jour.
- **Règles de rangement** : leur effet s'affiche avant d'être appliqué, et « Pourquoi est-ce ici ? » explique la place de chaque élément.
- **Peek** : `Win+Maj+E` amène les zones devant les fenêtres et cherche dans toutes à la fois.
- **Zones discrètes** : visibles sur ton écran, absentes des captures et des partages d'écran. Ce n'est pas un chiffrement.
- **Contextes** : montrer, cacher ou enrouler des zones selon l'application, le bureau virtuel ou les écrans branchés.
- **Panier** : rassembler des fichiers de plusieurs dossiers sans les déplacer, puis tout ressortir en un geste.
- **Boîtes Ouvrir et Enregistrer** : aller au dossier d'une zone en un clic, dans les autres logiciels.
- **Ménage** : raccourcis cassés, doublons et fichiers oubliés. Rien n'est coché d'avance.
- **Ctrl+Z** partout, même après un redémarrage pour les actions sur les zones.

## En images

| | |
|---|---|
| ![Peek : les zones passent devant un document et la recherche trouve deux fichiers](assets/captures/peek-clair.png)<br>**Peek** cherche dans toutes les zones, par-dessus tes fenêtres. | ![Une règle montre les deux fichiers qui changeraient de zone](assets/captures/regles-clair.png)<br>**Une règle** montre son effet avant d'être appliquée. |
| ![Trois vignettes du bureau et l'aperçu de celle qui est choisie](assets/captures/dispositions-clair.png)<br>**Les dispositions** passées se voient avant de revenir. | ![Une boîte Enregistrer avec, dessous, les dossiers des zones](assets/captures/boite-clair.png)<br>**Enregistrer** dans le dossier d'une zone, en un clic. |

Bureau de démonstration, fichiers fictifs. Le **[guide d'utilisation](docs/GUIDE.md)** montre le reste, fonction par fonction.

## Ce qu'il ne fait pas

- Les fichiers restent dans leur dossier : ranger un élément du bureau dans une zone ne le déplace pas, et supprimer une zone ne supprime aucun fichier.
- Aucune télémétrie, aucun compte, aucun droit administrateur, rien d'injecté dans l'Explorateur.
- Un fichier que tu choisis de remplacer dans la boîte de Windows ne revient pas avec Ctrl+Z, comme dans l'Explorateur.

## Compiler

Il faut Windows et la chaîne d'outils [Rust](https://rustup.rs/) (`stable`, MSVC x64). [Inno Setup 6](https://jrsoftware.org/isinfo.php) est requis uniquement pour fabriquer l'installeur.

```powershell
cd rust
cargo build -p enclave --release
.\target\release\enclave.exe
```

`.\Pack-Rust.ps1` (depuis `rust\`) fabrique l'archive portable, l'installeur Inno Setup et `SHA256SUMS.txt` dans `rust\publish\`.

La version `.NET 10` d'origine (v0.1.1) est conservée en référence dans `src\Enclave\` (`dotnet build src\Enclave\Enclave.csproj -c Release`, `.\Pack.ps1`).

## Tests

- Logique, Shell et UI (Rust) : `cargo test -p enclave-core -p enclave-shell -p enclave-ui` (depuis `rust\`)
- Bureau réel, souris et clavier : validation VM Hyper-V via `tests\vm\Run-HyperV.ps1` ou Windows Sandbox via `tests\vm\Test.ps1 phase1a -Out C:\resultats`
- Images de cette page : `tests\vm\Test.ps1 captures -Out C:\resultats` les refait toutes, en clair et en sombre

## Documents

[Guide](docs/GUIDE.md) · [Audit et migration Rust](AUDIT-RUST.md) · [Produit](docs/PRD.md) · [Architecture](docs/ARCHITECTURE.md) · [Plan et mesures](docs/PLAN.md) · [Feuille de route](docs/ROADMAP.md) · [Concurrence](docs/AUDIT-CONCURRENCE.md) · [Direction artistique](DESIGN.md)

## Assistance

Une question, un problème ? Écris à [enclave@gulolab.fr](mailto:enclave@gulolab.fr) ou [ouvre un ticket](https://github.com/GuloLab/Enclave/issues).

## Licence

[GPL-3.0](LICENSE) : tu peux utiliser, modifier et partager Enclave. Si tu distribues une version modifiée, elle doit garder cette licence et fournir son code source.

Un projet [GuloLab](https://github.com/GuloLab) ([gulolab@gulolab.fr](mailto:gulolab@gulolab.fr)).
