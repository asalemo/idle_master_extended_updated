$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $messages = cargo build --locked --message-format=json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    $events = $messages | ForEach-Object { ConvertFrom-Json $_ }
    $executable = ($events | Where-Object { $_.executable -and $_.target.name -eq 'idle-master-cli' }).executable
    $native = ($events | Where-Object { $_.reason -eq 'build-script-executed' -and $_.package_id -match 'steamworks-sys' }).out_dir
    if (!$executable -or !$native) { throw 'Missing CLI or Steamworks output' }
    Copy-Item -LiteralPath (Join-Path $native 'steam_api64.dll') -Destination (Split-Path $executable) -Force
    & $executable --help
    if ($LASTEXITCODE -ne 0) { throw 'CLI smoke test failed' }
} finally {
    Pop-Location
}
