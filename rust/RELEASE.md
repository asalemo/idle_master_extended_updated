# Idle Master Rust 2.0.0-rc.1

[English guide](https://github.com/asalemo/idle-master-rust/blob/v2.0.0-rc.1/GUIDE.md#english) · [Guide français](https://github.com/asalemo/idle-master-rust/blob/v2.0.0-rc.1/GUIDE.md#français)

| Platform | Installer | Portable |
| --- | --- | --- |
| Windows x64 | `IdleMaster-2.0.0-rc.1-win32-x64.msi` | `IdleMaster-2.0.0-rc.1-win32-x64.zip` |
| macOS Apple Silicon | `IdleMaster-2.0.0-rc.1-darwin-arm64.dmg` | `IdleMaster-2.0.0-rc.1-darwin-arm64.tar.gz` |
| Ubuntu 24.04 x64 | `IdleMaster-2.0.0-rc.1-linux-x64.deb` | `IdleMaster-2.0.0-rc.1-linux-x64.tar.gz` |

## English

This first release candidate includes the Rust engine, desktop library and command line tool. It runs independently of the C# application. Choose one package above, check its hash against `SHA256SUMS.txt` and follow the included guide. Windows requires WebView2.

- Explore the library in ten languages, search across pages and choose a single game or a queue.
- Use Steam Guard QR sign-in or manual entry. Saving the session and restoring a queue are separate choices.
- Private games are skipped. The timer pauses during detected conflicts and continues if the count is unchanged. Diagnostics explains stalled games.
- Choose **Try without an account → 3 min → Simulate** first. Restore **2 h** afterwards. A decrease in the badge counter estimates drops. Check the Steam inventory for actual awards.

**Testing limits.** The automated tests use synthetic data. Live sign-in and drops still need testing. These files have no verified publisher signature. The macOS application has an ad hoc signature and lacks notarization. Follow your system’s security guidance. Do not share session cookies, QR codes or account information in bug reports.

## Français

Cette première version candidate comprend le moteur Rust, la bibliothèque et l’outil en ligne de commande. Elle fonctionne sans l’application C#. Choisissez un seul paquet dans le tableau, vérifiez son empreinte avec `SHA256SUMS.txt` puis suivez le guide inclus. Windows nécessite WebView2.

- Parcourez les jeux en dix langues et choisissez un seul jeu ou une file.
- Connectez-vous par QR code Steam Guard ou saisie manuelle. La mémorisation de la session et la reprise de la file sont indépendantes.
- Les jeux privés sont ignorés. La rotation se met en pause si un autre jeu est détecté et conserve le temps écoulé si le compteur reste identique.
- Commencez par **Essayer sans compte → 3 min → Simuler** puis remettez **2 h**. Consultez **Diagnostics** en cas de blocage. Seul l’inventaire Steam confirme les cartes reçues.

**Limites du test.** Les contrôles automatisés utilisent des données fictives. La connexion réelle et les cartes restent à vérifier. Les paquets n’ont pas de signature d’éditeur vérifiée. L’application macOS n’est pas notariée. Respectez les avertissements du système. Ne joignez jamais de cookie, de QR code ou d’information de compte à un rapport de bug.
