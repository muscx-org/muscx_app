param(
    [Parameter(Mandatory=$true)][string]$RuntimePath,
    [Parameter(Mandatory=$true)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$ExpectedSha256,
    [string]$InstallDirectory = $PSScriptRoot
)
$ErrorActionPreference = 'Stop'
$runtime = (Resolve-Path -LiteralPath $RuntimePath).Path
$actual = (Get-FileHash -LiteralPath $runtime -Algorithm SHA256).Hash
if ($actual -ne $ExpectedSha256) { throw 'Runtime hash does not match the independently verified publisher hash.' }
$bytes = [System.IO.File]::ReadAllBytes($runtime)
if ($bytes.Length -lt 256 -or [System.Text.Encoding]::ASCII.GetString($bytes,0,2) -ne 'MZ') { throw 'Expected a Windows libmpv 2 DLL.' }
$pe = [BitConverter]::ToInt32($bytes,60)
if ($pe -lt 0 -or $pe + 26 -gt $bytes.Length -or [BitConverter]::ToUInt16($bytes,$pe+4) -ne 0x8664) { throw 'Expected an x64 Windows audio runtime.' }
$destination = Join-Path (Resolve-Path -LiteralPath $InstallDirectory).Path 'libmpv-2.dll'
Copy-Item -LiteralPath $runtime -Destination $destination
Write-Output 'Audio runtime installed. Keep its publisher notices and source information. Restart Muscx to use it.'
