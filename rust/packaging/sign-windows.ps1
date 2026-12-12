# Only used for a deliberate --sign build with an existing user certificate.
param([Parameter(Mandatory)][string]$FilePath)
$ErrorActionPreference = 'Stop'
if ($env:IDLE_WINDOWS_THUMBPRINT -notmatch '^[A-Fa-f0-9]{40}$') { throw 'Set the code signing certificate thumbprint.' }
$cert = Get-Item -LiteralPath ("Cert:\CurrentUser\My\" + $env:IDLE_WINDOWS_THUMBPRINT)
if (!$cert.HasPrivateKey) { throw 'No signing key available' }
$null = Set-AuthenticodeSignature -LiteralPath $FilePath -Certificate $cert -HashAlgorithm SHA256 -TimestampServer 'http://timestamp.digicert.com'
$verified = Get-AuthenticodeSignature -LiteralPath $FilePath
if ($verified.Status -ne 'Valid' -or !$verified.TimeStamperCertificate -or $verified.SignerCertificate.Thumbprint -ne $cert.Thumbprint) { throw 'Code signature verification failed.' }
