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

From the rust directory, use the following commands on Windows.

```powershell
# Validate the existing Idle Master Windows session without copying it to disk
cargo run --locked -- check-steam --desktop
# Read all pages and print totals only
cargo run --locked -- badges --desktop --summary
# Explicitly remember the validated session for the Rust CLI
cargo run --locked -- check-steam --desktop --remember
# Revalidate the Rust session and list badges
cargo run --locked -- badges
# Remove only the local Rust copy
cargo run --locked -- forget
```

By default the CLI uses its own saved session or prompts for a masked steamLoginSecure value. Use `--prompt` to replace an expired session manually. Never share this secret or put it in arguments. The CLI does not collect passwords or open a browser. The desktop option reads only the existing manual session of Idle Master Extended, not the Steam client or a browser.

Only `--remember` writes a session, after Steam confirms the account and returns the first badge page. Windows DPAPI protects the file at `%LOCALAPPDATA%\IdleMasterRust\session.bin` for the current Windows user. Other programs running as that user could decrypt it. Forgetting the local copy does not revoke the Steam session or remove the C# copy. Storage and desktop reuse require Windows.

Output lists AppID, remaining drops and game title. Foil badges and confirmed zero counts are omitted. A question mark means an unknown count, excluded from the total. The parser requests English pages and checks the signed-in Steam ID. A changed page format can cause a failed check.

## One game

Use a signed-in Steam desktop client. Stop other idlers before testing. Run `cargo run --locked -- test-game 397270 60` only if you own that game and want to report activity for it. Substitute your own AppID. This command uses the active Steam desktop account independently of the web session. It can affect visible Steam activity and playtime. It does not check privacy or other active games.

The command initializes Steamworks for one AppID, checks the license, connection and reported AppID, and pumps callbacks until timeout (1–900 seconds, default 60), Ctrl+C or disconnection. It does not start the game's executable. Steamworks initialization alone does not confirm playtime credit or a card drop. Compare the badge before and after separately.

Offline tests use synthetic HTML and simulated timing and connection states. They do not authenticate or start a Steam session.
