# Shared validation for the pinned upstream runtime and its installed payload.
function Get-DesktopRuntimePolicy {
    $repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
    $policy = Get-Content -LiteralPath (Join-Path $repo 'packaging/desktop-runtime.json') -Raw | ConvertFrom-Json
    if ($policy.schemaVersion -ne 1 -or $policy.platform -cne 'windows-x64' -or
        $policy.archiveSha256 -notmatch '^[a-f0-9]{64}$' -or !$policy.files.Count) {
        throw 'Invalid desktop runtime policy.'
    }
    foreach ($file in $policy.files) {
        foreach ($path in @($file.source, $file.path)) {
            if (!$path -or [System.IO.Path]::IsPathRooted($path) -or $path -match '(^|[\\/])\.\.([\\/]|$)') {
                throw 'Runtime policy contains an unsafe file path.'
            }
        }
        if ($file.sha256 -notmatch '^[a-f0-9]{64}$') { throw 'Invalid runtime payload checksum.' }
    }
    return $policy
}

function Assert-DesktopRuntime {
    param([string]$Directory, $Policy, [switch]$Packaged)
    foreach ($file in $Policy.files) {
        $relative = if ($Packaged) { $file.path } else { $file.source }
        $path = Join-Path $Directory $relative
        if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Required runtime file missing: $relative" }
        if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $file.sha256) {
            throw "Runtime checksum mismatch: $relative"
        }
    }
    $stream = [System.IO.File]::OpenRead((Join-Path $Directory 'libmpv-2.dll'))
    $reader = [System.IO.BinaryReader]::new($stream)
    try {
        if ($stream.Length -lt 256 -or $reader.ReadUInt16() -ne 0x5a4d) { throw 'Runtime is not a Windows PE image.' }
        $stream.Position = 60
        $header = $reader.ReadInt32()
        if ($header -lt 64 -or $header + 24 -gt $stream.Length) { throw 'Invalid runtime PE header.' }
        $stream.Position = $header
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
            throw 'Expected a Windows x64 audio runtime.'
        }
        $stream.Position = $header + 22
        if (($reader.ReadUInt16() -band 0x2000) -eq 0) { throw 'Audio runtime is not a DLL.' }
    } finally { $reader.Dispose() }
}
