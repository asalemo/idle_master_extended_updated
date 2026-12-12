# Library and stability checks

## Large library

Windows x64, headless Edge, one synthetic library of 2,500 games with artwork off and no external network requests. Start the entire queue, jump to the last game, apply 30 readings and force layout after each one. The table shows medians of three alternating runs per build on the same machine. Other machine activity, including builds, was uncontrolled.

| Desktop | Covers in page | DOM elements | Browser task time | JS heap after collection |
| --- | ---: | ---: | ---: | ---: |
| 2.0.0-beta.1 | 2,500 | 27,637 | 2,102.5 ms | 68.16 MiB |
| 2.0.0-beta.2 | 100 | 1,244 | 117.3 ms | 6.31 MiB |

These figures measure browser work on one large synthetic library. They exclude the native application's total memory, Steam latency and the actual award of cards. The test verifies that all 2,500 games are selected, the last game stays visible, browsing works and search covers every page.

Run `node benchmark-library.mjs` from the built desktop folder with Edge installed, or set `BROWSER_CHANNEL=chrome`. Pass a prior build directory followed by `dist` to compare builds. CI checks the page size and behavior without imposing a machine-specific time threshold. Set `SOAK_MINUTES=30` for a continuous single-page test with synthetic rotations. Heap sampling uses forced collection once a minute.

## CLI stability

Run `./Test-Stability.ps1 -Minutes 60` in PowerShell 7 on Windows after a release build. Set `-RotationMinutes 3` for faster rotations. The script runs repeated eight-game passes with a synthetic clock and checks queue order, exclusions, unchanged counts, simulated drops, rotations and shutdown. It samples only its child processes. Each completed pass starts a new CLI process. The final partial pass ends by closing the control pipe. Counters exclude browser, Steam and security software activity.

## Offline badge parser comparison

Windows x64, 16 logical processors. Run Benchmark.ps1 -CSharpDirectory <1.12.1-folder> after building the release CLI and placing its matching Steamworks DLL beside it. The optimized .NET Framework console harness binds the published Badge.ReadRemainingCards method. The Rust CLI uses the actual individual badge parser with a cached CSS selector. Both load the same small HTML document 100,000 times and require checksum 400,000. Startup includes one warmup parse. Measurements exclude that warmup, sample one owned process every ~20 ms and include exit. No GUI, Steam client interaction, HTTP or workers. Other system load and Defender were uncontrolled.

| Run | Ready ms | Wall ms | CPU seconds | Machine CPU % | Samples | Working set mean / peak MiB | Private mean / peak MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Rust |27|315|0.188|3.72|9|8.09 / 8.09|1.53 / 1.53|
| C# |634|682|0.313|2.86|22|28.54 / 29.21|23.07 / 23.92|
| C# |81|669|0.297|2.77|17|29.07 / 29.17|23.79 / 23.87|
| Rust |24|304|0.219|4.50|6|8.09 / 8.09|1.54 / 1.54|
| Rust |22|301|0.156|3.24|6|8.09 / 8.09|1.53 / 1.53|
| C# |70|650|0.281|2.71|13|29.14 / 29.23|23.85 / 23.93|

Median elapsed time 304 vs 669 ms. Short runs have coarse CPU counters and can miss memory peaks. The harness and runtime loading costs differ. No inference about sustained desktop memory, antivirus load, live Steam latency or drop rates.
