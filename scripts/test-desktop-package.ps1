# Exercise release rejection paths against copies of a real packaged executable.
param([Parameter(Mandatory=$true)][string]$Archive)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$zip = (Resolve-Path -LiteralPath $Archive).Path
$verify = Join-Path $PSScriptRoot 'verify-desktop-package.ps1'
$fixture = Join-Path $repo ('target/package-tests/' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixture | Out-Null
$copy = Join-Path $fixture (Split-Path -Leaf $zip)
Copy-Item -LiteralPath $zip -Destination $copy
Copy-Item -LiteralPath ($zip + '.sha256') -Destination ($copy + '.sha256')
function Assert-Rejected([string]$Name, [scriptblock]$Action, [string]$ExpectedError) {
    $caught = $null
    try { & $Action | Out-Null } catch { $caught = $_.Exception.Message }
    if (!$caught -or !$caught.Contains($ExpectedError)) {
        throw "$Name failed: expected '$ExpectedError', got '$caught'."
    }
    Write-Output "$Name passed"
}
& $verify -Archive $copy
Assert-Rejected 'Wrong release tag' { & $verify -Archive $copy -ExpectedTag 'desktop-v9999.0.0' } 'Release tag does not match'
('0' * 64) + '  ' + (Split-Path -Leaf $copy) | Set-Content -LiteralPath ($copy + '.sha256')
Assert-Rejected 'Damaged archive checksum' { & $verify -Archive $copy } 'Archive checksum mismatch'

# A recomputed archive hash must not hide an executable changed after packaging.
$expanded = Join-Path $fixture 'expanded'
Expand-Archive -LiteralPath $copy -DestinationPath $expanded
$root = @(Get-ChildItem -LiteralPath $expanded -Directory)[0].FullName
$exe = Join-Path $root 'muscx_app.exe'
$stream = [System.IO.File]::Open($exe, [System.IO.FileMode]::Append)
try { $stream.WriteByte(0) } finally { $stream.Dispose() }
Compress-Archive -LiteralPath $root -DestinationPath $copy -Force
(Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash + '  ' + (Split-Path -Leaf $copy) |
    Set-Content -LiteralPath ($copy + '.sha256')
Assert-Rejected 'Changed executable with recomputed ZIP hash' { & $verify -Archive $copy } 'Executable checksum mismatch'

# Restore the original executable before checking runtime-specific rejection.
$original = Join-Path $fixture 'original'
Expand-Archive -LiteralPath $zip -DestinationPath $original
$originalRoot = @(Get-ChildItem -LiteralPath $original -Directory)[0].FullName
Copy-Item -LiteralPath (Join-Path $originalRoot 'muscx_app.exe') -Destination $exe
$manifest = Get-Content -LiteralPath (Join-Path $root 'manifest.json') -Raw | ConvertFrom-Json
if ($manifest.runtimeBundled) {
    $dll = Join-Path $root 'libmpv-2.dll'
    $stream = [System.IO.File]::Open($dll, [System.IO.FileMode]::Append)
    try { $stream.WriteByte(0) } finally { $stream.Dispose() }
    Compress-Archive -LiteralPath $root -DestinationPath $copy -Force
    (Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash + '  ' + (Split-Path -Leaf $copy) |
        Set-Content -LiteralPath ($copy + '.sha256')
    Assert-Rejected 'Changed runtime with recomputed ZIP hash' { & $verify -Archive $copy } 'Runtime checksum mismatch'
    Copy-Item -LiteralPath (Join-Path $originalRoot 'libmpv-2.dll') -Destination $dll
    Remove-Item -LiteralPath (Join-Path $root 'licenses/libmpv/LICENSE.GPL')
    Compress-Archive -LiteralPath $root -DestinationPath $copy -Force
    (Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash + '  ' + (Split-Path -Leaf $copy) |
        Set-Content -LiteralPath ($copy + '.sha256')
    Assert-Rejected 'Missing upstream license' { & $verify -Archive $copy } 'Required runtime file missing'
} else {
    Assert-Rejected 'Audio-less package rejected when runtime is required' { & $verify -Archive $zip -RequireRuntime } 'required bundled runtime'
}
