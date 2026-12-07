# Diagnostics and recovery

- **Game skipped (private)** means Steam marks that title private. Steam does not award trading cards while that setting is active.
- **HTTP 401 or privacy unavailable** means the application could not check the list. Reconnect if the saved session has expired. If Steam still refuses the check, **File → Continue without the privacy check** is an explicit choice for the current session only.
- **Failed badge read** means the previous count could not be confirmed. Inspect the game's Steam badge to compare.
- **Helper ready** confirms local Steam API initialization. A rotation describes the time the badge count stayed unchanged.

- **Session expired** means Steam requires a new sign-in. Select **Remember this Steam session on this PC** before signing in again if you want to use the headless checks.
- **Cards remaining** lists the last confirmed badge count alongside observed statuses. A game with a failed read can retain an earlier count until Steam confirms a new value.

To check one game without opening a window, pass its AppID to the console check. The command uses a remembered Steam session and exits without launching a game.

```powershell
.\IdleMasterExtended.exe --check-card-overview 745850 | ForEach-Object { $_ }
```

For terminal monitoring, capture stdout from `IdleMasterExtended.exe --diagnostics-console` using PowerShell:

```powershell
.\IdleMasterExtended.exe --diagnostics-console | ForEach-Object { $_ }
```

The diagnostic stream includes events and AppIDs. It stays in the terminal unless you redirect it to a file.
