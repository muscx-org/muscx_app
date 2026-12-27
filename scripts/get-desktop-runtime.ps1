param([string]$ArchivePath)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'desktop-runtime.ps1')
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$policy = Get-DesktopRuntimePolicy
$cache = Join-Path $repo 'target/desktop-runtime'
New-Item -ItemType Directory -Path $cache -Force | Out-Null
if (!$ArchivePath) {
    $ArchivePath = Join-Path $cache ([System.IO.Path]::GetFileName(([uri]$policy.archiveUrl).AbsolutePath))
    if (!(Test-Path -LiteralPath $ArchivePath -PathType Leaf)) {
        Invoke-WebRequest -Uri $policy.archiveUrl -OutFile $ArchivePath
    }
}
$archive = (Resolve-Path -LiteralPath $ArchivePath).Path
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $policy.archiveSha256) {
    throw 'Upstream runtime archive checksum mismatch.'
}
$directory = Join-Path $cache ([guid]::NewGuid().ToString('N'))
Expand-Archive -LiteralPath $archive -DestinationPath $directory
Assert-DesktopRuntime -Directory $directory -Policy $policy
Write-Output $directory
