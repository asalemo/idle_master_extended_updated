# Idle Master CLI • Rust prototype

The Rust experiment lives in this directory on the rewrite/rust branch. The existing Windows application is independent.

## Windows x64

Use stable Rust (MSVC), Visual Studio C++ build tools and PowerShell. From the rust directory run

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
.\build-windows.ps1
.\target\debug\idle-master-cli.exe --help
```

The script places the matching Steamworks DLL next to the executable. It only runs the help command.

## Steam Community

Run `cargo run --locked -- check-steam` to validate your own Steam Community web session and read one badge page. Run `cargo run --locked -- badges` to scan paginated badges. Each command prompts locally for the steamLoginSecure cookie value with echo disabled. This secret grants account access. Never share it or pass it as an argument. The CLI has no password login, browser integration, session persistence or access to the Windows app's saved session.

Output lists AppID, remaining drops and game title. Foil badges and confirmed zero counts are omitted. A question mark means an unknown count, excluded from the total. The parser requests English pages and checks the signed-in Steam ID. A changed page format can cause a failed check.

## One game

Use a signed-in Steam desktop client. Stop other idlers before testing. Run `cargo run --locked -- test-game 397270 60` only if you own that game and want to report activity for it. Substitute your own AppID. This command uses the active Steam desktop account independently of the web session. It can affect visible Steam activity and playtime. It does not check privacy or other active games.

The command initializes Steamworks for one AppID, checks the license, connection and reported AppID, and pumps callbacks until timeout (1–900 seconds, default 60), Ctrl+C or disconnection. It does not start the game's executable. Steamworks initialization alone does not confirm playtime credit or a card drop. Compare the badge before and after separately.

Offline tests use synthetic HTML and simulated timing and connection states. They do not authenticate or start a Steam session.
