# Windows development checks

The development build can check an existing remembered Steam session from a terminal. The command validates Steam Community access, checks whether the selected game is private and reads its badge when eligible. Omit the AppID to sample an eligible game on the first badge page.

```powershell
.\IdleMasterExtended.exe --check-steam 397270 | ForEach-Object { $_ }
```

This command exits without opening a window, starting a Steam helper or changing the remembered session. Its exit codes are 0 for a successful check (including a private game skipped), 2 for invalid usage, 3 for missing, expired or unavailable session, 4 for failed privacy verification, 5 for no suitable or readable badge, and 6 for another check failure. This operation does not ask for credentials.

The automatic queue's default order favors games that have shown a confirmed card decrease while their helper was active during the current session. Explicit sorting and manually prioritized games keep their existing behavior. A deferred game waits behind other available titles. Open **Diagnostics → Game summaries** for the opening and latest count, helper active time, last confirmed read and read failures. Data from this view stays in memory.

Use the Windows package workflow to build both executables, run the offline fixtures and verify the translations and ZIP structure. The workflow uploads a ZIP as a build artifact.

To compare startup behavior, pass two builds that support the console check:

```powershell
.\tests\Measure-DefenderStartup.ps1 -Before <before-exe> -After <after-exe> -AppId 397270
```

The benchmark runs the console-only Steam startup checks, samples Defender's total CPU usage over a fixed window and alternates the order. The baseline for the startup optimization used the old two-validation sequence in the same console check. The optimized sequence validates once. Defender counters include other Defender work that happens during the observation window.
