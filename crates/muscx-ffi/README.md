# muscx-ffi

Experimental UniFFI API for the native clients. It has no stable ABI or source-compatibility promise yet. Always regenerate Kotlin/Swift bindings and rebuild the native library from the same source revision; older libraries are incompatible with the added track metadata records. Rebuild Android ARM64/x86_64 libraries before packaging the application. There is no independently supported iOS application in this repository.

Track records include core album-artist and contributor metadata. Both incoming Connect APIs share the 1 MiB input limit, parser and state-machine application. JSON event summaries remain a compatibility surface for existing callers; typed events are preferred for new consumers.

On Windows, `android-native/build-rust.ps1` builds the DLL, generates both languages without environment-dependent formatters, and builds/copies the matching Android libraries using the installed NDK. Install Rust targets `aarch64-linux-android` and `x86_64-linux-android` first. Do not edit generated files manually.

Run the Kotlin/JNA smoke against a built host library:

```powershell
./android-native/gradlew.bat -p crates/muscx-ffi/tests/kotlin run "-PnativeDir=C:/absolute/path/to/target/debug"
```

CI checks generated-binding freshness, executes host Kotlin consumers on Linux/macOS and a Swift consumer on macOS, and cross-compiles both Android ABIs with 16 KiB ELF alignment. The smoke consumers cover duplicate queues, preparation/commit, reconnect, errors and object lifetime. Host tests and cross-compilation do not certify Android/iOS device behavior. Mobile runtime/device acceptance remains required before a stable binding release.
