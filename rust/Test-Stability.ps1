# Exercise only the accelerated synthetic CLI. No Steam client, vault, UI or checkpoint.
[CmdletBinding()]
param(
    [ValidateRange(1, 1440)][int]$Minutes = 60,
    [string]$Binary = (Join-Path $PSScriptRoot 'target/packaged/idle-master-cli.exe'),
    [ValidateRange(3, 1440)][int]$RotationMinutes = 240
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'Windows process counters require PowerShell 7 on Windows.' }
$path = (Resolve-Path -LiteralPath $Binary).Path
$logical = [Environment]::ProcessorCount
$clock = [Diagnostics.Stopwatch]::StartNew()
$deadline = 60 * $Minutes
$samples = [Collections.Generic.List[object]]::new()
$passes = 0
$launches = 0
$starts = 0
$readings = 0
$stalls = 0
$cpu = 0.0
$startup = 0.0
$previousReport = 0
$expected = @(101,102,103,107,108,109,110,111)
$version = (Get-Item -LiteralPath (Join-Path (Split-Path -Parent $path) 'idle-master-desktop.exe') -ErrorAction SilentlyContinue).VersionInfo.ProductVersion
Write-Output "CLI SHA256=$((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash)"
Write-Output "Begin $([DateTimeOffset]::Now.ToString('o')) CLI=$path desktopVersion=$version cores=$logical duration=$Minutes min rotation=$RotationMinutes min"
while ($clock.Elapsed.TotalSeconds -lt $deadline) {
    $psi = [Diagnostics.ProcessStartInfo]::new()
    $psi.FileName = $path
    $psi.WorkingDirectory = Split-Path -Parent $path
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardInput = $true
    foreach ($arg in @('__desktop','run',"$RotationMinutes",'demo')) { $psi.ArgumentList.Add($arg) }
    $begin = $clock.Elapsed.TotalSeconds
    $p = [Diagnostics.Process]::Start($psi)
    $launches++
    $position = 0
    $stopping = $false
    $rotations = 0
    $drops = 0
    $plan = $false
    $last = $begin
    $next = $begin + 1
    try {
        $p.StandardInput.WriteLine('[[101,102,103,107,108,109,110,111],true]')
        $p.StandardInput.Flush()
        $line = $p.StandardOutput.ReadLineAsync()
        while ($true) {
            $now = $clock.Elapsed.TotalSeconds
            if ($now -ge $deadline -and !$stopping) {
                $stopping = $true
                $p.StandardInput.Close()
            }
            if ($now - $last -gt 15) { throw 'No engine progress for 15 seconds' }
            if ($now -ge $next) {
                $p.Refresh()
                if (!$p.HasExited) {
                    $samples.Add([pscustomobject]@{
                        Pass=$launches; Time=$now; Private=$p.PrivateMemorySize64 / 1MB
                        Working=$p.WorkingSet64 / 1MB; Handles=$p.HandleCount
                    })
                }
                $next = $now + 1
            }
            if (!$line.Wait(200)) { continue }
            $raw = $line.Result
            if ($null -eq $raw) { break }
            $line = $p.StandardOutput.ReadLineAsync()
            if (!$raw.StartsWith('{')) { continue }
            $last = $clock.Elapsed.TotalSeconds
            $e = $raw | ConvertFrom-Json
            switch ($e.type) {
                'plan' {
                    if (($e.games.id -join ',') -ne ($expected -join ',') -or $e.private -ne 1 -or $e.unknown -ne 1) { throw 'Unexpected eligibility' }
                    $plan = $true
                    $startup += $last - $begin
                }
                'started' {
                    if (!$plan -or $expected[$position] -ne $e.id) { throw 'Incorrect queue order' }
                    $position++
                    $starts++
                }
                'reading' {
                    if ($e.id -ne $expected[$position-1] -or $e.drops -lt $drops -or $e.count -lt 0) { throw 'Inconsistent counters' }
                    $drops = $e.drops
                    $readings++
                }
                'stalled' {
                    if ($e.id -notin 101,103) { throw 'Unexpected rotation' }
                    $rotations++
                    $stalls++
                }
                'transition' {}
                default { throw "Unexpected event $($e.type)" }
            }
        }
        if (!$p.WaitForExit(5000) -or $p.ExitCode -ne 0) { throw 'Unclean engine exit' }
        $cpu += $p.TotalProcessorTime.TotalSeconds
        if (!$stopping) {
            if ($position -ne 8 -or $rotations -ne 2 -or $drops -ne 45) { throw "Incomplete pass $position/$rotations/$drops" }
            $passes++
        }
        if ($clock.Elapsed.TotalSeconds - $previousReport -ge 240 -or $launches -eq 1) {
            $previousReport = [int]$clock.Elapsed.TotalSeconds
            Write-Output "t=$previousReport s launches=$launches complete=$passes starts=$starts readings=$readings rotations=$stalls CPU=$cpu s"
        }
    } finally {
        if (!$p.HasExited) { $p.Kill(); $p.WaitForExit() }
        $p.Dispose()
    }
}
$clock.Stop()
$seconds = $clock.Elapsed.TotalSeconds
[pscustomobject]@{
    Seconds=[math]::Round($seconds,2); LogicalCPU=$logical; CpuSeconds=$cpu
    MachinePercent=[math]::Round(100*$cpu/$seconds/$logical,6)
    Launches=$launches; CompletePasses=$passes; Games=$starts; Readings=$readings; Stalls=$stalls
    PlanMeanMs=[math]::Round(1000*$startup/$launches,2); Samples=$samples.Count
} | ConvertTo-Json -Compress
foreach ($key in 'Working','Private','Handles') {
    $m = $samples | Measure-Object -Property $key -Average -Maximum
    $first = ($samples | Where-Object Pass -eq 1 | Measure-Object -Property $key -Average).Average
    $final = ($samples | Where-Object Pass -eq ([Math]::Max(1,$passes)) | Measure-Object -Property $key -Average).Average
    Write-Output "$key mean=$($m.Average) peak=$($m.Maximum) firstPass=$first lastFullPass=$final"
}
