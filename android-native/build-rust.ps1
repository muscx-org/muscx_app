# Build matching native libraries and regenerate both Kotlin and Swift bindings.
param([string]$OutJni = "android-native/app/src/main/jniLibs", [string]$OutKt = "android-native/app/src/main/java")
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot '..')
function Invoke-CargoChecked {
    & cargo @args
    if ($LASTEXITCODE -ne 0) { throw "cargo failed with exit code $LASTEXITCODE" }
}
Invoke-CargoChecked build -p muscx-ffi --release --locked --offline
Invoke-CargoChecked run -p muscx-ffi --features cli --bin uniffi-bindgen --locked --offline -- generate --metadata-no-deps --no-format --language kotlin --out-dir $OutKt target/release/muscx_ffi.dll
Invoke-CargoChecked run -p muscx-ffi --features cli --bin uniffi-bindgen --locked --offline -- generate --metadata-no-deps --no-format --language swift --out-dir ios-native/Sources/MuscxFFI target/release/muscx_ffi.dll
$ndkRoot = $env:ANDROID_NDK_HOME
if (-not $ndkRoot) {
    $sdkRoot = $env:ANDROID_HOME
    if (-not $sdkRoot) { $sdkRoot = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
    $ndkRoot = (Get-ChildItem (Join-Path $sdkRoot 'ndk') -Directory | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1).FullName
}
if (-not $ndkRoot) { throw "Set ANDROID_NDK_HOME to an installed Android NDK" }
$toolchain = Join-Path $ndkRoot 'toolchains\llvm\prebuilt\windows-x86_64\bin'
$env:RUSTFLAGS = '-C link-arg=-Wl,-z,max-page-size=16384'
foreach ($entry in @(@('aarch64-linux-android','arm64-v8a','aarch64-linux-android26-clang.cmd'), @('x86_64-linux-android','x86_64','x86_64-linux-android26-clang.cmd'))) {
    $rustTarget, $abi, $compiler = $entry
    $linker = Join-Path $toolchain $compiler
    $targetEnv = $rustTarget.Replace('-','_')
    Set-Item -LiteralPath "Env:CARGO_TARGET_$($targetEnv.ToUpperInvariant())_LINKER" -Value $linker
    Set-Item -LiteralPath "Env:CC_$targetEnv" -Value $linker
    Set-Item -LiteralPath "Env:AR_$targetEnv" -Value (Join-Path $toolchain 'llvm-ar.exe')
    Invoke-CargoChecked build -p muscx-ffi --target $rustTarget --release --locked --offline
    $output = Join-Path $OutJni $abi
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    Copy-Item -LiteralPath "target/$rustTarget/release/libmuscx_ffi.so" -Destination (Join-Path $output 'libmuscx_ffi.so') -Force
}
