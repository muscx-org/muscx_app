param(
    [switch]$SkipBuild,
    [string]$Executable,
    [string]$OutputDirectory = 'outputs/desktop-release',
    [string]$RuntimeDirectory,
    [switch]$WithoutRuntime
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'desktop-runtime.ps1')
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
Push-Location -LiteralPath $repo
try {
    if ($WithoutRuntime -and $RuntimeDirectory) { throw 'Choose RuntimeDirectory or WithoutRuntime, not both.' }
    $runtime = $null
    if (!$WithoutRuntime) {
        $policy = Get-DesktopRuntimePolicy
        if (!$RuntimeDirectory) { $RuntimeDirectory = & (Join-Path $PSScriptRoot 'get-desktop-runtime.ps1') }
        $RuntimeDirectory = (Resolve-Path -LiteralPath $RuntimeDirectory).Path
        Assert-DesktopRuntime -Directory $RuntimeDirectory -Policy $policy
        $runtime = [ordered]@{
            name=$policy.name; version=$policy.version; license=$policy.license;
            archiveUrl=$policy.archiveUrl; archiveSha256=$policy.archiveSha256;
            policySha256=(Get-FileHash -LiteralPath (Join-Path $repo 'packaging/desktop-runtime.json') -Algorithm SHA256).Hash
        }
    }
    if (!$SkipBuild) {
        & cargo build --release -p muscx_app --locked
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed; no package was created.' }
    }
    if (!$Executable) { $Executable = Join-Path $repo 'target\release\muscx_app.exe' }
    $exe = (Resolve-Path -LiteralPath $Executable).Path
    $image = [System.IO.File]::ReadAllBytes($exe)
    if ($image.Length -lt 256) { throw 'Executable is not a Windows PE image.' }
    $header = [BitConverter]::ToInt32($image,60)
    if ($header -lt 0 -or $header+94 -gt $image.Length -or [BitConverter]::ToUInt32($image,$header) -ne 0x4550 -or [BitConverter]::ToUInt16($image,$header+4) -ne 0x8664 -or [BitConverter]::ToUInt16($image,$header+24+68) -ne 2) { throw 'Expected an x64 Windows GUI executable.' }
    $version = (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
    if (!$version) { throw 'Executable has no product version resource.' }
    $packageName = 'muscx-' + $version + '-windows-x64'
    $output = if ([System.IO.Path]::IsPathRooted($OutputDirectory)) { $OutputDirectory } else { Join-Path $repo $OutputDirectory }
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    $output = (Resolve-Path -LiteralPath $output).Path
    $stage = Join-Path $repo ('target\desktop-package\' + [guid]::NewGuid().ToString('N') + '\' + $packageName)
    New-Item -ItemType Directory -Path $stage | Out-Null
    Copy-Item -LiteralPath $exe -Destination (Join-Path $stage 'muscx_app.exe')
    foreach ($file in @('LICENSE','THIRD_PARTY_NOTICES.md','docs\DESKTOP_RELEASE.md','scripts\setup-desktop-audio.ps1')) {
        Copy-Item -LiteralPath (Join-Path $repo $file) -Destination $stage
    }
    Copy-Item -LiteralPath (Join-Path $repo 'licenses') -Destination $stage -Recurse
    Copy-Item -LiteralPath (Join-Path $repo 'crates\muscx-desktop\assets\fonts') -Destination (Join-Path $stage 'font-notices') -Recurse
    if ($runtime) {
        foreach ($file in $policy.files) {
            $destination = Join-Path $stage $file.path
            New-Item -ItemType Directory -Path (Split-Path -Parent $destination) -Force | Out-Null
            Copy-Item -LiteralPath (Join-Path $RuntimeDirectory $file.source) -Destination $destination
        }
        Copy-Item -LiteralPath (Join-Path $repo 'packaging/desktop-runtime.json') -Destination (Join-Path $stage 'licenses/libmpv/runtime.json')
        Copy-Item -LiteralPath (Join-Path $repo 'docs/DESKTOP_AUDIO_RUNTIME.md') -Destination (Join-Path $stage 'licenses/libmpv/README.md')
        Copy-Item -LiteralPath (Join-Path $repo 'packaging/libmpv-COPYING.GPLv3') -Destination (Join-Path $stage 'licenses/libmpv/COPYING.GPLv3')
        Assert-DesktopRuntime -Directory $stage -Policy $policy -Packaged
    }
    $metadata = (& cargo metadata --format-version 1 --locked --offline | ConvertFrom-Json)
    if ($LASTEXITCODE -ne 0) { throw 'Dependency inventory failed.' }
    @($metadata.packages | Select-Object name,version,license,source,repository) | ConvertTo-Json -Depth 4 | Out-File -LiteralPath (Join-Path $stage 'dependency-metadata.json') -Encoding utf8
    if (($metadata.packages | Where-Object name -eq 'muscx_app').version -ne $version) { throw 'Cargo version and executable resource version differ.' }
    $manifest = [ordered]@{ product='muscx'; version=$version; platform='windows-x64'; runtimeBundled=$false; rust='1.99.1'; rustc=(& rustc --version --verbose); lockSha256=(Get-FileHash -LiteralPath Cargo.lock -Algorithm SHA256).Hash; exeSha256=(Get-FileHash -LiteralPath (Join-Path $stage 'muscx_app.exe') -Algorithm SHA256).Hash; sourceCommit=(& git rev-parse HEAD); sourceModified=([bool](& git status --porcelain)); }
    $manifest.runtimeBundled = [bool]$runtime
    $manifest.runtime = $runtime
    $manifest | ConvertTo-Json -Depth 6 | Out-File -LiteralPath (Join-Path $stage 'manifest.json') -Encoding utf8
    $zip = Join-Path $output ($packageName + '.zip')
    Compress-Archive -LiteralPath $stage -DestinationPath $zip -Force
    (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash + '  ' + (Split-Path -Leaf $zip) | Out-File -LiteralPath ($zip + '.sha256') -Encoding ascii
    Write-Output $zip
} finally { Pop-Location }
