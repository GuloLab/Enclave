<p align="center"><img src="assets/logo.svg" width="96" height="96" alt="Logo d'Enclave"></p>

<h1 align="center">Enclave</h1>

<p align="center"><b>Range les icônes du bureau Windows dans des zones, et ne les bouge jamais sans toi.</b><br>
Pour Windows 11, compatible Windows 10 22H2. En français, local, sans compte ni suivi.</p>

> **Première version (0.1).** Le code est complet et testé en machine virtuelle, mais il n'y a pas encore de version prête à télécharger : il faut le compiler.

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

## Ce qu'il ne fait pas

- Les fichiers restent dans leur dossier : ranger un élément du bureau dans une zone ne le déplace pas, et supprimer une zone ne supprime aucun fichier.
- Aucune télémétrie, aucun compte, aucun droit administrateur, rien d'injecté dans l'Explorateur.
- Un fichier que tu choisis de remplacer dans la boîte de Windows ne revient pas avec Ctrl+Z, comme dans l'Explorateur.

## Compiler

Il faut Windows et le [SDK .NET 10](https://dotnet.microsoft.com/download) ou plus récent.

```powershell
dotnet build src\Enclave\Enclave.csproj -c Release
.\src\Enclave\bin\Release\net10.0-windows\Enclave.exe
```

Les réglages et la disposition sont dans `%LOCALAPPDATA%\Enclave`. Fermer Enclave depuis son icône près de l'horloge rend les icônes du bureau à Windows.

## Tests

- Logique : `dotnet run --project tests\Enclave.Tests`
- Bureau réel, souris et clavier : scénarios dans Windows Sandbox, sans rien afficher sur ta machine. Exemple : `tests\vm\Test.ps1 phase1a -Out C:\resultats`

## Documents

[Produit](docs/PRD.md) · [Architecture](docs/ARCHITECTURE.md) · [Plan et mesures](docs/PLAN.md) · [Feuille de route](docs/ROADMAP.md) · [Concurrence](docs/AUDIT-CONCURRENCE.md) · [Direction artistique](DESIGN.md)

## Licence

[GPL-3.0](LICENSE) : tu peux utiliser, modifier et partager Enclave. Si tu distribues une version modifiée, elle doit garder cette licence et fournir son code source.

Un projet [GuloLab](https://github.com/GuloLab).
