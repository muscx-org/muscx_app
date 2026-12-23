# muscx Android

A native Kotlin/Compose app using `muscx-core` through UniFFI. Its UI follows the existing `muscx_android` app: Nunito headings, Lato labels/body text, black surfaces, warm neutral text, cover-art gradients, collection lists, floating pill navigation and a compact player. Home, Search, Library, album/artist/playlist details, Now Playing, Queue, Lyrics, Settings and connection screens use shared Compose components.

Audio runs through Media3 ExoPlayer in `MuscxPlaybackService`; the foreground media session supplies system playback controls, audio focus and headphone-disconnect handling. Position is read from the player. Incoming handoffs load and seek while paused, then start after the relay commits ownership.

Open the Android app to accept an autoplay handoff. A background target rejects preparation explicitly rather than acknowledging playback it may be unable to start under Android foreground-service restrictions. Existing playback continues in the service when the UI goes into the background.

## Build

Use a JDK supported by the installed Android Gradle plugin (Android Studio's bundled `jbr` works here), Android SDK 37, an Android NDK, and Rust targets `aarch64-linux-android` / `x86_64-linux-android`.

From the workspace root:

```powershell
rustup target add aarch64-linux-android x86_64-linux-android
.\android-native\build-rust.ps1
$env:JAVA_HOME = 'C:\Program Files\Android\Android Studio\jbr'
Set-Location android-native
.\gradlew.bat :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest
```

The Rust script detects an installed NDK or uses `ANDROID_NDK_HOME`, checks native command failures, builds both Android ABIs with 16 KiB ELF segment alignment, and regenerates Kotlin and Swift bindings from the matching host library. It does not require `cargo-ndk`. Initial Cargo dependency installation requires network access; later builds use the lockfile offline.

Debug APK: `app/build/outputs/apk/debug/app-debug.apk`. Its application ID is `com.muscx.player.native` and label is **muscx Native**, allowing side-by-side comparison with the existing apps. This is a debug-signed testing build, not a production release.

## Emulator checks

Install the debug APK and test APK, or use:

```powershell
.\gradlew.bat :app:connectedDebugAndroidTest
```

The instrumentation suite checks that regenerated bindings load and that the real audio service can prepare paused, seek and advance playback using a generated silent WAV. JVM tests check stale account work. Run `:app:lintDebug` for Android lint.

For synthetic UI and handoff checks, run from the workspace root:

```powershell
python scripts/dev/mock-subsonic.py
```

In another terminal:

```powershell
adb reverse tcp:18080 tcp:18080
adb reverse tcp:8787 tcp:8787
cargo run -p muscx-relay --locked
```

Connect the debug app to `http://127.0.0.1:18080` with a test name/username/password. The fixture serves catalog metadata, bundled art, lyrics, queue endpoints and silent audio locally. Pair the app using `ws://127.0.0.1:8787/ws?room=review` and the same room on another client.

With the app visible and connected, this opt-in test transfers a queue containing duplicate tracks, seeks its second occurrence, waits for real player readiness and committed playback, then pauses and checks the reported index/position:

```powershell
$env:MUSCX_EMULATOR_RELAY_URL = 'ws://127.0.0.1:8787/ws?room=review'
cargo test -p muscx-relay --locked --offline android_emulator_prepares_duplicate_queue_seeks_and_confirms_real_playback -- --ignored --test-threads=1
```

To check the foreground-service guard, put the app in the background, set `MUSCX_EMULATOR_EXPECT_REJECTION=1`, and run the same test. Remove that environment variable before a normal handoff check.

Saved sign-in is encrypted using Android Keystore. Switching accounts cancels outstanding work, clears server-scoped caches/playback and disconnects the previous relay session. Use the same music server/account on devices sharing a relay room. Failed handoffs remain paused; press Play to retry locally.

Downloads, AudioMuse-AI integration and an iOS application are not implemented. The Home mix action shuffles music from the connected library. Core library loading remains capped at 500 albums and song search at 100 results per request.
