[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Before,
    [string]$After,
    [ValidateRange(1,10)][int]$Trials = 3,
    [ValidateRange(3,60)][int]$WindowSeconds = 12,
    [ValidateRange(1,2147483647)][int]$AppId = 397270
)

$ErrorActionPreference = 'Stop'
$targets = [ordered]@{ Before = (Resolve-Path -LiteralPath $Before).Path }
if ($After) { $targets.After = (Resolve-Path -LiteralPath $After).Path }

function Get-DefenderSample {
    Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "Name='MsMpEng'"
}

foreach ($trial in 1..$Trials) {
    $labels = @($targets.Keys)
    if ($labels.Count -eq 2 -and $trial % 2 -eq 0) { [Array]::Reverse($labels) }
    foreach ($label in $labels) {
        $path = $targets[$label]
        $start = [Diagnostics.ProcessStartInfo]::new($path, "--check-steam $AppId")
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $start.WorkingDirectory = Split-Path -Parent $path

        $beforeSample = Get-DefenderSample
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $process = [Diagnostics.Process]::Start($start)
        try {
            $output = $process.StandardOutput.ReadToEndAsync()
            $errors = $process.StandardError.ReadToEndAsync()
            if (!$process.WaitForExit($WindowSeconds * 1000)) {
                $process.Kill()
                $process.WaitForExit()
                throw 'Steam check exceeded the measurement window.'
            }
            $elapsed = $timer.Elapsed
            $secondsLeft = [Math]::Max(0, $WindowSeconds * 1000 - $elapsed.TotalMilliseconds)
            Start-Sleep -Milliseconds ([int]$secondsLeft)
            $afterSample = Get-DefenderSample

            if ($process.ExitCode -ne 0 -or $errors.Result) {
                throw "Steam check failed with exit code $($process.ExitCode)."
            }
            if (!$beforeSample -or !$afterSample -or $beforeSample.IDProcess -ne $afterSample.IDProcess) {
                throw 'CPU counters for the same Defender process are required.'
            }
            $cpuTicks = [double]($afterSample.PercentProcessorTime - $beforeSample.PercentProcessorTime)
            $wallTicks = [double]($afterSample.Timestamp_Sys100NS - $beforeSample.Timestamp_Sys100NS)
            if ($wallTicks -le 0 -or $cpuTicks -lt 0) { throw 'Defender counters did not yield a valid interval.' }
            [pscustomobject]@{
                Version = $label
                Trial = $trial
                CheckMilliseconds = [Math]::Round($elapsed.TotalMilliseconds)
                MeasurementSeconds = [Math]::Round($wallTicks / 1e7, 2)
                DefenderCpuSeconds = [Math]::Round($cpuTicks / 1e7, 3)
                DefenderMeanPercent = [Math]::Round(100 * $cpuTicks / $wallTicks / [Environment]::ProcessorCount, 3)
                Console = $output.Result.Trim()
            }
        }
        finally { $process.Dispose() }
    }
}
