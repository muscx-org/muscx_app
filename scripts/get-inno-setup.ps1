param([string]$InstallerPath)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$policy = Get-Content -LiteralPath (Join-Path $repo 'packaging/inno-setup.json') -Raw | ConvertFrom-Json
$directory = Join-Path $repo ('target/installer-tools/inno-' + $policy.version)
New-Item -ItemType Directory -Path $directory -Force | Out-Null
if (!$InstallerPath) {
    $InstallerPath = Join-Path $directory 'compiler-setup.exe'
    if (!(Test-Path -LiteralPath $InstallerPath -PathType Leaf)) {
        Invoke-WebRequest -Uri $policy.url -OutFile $InstallerPath
    }
}
$installer = (Resolve-Path -LiteralPath $InstallerPath).Path
if ((Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash -ne $policy.sha256) {
    throw 'Inno Setup compiler archive checksum mismatch.'
}
$compiler = Join-Path $directory 'ISCC.exe'
if (!(Test-Path -LiteralPath $compiler -PathType Leaf)) {
    $process = Start-Process -FilePath $installer -ArgumentList @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', '/CURRENTUSER',
        '/PORTABLE=1', '/NOICONS', '/TASKS=""', ('/DIR="' + $directory + '"')
    ) -Wait -PassThru -WindowStyle Hidden
    if ($process.ExitCode -ne 0) { throw "Inno Setup compiler extraction failed: $($process.ExitCode)" }
}
if (!(Test-Path -LiteralPath $compiler -PathType Leaf) -or
    (Get-FileHash -LiteralPath $compiler -Algorithm SHA256).Hash -ne $policy.compilerSha256) {
    throw 'The expected Inno Setup compiler is unavailable.'
}
Write-Output $compiler
