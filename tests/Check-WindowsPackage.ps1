[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$BuildDirectory,
    [Parameter(Mandatory)][string]$OutputZip
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$bin = (Resolve-Path -LiteralPath $BuildDirectory).Path
$zip = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputZip)
$localization = Join-Path $root 'Source/IdleMasterExtended/localization'
$default = ([xml](Get-Content -LiteralPath (Join-Path $localization 'strings.resx') -Raw)).root.data
$locales = 'ar','bn','de','es','fr','hi','id','it','pt','pt-BR','ur','zh'
$formatPattern = '\{\d+[^{}]*\}|__num__'
$required = @(
    'IdleMasterExtended.exe','IdleMasterExtended.exe.config','steam-idle.exe','steam_api64.dll','Steamworks.NET.dll',
    'HtmlAgilityPack.dll','Microsoft.Web.WebView2.Core.dll','Microsoft.Web.WebView2.WinForms.dll',
    'runtimes/win-x64/native/WebView2Loader.dll','README.md','README.fr.md','LICENSE',
    'guides/Getting-started.md','guides/Premiers-pas.md','guides/Diagnostics-and-recovery.md',
    'guides/Lire-les-erreurs-dans-Diagnostics.md'
)
foreach ($locale in $locales) {
    $values = @{}
    $resource = Join-Path $localization "strings.$locale.resx"
    foreach ($item in ([xml](Get-Content -LiteralPath $resource -Raw -Encoding utf8)).root.data) {
        if ($values.ContainsKey($item.name)) { throw "Duplicate resource $locale/$($item.name)" }
        $values[$item.name] = $item.value
    }
    foreach ($item in $default) {
        $translated = $values[$item.name]
        if ([string]::IsNullOrWhiteSpace($translated)) { throw "Missing translation $locale/$($item.name)" }
        $expected = @([regex]::Matches($item.value,$formatPattern) | ForEach-Object Value | Sort-Object)
        $found = @([regex]::Matches($translated,$formatPattern) | ForEach-Object Value | Sort-Object)
        if (($expected -join '|') -cne ($found -join '|')) { throw "Format mismatch $locale/$($item.name)" }
    }
    $satellite = "Languages/$locale/IdleMasterExtended.resources.dll"
    $satellitePath = Join-Path $bin $satellite
    if (!(Test-Path -LiteralPath $satellitePath -PathType Leaf)) { throw "Missing compiled language $locale" }
    $assembly = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($satellitePath))
    $stream = $assembly.GetManifestResourceStream("IdleMasterExtended.localization.strings.$locale.resources")
    if (!$stream) { throw "Missing compiled resources for $locale" }
    $compiledStrings = @{}
    $reader = [Resources.ResourceReader]::new($stream)
    try { foreach ($item in $reader) { $compiledStrings[$item.Key] = $item.Value } }
    finally { $reader.Dispose() }
    foreach ($item in $default) {
        if (($compiledStrings[$item.name] -replace '\r\n',"`n") -cne ($values[$item.name] -replace '\r\n',"`n")) {
            throw "Compiled translation differs from source $locale/$($item.name)"
        }
    }
    $required += $satellite
}

foreach ($path in $required | Where-Object { $_ -notmatch '^(README|LICENSE|guides/)' }) {
    if (!(Test-Path -LiteralPath (Join-Path $bin $path) -PathType Leaf)) { throw "Missing build entry $path" }
}

[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($zip))
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$temporary = $zip + '.' + [Guid]::NewGuid().ToString('N') + '.tmp'
try {
    $archive = [IO.Compression.ZipFile]::Open($temporary, [IO.Compression.ZipArchiveMode]::Create)
    try {
        $compiled = @(Get-ChildItem -LiteralPath $bin -File | Where-Object { $_.Extension -in '.dll','.exe','.config' })
        foreach ($folder in 'Languages','runtimes') {
            $compiled += Get-ChildItem -LiteralPath (Join-Path $bin $folder) -File -Recurse
        }
        foreach ($file in $compiled) {
            $entry = $file.FullName.Substring($bin.TrimEnd('\').Length + 1).Replace('\','/')
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry)
        }
        foreach ($file in 'README.md','README.fr.md','LICENSE') {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $root $file), $file)
        }
        foreach ($entry in $required | Where-Object { $_ -like 'guides/*' }) {
            $file = Join-Path $root $entry
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file, $entry)
        }
    }
    finally { $archive.Dispose() }

    $archive = [IO.Compression.ZipFile]::OpenRead($temporary)
    try {
        $entries = @($archive.Entries | ForEach-Object FullName)
        foreach ($path in $required) {
            if ($path -cnotin $entries) { throw "Missing package entry $path" }
        }
    }
    finally { $archive.Dispose() }

    if ([IO.File]::Exists($zip)) { [IO.File]::Replace($temporary, $zip, [System.Management.Automation.Language.NullString]::Value) }
    else { [IO.File]::Move($temporary, $zip) }
}
finally { [IO.File]::Delete($temporary) }

Get-FileHash -LiteralPath $zip -Algorithm SHA256
