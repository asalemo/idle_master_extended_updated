# Idle Master Rust 2.0.0-rc.1

[Télécharger la RC1](https://github.com/asalemo/idle-master-rust/releases/tag/v2.0.0-rc.1) · [Guide en français](GUIDE.md#français) · [Notes de version](RELEASE.md#français) · [English](README.md)

Idle Master Rust affiche les jeux Steam pour lesquels le badge indique encore des cartes à récupérer. Choisissez une pochette pour consulter le compteur et préparer la file. Pendant le passage, la barre du bas affiche le jeu actif, la durée sans changement et le nombre de cartes estimé. **Diagnostics** explique les interruptions.

## Choisir un téléchargement

| Système | Installation | Version portable |
| --- | --- | --- |
| Windows x64 | MSI avec WebView2 déjà installé | ZIP |
| macOS sur Apple Silicon | DMG | tar.gz |
| Ubuntu 24.04 x64 | DEB | tar.gz |

Téléchargez un seul paquet dans les fichiers de la [RC1](https://github.com/asalemo/idle-master-rust/releases/tag/v2.0.0-rc.1). Le fichier `SHA256SUMS.txt` permet de vérifier l’intégrité du téléchargement. L’éditeur de cette version de test n’a pas de signature vérifiée. Le paquet macOS n’est pas notarié. Respectez les avertissements de votre système.

## Essayer en trois minutes

1. Choisissez **Français** puis **Essayer sans compte**. Ce mode utilise huit jeux fictifs, sans accès à Steam.
2. Sélectionnez **3 min**, puis **Simuler**. Le jeu Solar Drift reste à quatre cartes avant de céder la place à Skyline Valley. Vérifiez le délai dans **Diagnostics**.
3. Remettez **2 h** avant de quitter la simulation. Pour un essai réel, consultez le [test avec un seul jeu](GUIDE.md#tester-un-jeu-avec-steam). La lecture des badges ne lance aucun jeu.
4. Comparez le compteur au badge. Seul l’inventaire Steam confirme la réception d’une carte. Les délais et l’obtention des cartes dépendent de Steam.

La mémorisation de la session et la sauvegarde de la file sont facultatives et indépendantes. Les jeux privés sont écartés. Vous pouvez désactiver les pochettes Steam avant la connexion. La recherche automatique de mises à jour est désactivée par défaut.

## Origine

Cette réécriture indépendante en Rust et Tauri s’inspire d’[Idle Master Extended de Jonas Nilson](https://github.com/jonas-med-ett-s/idle_master_extended) et d’[Idle Master de jshackles](https://github.com/jshackles/idle_master). Elle a débuté sur le [fork Windows](https://github.com/asalemo/idle_master_extended_updated/tree/rewrite/rust) et conserve la [licence GPL version 2](LICENSE). Les composants Steamworks de Valve ont leurs propres conditions. Ce projet est indépendant de Valve.
