# Idle Master Extended Updated

**Idle Master Rust 2.0.0-rc.1** · [Windows, macOS and Linux builds](https://github.com/asalemo/idle_master_extended_updated/actions/workflows/rust-desktop.yml?query=branch%3Arewrite%2Frust) · [Offline walkthrough](rust/GUIDE.md#english) · [Guide en français](rust/GUIDE.md#français)

The release candidate includes ten languages and MSI, DMG and DEB packages for Windows x64, Apple Silicon and Ubuntu 24.04 x64. The Rust library lets you inspect game covers, check remaining drops and see what interrupted a pass. Choose **Try without an account** to explore the simulation. The published Windows release below still uses C#.

Idle Master Extended reads the trading card drops remaining on your Steam badges and runs a helper for eligible games. Steam decides when cards drop.

**Current version: 1.12.1 for Windows x64.** [Download the Windows ZIP](https://github.com/asalemo/idle_master_extended_updated/releases/latest) · [User guide](https://github.com/asalemo/idle_master_extended_updated/wiki) · [Français](README.fr.md)

## Getting started

1. Download and extract the complete Windows ZIP. Keep the helper, DLLs, `Languages` and `runtimes` alongside `IdleMasterExtended.exe`.
2. Start the Steam desktop client and sign in. Open Idle Master Extended and select **Sign In**.
3. Choose **Sign in with Steam** or **Enter session details manually**. To reuse the session, select **Remember this Steam session on this PC** before signing in. Windows encrypts the saved session for your account. Idle Master validates it at startup and clears it when you sign out.
4. Open **File → Settings** to choose your language and rotation delay. Restart the application after changing language.

## Game queue and card drops

- The automatic queue skips games marked **Private** in Steam. [Valve explains why private games cannot receive cards](https://help.steampowered.com/en/faqs/view/1150-C06F-4D62-4966).
- With one active game, the default rotation delay is **120 minutes** without a confirmed change in the badge counter. **File → Game queue** shows upcoming and deferred games and lets you prioritize a title or keep it active.
- In **File → Game queue**, select **Owned and not installed** to show games Steam confirms you own whose badges have drops left. The filter changes the displayed list.
- **File → Cards remaining** shows each game’s Steam thumbnail, latest confirmed card count and known status, including private games, rotation and read errors.
- **File → Test a game** searches installed titles. **Diagnostics** shows why games were skipped, helper failures and rotations. To monitor from a terminal, start the app with `--diagnostics-console` and capture standard output.
- The interface is available in English, French, German, Italian, Spanish, Portuguese, Simplified Chinese, Arabic, Hindi, Bengali, Indonesian and Urdu, alongside the existing community translations. Older partial translations fall back to English.

[Filter the queue and check remaining cards](https://github.com/asalemo/idle_master_extended_updated/wiki/Getting-started#filter-owned-games-and-check-cards-remaining) · [Offline guide](guides/Getting-started.md)

[Setup and queue guide](https://github.com/asalemo/idle_master_extended_updated/wiki/Getting-started) · [Diagnostics and troubleshooting](https://github.com/asalemo/idle_master_extended_updated/wiki/Diagnostics-and-recovery) · [Building from source](https://github.com/asalemo/idle_master_extended_updated/wiki/Building-from-source)

Based on [Idle Master Extended by Jonas Nilson](https://github.com/jonas-med-ett-s/idle_master_extended) and [Idle Master by jshackles](https://github.com/jshackles/idle_master). See the [license](LICENSE).
