# Extract cached LGPL audio-only libmpv.so (arm64-v8a + x86_64) and compile libmuscx_mpv.so JNI wrapper.
param(
    [string]$Version = "v1.1.9-rnmedia.8",
    [string]$OutJni = "android-native/app/src/main/jniLibs"
)
$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$JniRoot = Join-Path $RepoRoot $OutJni
$CppDir = Join-Path $RepoRoot "android-native/app/src/main/cpp"
$IncludeDir = Join-Path $CppDir "include"

$ExpectedSha = @{
    "arm64-v8a" = "364bd7fb1646e3707254b54faeb0439e5da40753f1b0c3eb05181fc1e99443df"
    "x86_64"    = "ee12a9d7dc16e844b164fda440d92e53a42eb60ca49f86fcb559876c1c0b716c"
}

$CacheDir = Join-Path $env:USERPROFILE ".gradle\caches\rn-media\libmpv-android-audio\$Version"
if (-not (Test-Path $CacheDir)) {
    throw "Cached libmpv jars not found at $CacheDir"
}

$NdkRoot = $env:ANDROID_NDK_HOME
if (-not $NdkRoot) {
    $SdkRoot = $env:ANDROID_HOME
    if (-not $SdkRoot) { $SdkRoot = Join-Path $env:LOCALAPPDATA "Android\Sdk" }
    $NdkRoot = (Get-ChildItem (Join-Path $SdkRoot "ndk") -Directory | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1).FullName
}
if (-not $NdkRoot) { throw "Set ANDROID_NDK_HOME to an installed Android NDK" }
$Toolchain = Join-Path $NdkRoot "toolchains\llvm\prebuilt\windows-x86_64\bin"

Add-Type -AssemblyName System.IO.Compression.FileSystem
foreach ($entry in @(
    @("arm64-v8a", "aarch64-linux-android26-clang.cmd"),
    @("x86_64",    "x86_64-linux-android26-clang.cmd")
)) {
    $abi, $compiler = $entry
    $jar = Join-Path $CacheDir "default-$abi.jar"
    if (-not (Test-Path $jar)) { throw "Missing $jar" }
    $actual = (Get-FileHash -Path $jar -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $ExpectedSha[$abi]) {
        throw "SHA-256 mismatch for ${jar}: expected $($ExpectedSha[$abi]), got $actual"
    }

    $abiDir = Join-Path $JniRoot $abi
    New-Item -ItemType Directory -Path $abiDir -Force | Out-Null
    $soPath = Join-Path $abiDir "libmpv.so"
    $zip = [System.IO.Compression.ZipFile]::OpenRead($jar)
    try {
        $zipEntry = $zip.GetEntry("lib/$abi/libmpv.so")
        if (-not $zipEntry) { throw "lib/$abi/libmpv.so missing in $jar" }
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($zipEntry, $soPath, $true)
    } finally {
        $zip.Dispose()
    }

    $clang = Join-Path $Toolchain $compiler
    $outSo = Join-Path $abiDir "libmuscx_mpv.so"
    $srcC = Join-Path $CppDir "muscx_mpv_jni.c"
    & $clang -shared -fPIC -O2 -Wall -Wextra `
        "-I$IncludeDir" `
        $srcC `
        "-L$abiDir" -lmpv -llog -lm `
        "-Wl,-z,max-page-size=16384" `
        "-Wl,-rpath,\`$ORIGIN" `
        "-Wl,-soname,libmuscx_mpv.so" `
        -o $outSo
    if ($LASTEXITCODE -ne 0) {
        throw "clang failed for $abi with exit code $LASTEXITCODE"
    }
    Write-Host "Built $outSo ($( (Get-Item $outSo).Length ) bytes) + extracted libmpv.so ($( (Get-Item $soPath).Length ) bytes)"
}
