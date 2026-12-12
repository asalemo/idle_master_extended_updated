# Offline badge parser comparison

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
