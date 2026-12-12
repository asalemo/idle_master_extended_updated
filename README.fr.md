# Idle Master Extended Updated

**Idle Master Rust 2.0.0-rc.1** · [Guide français pour Windows, macOS et Linux](rust/GUIDE.md#français) · [Paquets de test](https://github.com/asalemo/idle_master_extended_updated/actions/workflows/rust-desktop.yml?query=branch%3Arewrite%2Frust)

La version de test inclut dix langues et des paquets MSI pour Windows x64, DMG pour Mac Apple Silicon et DEB pour Ubuntu 24.04 x64. Choisis **Essayer sans compte** pour découvrir les pochettes, les compteurs et la rotation en simulation. La version Windows publiée ci-dessous reste en C#.

Idle Master Extended lit le nombre de cartes restantes sur tes badges Steam et lance un processus auxiliaire pour les jeux admissibles. Steam décide quand les cartes sont attribuées.

**Version actuelle : 1.12.1 pour Windows x64.** [Télécharger le ZIP Windows](https://github.com/asalemo/idle_master_extended_updated/releases/latest) · [Guide en français](https://github.com/asalemo/idle_master_extended_updated/wiki/Premiers-pas) · [English](README.md)

1. Extrais le ZIP complet et ouvre Steam, puis `IdleMasterExtended.exe`.
2. Choisis la connexion Steam ou la saisie manuelle. L’option **Mémoriser la session Steam sur ce PC** est facultative. Windows chiffre la session pour ton compte et Idle Master la vérifie au démarrage. **Se déconnecter** efface la copie locale.
3. Ouvre **Fichier → Réglages** pour choisir la langue et le délai de rotation. Redémarre après un changement de langue.

La file ignore les jeux marqués **privés** dans Steam. Par défaut, elle passe au jeu suivant après **120 minutes** sans évolution confirmée du compteur. Le menu **Diagnostics** donne la raison des exclusions, des rotations et des erreurs.

Dans **Fichier → File de jeux**, coche **Jeux possédés et non installés** pour afficher les jeux que Steam confirme comme possédés et dont le badge indique encore des cartes. Le filtre agit sur l’affichage de la liste.

Dans **Fichier → Cartes restantes**, retrouve la miniature Steam, le dernier compteur confirmé et l’état connu pour chaque jeu, y compris les jeux privés, les rotations et les erreurs de lecture.

[Filtrer la file et vérifier les cartes restantes](https://github.com/asalemo/idle_master_extended_updated/wiki/Premiers-pas#filtrer-la-file-et-vérifier-les-cartes-restantes) · [Guide hors ligne](guides/Premiers-pas.md)

[Connexion, file et rotation](https://github.com/asalemo/idle_master_extended_updated/wiki/Premiers-pas) · [Tester un jeu](https://github.com/asalemo/idle_master_extended_updated/wiki/Tester-un-seul-jeu) · [Lire Diagnostics](https://github.com/asalemo/idle_master_extended_updated/wiki/Lire-les-erreurs-dans-Diagnostics)
