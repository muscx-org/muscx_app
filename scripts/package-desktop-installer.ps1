param(
    [Parameter(Mandatory=$true)][string]$Archive,
    [string]$CompilerPath,
    [string]$OutputDirectory = 'outputs/desktop-release'
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$archivePath = (Resolve-Path -LiteralPath $Archive).Path
& (Join-Path $PSScriptRoot 'verify-desktop-package.ps1') -Archive $archivePath -RequireRuntime | Out-Host
if (!$CompilerPath) { $CompilerPath = & (Join-Path $PSScriptRoot 'get-inno-setup.ps1') }
$compiler = (Resolve-Path -LiteralPath $CompilerPath).Path
$policy = Get-Content -LiteralPath (Join-Path $repo 'packaging/inno-setup.json') -Raw | ConvertFrom-Json
if ((Get-FileHash -LiteralPath $compiler -Algorithm SHA256).Hash -ne $policy.compilerSha256) {
    throw 'Installer compiler version differs from the pinned policy.'
}
$stage = Join-Path $repo ('target/inno-package/' + [guid]::NewGuid().ToString('N'))
Expand-Archive -LiteralPath $archivePath -DestinationPath $stage
$payload = @(Get-ChildItem -LiteralPath $stage -Directory)[0].FullName
$manifest = Get-Content -LiteralPath (Join-Path $payload 'manifest.json') -Raw | ConvertFrom-Json
$version = $manifest.version
if ($version -notmatch '^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { throw 'Unsupported installer version.' }
$output = if ([System.IO.Path]::IsPathRooted($OutputDirectory)) { $OutputDirectory } else { Join-Path $repo $OutputDirectory }
New-Item -ItemType Directory -Path $output -Force | Out-Null
$output = (Resolve-Path -LiteralPath $output).Path
& $compiler '/Qp' ("/DAppVersion=$version") ("/DPayloadDir=$payload") ("/DOutputDirectory=$output") ("/DProjectRoot=$repo") (Join-Path $repo 'packaging/muscx.iss') | Out-Host
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup compilation failed.' }
$setup = Join-Path $output ("muscx-$version-windows-x64-setup.exe")
if (!(Test-Path -LiteralPath $setup -PathType Leaf)) { throw 'Installer output is missing.' }
$hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash
"$hash  $(Split-Path -Leaf $setup)" | Set-Content -LiteralPath ($setup + '.sha256') -Encoding ascii
$receipt = [ordered]@{
    version=$version; platform='windows-x64'; scope='current-user';
    sourceCommit=$manifest.sourceCommit; sourceModified=$manifest.sourceModified;
    archiveSha256=(Get-FileHash -LiteralPath $archivePath -Algorithm SHA256).Hash;
    installerSha256=$hash; compilerVersion=$policy.version;
    compilerPolicySha256=(Get-FileHash -LiteralPath (Join-Path $repo 'packaging/inno-setup.json') -Algorithm SHA256).Hash
}
$receipt | ConvertTo-Json | Set-Content -LiteralPath ($setup + '.json') -Encoding utf8
Write-Output $setup
