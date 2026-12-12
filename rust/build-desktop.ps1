$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    & .\build-windows.ps1
    Set-Location desktop
    npm ci --no-fund --no-audit
    if ($LASTEXITCODE) {throw 'Failed to install UI dependencies'}
    npm run check
    if ($LASTEXITCODE) {throw 'Svelte checks failed'}
    npm run build
    if ($LASTEXITCODE) {throw 'Dashboard build failed'}
    cargo build --manifest-path src-tauri/Cargo.toml --locked -j 4
    if ($LASTEXITCODE) {throw 'Tauri build failed'}
    $output=Join-Path $PSScriptRoot 'target/debug'
    Copy-Item -LiteralPath 'src-tauri/target/debug/idle-master-desktop.exe' -Destination $output -Force
    Write-Output (Join-Path $output 'idle-master-desktop.exe')
} finally {
    Pop-Location
}
