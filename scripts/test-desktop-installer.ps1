param(
    [Parameter(Mandatory=$true)][string]$Installer,
    [Parameter(Mandatory=$true)][string]$Archive
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$setup = (Resolve-Path -LiteralPath $Installer).Path
$zip = (Resolve-Path -LiteralPath $Archive).Path
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{E27504CB-7386-46AC-BF92-8C75161941FD}_is1'
if (Test-Path -LiteralPath $key) { throw 'Muscx is already installed for this user. Run this test on a clean CI account.' }
$root = Join-Path $repo ('target/inno-smoke/' + [guid]::NewGuid().ToString('N'))
$installDir = Join-Path $root 'installed'
$group = 'Muscx installer test ' + [guid]::NewGuid().ToString('N')
New-Item -ItemType Directory -Path $root -Force | Out-Null
Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $root 'payload')
$payload = @(Get-ChildItem -LiteralPath (Join-Path $root 'payload') -Directory)[0].FullName
$uninstaller = Join-Path $installDir 'unins000.exe'
try {
    foreach ($pass in @('install', 'upgrade')) {
        $process = Start-Process -FilePath $setup -ArgumentList @(
            '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', '/TASKS=""',
            ('/DIR="' + $installDir + '"'), ('/GROUP="' + $group + '"'),
            ('/LOG="' + (Join-Path $root ($pass + '.log')) + '"')
        ) -Wait -PassThru -WindowStyle Hidden
        if ($process.ExitCode -ne 0) { throw "Installer $pass failed: $($process.ExitCode)" }
        foreach ($file in Get-ChildItem -LiteralPath $payload -Recurse -File) {
            $relative = [System.IO.Path]::GetRelativePath($payload, $file.FullName)
            $installed = Join-Path $installDir $relative
            if (!(Test-Path -LiteralPath $installed -PathType Leaf) -or
                (Get-FileHash -LiteralPath $installed -Algorithm SHA256).Hash -ne
                (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash) {
                throw "Installed payload differs: $relative"
            }
        }
        if (!(Test-Path -LiteralPath $key)) { throw 'Per-user uninstall registration is missing.' }
        $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) ($group + '\Muscx.lnk')
        if (!(Test-Path -LiteralPath $shortcut)) { throw 'Start menu shortcut is missing.' }
        if ($pass -eq 'install') {
            'Synthetic user-owned file; retain on uninstall.' | Set-Content -LiteralPath (Join-Path $installDir 'user-file.txt')
        }
        Write-Output "Verified installer $pass and exact payload hashes."
    }
} finally {
    if (Test-Path -LiteralPath $uninstaller) {
        $process = Start-Process -FilePath $uninstaller -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',('/LOG="' + (Join-Path $root 'uninstall.log') + '"')) -Wait -PassThru -WindowStyle Hidden
        if ($process.ExitCode -ne 0) { throw "Installer uninstall failed: $($process.ExitCode)" }
    }
}
if ((Test-Path -LiteralPath (Join-Path $installDir 'muscx_app.exe')) -or
    (Test-Path -LiteralPath (Join-Path $installDir 'libmpv-2.dll')) -or
    (Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $shortcut)) { throw 'Uninstall left application files or registration.' }
if (!(Test-Path -LiteralPath (Join-Path $installDir 'user-file.txt'))) { throw 'Uninstall removed a user-owned file.' }
Write-Output 'Verified uninstall and preservation of a user-owned file.'
