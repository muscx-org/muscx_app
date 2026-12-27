param(
    [Parameter(Mandatory=$true)][string]$Archive,
    [string]$ExpectedTag,
    [switch]$RequireRuntime
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'desktop-runtime.ps1')
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$zip = (Resolve-Path -LiteralPath $Archive).Path
$checksum = (Get-Content -LiteralPath ($zip + '.sha256') -Raw).Trim()
$parts = $checksum -split '\s+'
if ($parts.Count -ne 2 -or $parts[0] -notmatch '^[a-fA-F0-9]{64}$' -or
    $parts[1] -cne (Split-Path -Leaf $zip) -or
    (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $parts[0]) {
    throw 'Archive checksum mismatch or invalid checksum file.'
}
Push-Location -LiteralPath $repo
try {
    $metadata = & cargo metadata --no-deps --locked --offline --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $version = ($metadata.packages | Where-Object name -eq 'muscx_app').version
    if (!$version -or ($ExpectedTag -and $ExpectedTag -cne 'alpha' -and $ExpectedTag -cne "desktop-v$version")) {
        throw 'Release tag does not match the desktop Cargo version.'
    }
    $packageName = "muscx-$version-windows-x64"
    if ((Split-Path -Leaf $zip) -cne "$packageName.zip") { throw 'Unexpected package filename.' }
    $stage = Join-Path $repo ('target/package-verification/' + [guid]::NewGuid().ToString('N'))
    Expand-Archive -LiteralPath $zip -DestinationPath $stage
    $root = Join-Path $stage $packageName
    foreach ($file in @('muscx_app.exe', 'manifest.json', 'dependency-metadata.json', 'LICENSE',
        'THIRD_PARTY_NOTICES.md', 'DESKTOP_RELEASE.md', 'setup-desktop-audio.ps1',
        'font-notices/nunito-OFL.txt', 'licenses/GPUI-APACHE-2.0.txt')) {
        if (!(Test-Path -LiteralPath (Join-Path $root $file) -PathType Leaf)) {
            throw "Required package file missing: $file"
        }
    }
    $manifest = Get-Content -LiteralPath (Join-Path $root 'manifest.json') -Raw | ConvertFrom-Json
    $exe = Join-Path $root 'muscx_app.exe'
    $commit = & git rev-parse HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Cannot determine source commit.' }
    if ($manifest.version -cne $version -or (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -cne $version) {
        throw 'Package, Cargo and Windows resource versions differ.'
    }
    if ($manifest.sourceCommit -cne $commit -or
        $manifest.lockSha256 -ne (Get-FileHash -LiteralPath Cargo.lock -Algorithm SHA256).Hash) {
        throw 'Package source or lockfile differs from the checked revision.'
    }
    if ($ExpectedTag -and $manifest.sourceModified -ne $false) { throw 'Release source must be clean.' }
    if ($manifest.platform -cne 'windows-x64' -or $manifest.runtimeBundled -isnot [bool]) { throw 'Unexpected platform or runtime manifest.' }
    if ($manifest.exeSha256 -ne (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash) {
        throw 'Executable checksum mismatch.'
    }
    if ($manifest.runtimeBundled) {
        $policy = Get-DesktopRuntimePolicy
        $policyHash = (Get-FileHash -LiteralPath (Join-Path $repo 'packaging/desktop-runtime.json') -Algorithm SHA256).Hash
        $installedPolicy = Join-Path $root 'licenses/libmpv/runtime.json'
        if (!(Test-Path -LiteralPath $installedPolicy -PathType Leaf) -or
            (Get-FileHash -LiteralPath $installedPolicy -Algorithm SHA256).Hash -ne $policyHash -or
            $manifest.runtime.policySha256 -ne $policyHash -or
            $manifest.runtime.archiveSha256 -ne $policy.archiveSha256 -or
            $manifest.runtime.archiveUrl -cne $policy.archiveUrl -or
            $manifest.runtime.version -cne $policy.version -or
            $manifest.runtime.license -cne $policy.license) { throw 'Runtime policy differs from the checked revision.' }
        if (!(Test-Path -LiteralPath (Join-Path $root 'licenses/libmpv/README.md') -PathType Leaf)) {
            throw 'Required runtime provenance notice missing.'
        }
        if (!(Test-Path -LiteralPath (Join-Path $root 'licenses/libmpv/COPYING.GPLv3') -PathType Leaf)) {
            throw 'Required runtime GPLv3 license missing.'
        }
        Assert-DesktopRuntime -Directory $root -Policy $policy -Packaged
    } elseif ($RequireRuntime -or $manifest.runtime -or (Test-Path -LiteralPath (Join-Path $root 'libmpv-2.dll'))) {
        throw 'Package is missing the required bundled runtime or has undeclared runtime files.'
    }
    $inventory = @(Get-Content -LiteralPath (Join-Path $root 'dependency-metadata.json') -Raw | ConvertFrom-Json)
    if (!($inventory | Where-Object { $_.name -eq 'muscx_app' -and $_.version -eq $version })) {
        throw 'Desktop dependency inventory is incomplete.'
    }
    Write-Output "Verified $packageName.zip (source $commit)."
} finally { Pop-Location }
