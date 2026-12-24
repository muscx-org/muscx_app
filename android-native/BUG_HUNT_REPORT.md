**Native Android bug hunt — 23 December 2026 UTC**

Reviewed `android-native` and its shared Rust/UniFFI call paths in the current working tree (HEAD `18b0fec`, with existing uncommitted changes). The separate React Native `muscx_android` project was not the target. No production source was edited during this review. Reproductions used synthetic credentials, small synthetic responses, isolated fixture directories and the connected x86_64 API 37 emulator. These are engineering priorities, not CVSS scores or claims of bounty eligibility.

Five distinct bugs were reproduced using six characterization checks. One additional playback bug is confirmed by source inspection. Two existing validation problems are recorded below separately.

| Priority | Finding | Evidence |
| --- | --- | --- |
| P1 | Duplicate songs break the mpv queue | Reproduced |
| P2 | Native HTTP sends credentials despite the release cleartext policy | Reproduced with the release network XML |
| P2 | Downloads can cross the sign-out/account boundary | Reproduced through `signOut()` and subsequent media selection |
| P2 | Clear all downloads continues the queued batch | Reproduced through `clearAllDownloads()` |
| P3 | Failed downloads retain uncounted temporary audio | Reproduced |
| P2 | Audio focus denial does not prevent mpv autoplay | Source-confirmed; denial was not forced on hardware |

**1. P1 — Duplicate songs break the mpv queue**

Location: `app/src/main/java/com/muscx/player/MpvPlayer.kt:318`, with track IDs assigned in `MuscxViewModel.kt:1954`.

`getState()` uses `item.mediaId` as the `MediaItemData` UID. The ViewModel uses the song ID for `mediaId`, so two occurrences of the same song have the same UID. Media3 throws `IllegalArgumentException: Duplicate MediaItemData UID in playlist`. The production service uses this adapter whenever libmpv initializes, and the caller does not handle this exception as a normal playback failure. A playlist containing a repeated song, restoring such a queue, or adding an already queued song can therefore break playback/the service.

Reproduction: create the actual `MpvPlayer`, verify its native engine initialized, and call `setMediaItems(listOf(song, song))`. The audit caught the exact exception. This was already documented in `STABLE_RELEASE_REVIEW.md`; it remains unfixed in the reviewed working tree. Media3 explicitly requires a unique UID for every playlist item. [Media3 playlist contract](https://developer.android.com/reference/androidx/media3/common/SimpleBasePlayer.State.Builder#setPlaylist(java.util.List%3Candroidx.media3.common.SimpleBasePlayer.MediaItemData%3E))

Fix: store a stable identity for each queue occurrence separately from the song ID. Preserve those identities when updating artwork or inserting/removing other entries. Exercise duplicate entries through both the service and handoff path after fixing it.

**2. P2 — Native HTTP sends credentials despite the release cleartext policy**

Locations: `app/src/main/res/xml/network_security_config.xml:4`; `crates/muscx-core/src/server.rs:82`, `:118`, `:178`, `:188`; Android caller `MuscxViewModel.kt:417`.

The release XML denies cleartext, but the shared Rust client accepts `http://` and sends requests through reqwest without consulting Android's network policy. Credentials are in the request query. A user who enters or restores an HTTP server URL can therefore send an API key, or password-session authentication material, over an unencrypted connection despite the release configuration. This requires an HTTP configuration; the test did not demonstrate an HTTPS downgrade or invalid-certificate acceptance.

Reproduction: a separate `audit` build type inherits the release resources, uses a separate application ID and debug signing, and disables shrinking to allow instrumentation. On the emulator's own non-loopback address, `NetworkSecurityPolicy.isCleartextTrafficPermitted(host)` returned false. An OkHttp control request failed with a cleartext-policy error. The actual UniFFI `MuscxClient.ping()` succeeded and the local fixture received `apiKey=synthetic-audit-key` in an HTTP request. Only the synthetic key was used. The non-loopback address matters because API 37 exempts localhost by default. [Android network configuration and localhost rules](https://developer.android.com/privacy-and-security/security-config#localhost-configuration)

Fix: enforce the intended Android transport policy before native requests, including saved-session restoration. Require HTTPS in production, or pass an explicit platform policy into the native client if approved HTTP exceptions are a product requirement. XML alone does not establish enforcement by third-party networking code. [Android cleartext flag contract](https://developer.android.com/reference/android/content/pm/ApplicationInfo#FLAG_USES_CLEARTEXT_TRAFFIC)

**3. P2 — Downloads can cross the sign-out/account boundary**

Locations: `MuscxViewModel.kt:587`–`:606`, `:1500`–`:1524`, `:1945`–`:1951`; `DownloadStore.kt:32`–`:45`, `:101`–`:118`.

`resetAccountState()` cancels the coroutine scope and clears the download directory, but does not cancel `activeDownloadCalls` or invalidate a store commit. The synchronous OkHttp request continues running inside `requests.io`. The account-generation check happens after that blocking block returns, after `DownloadStore.download()` has already renamed the file and written its index. Cancellation prevents the coroutine's later UI update, not its disk side effects.

Downloaded filenames are based only on track ID, and `mediaItem()` prefers an existing local file before checking the new client's stream URL. A late response from account A can therefore repopulate storage after sign-out. Account B can select A's audio when their IDs overlap. This is a same-install account isolation defect, not an arbitrary other-app file read.

Reproduction: delay a synthetic download response, invoke the real `vm.signOut()`, verify the file was cleared, then release the response. The old audio and index return. Inject a synthetic second account and build its media item for the same track ID: the selected URI is the old local file. A separate component test reproduced the reset/clear/commit ordering as well.

Fix: cancel and drain account download workers before clearing; check an immutable account/download generation at the disk commit under the same synchronization as clear; and namespace downloaded files/indexes by server/account. Account namespaces alone also need a commit guard to prevent signed-out content from reappearing in the old namespace.

**4. P2 — Clear all downloads continues the queued batch**

Locations: `MuscxViewModel.kt:1488`–`:1546`, `:1611`–`:1619`.

`clearAllDownloads()` cancels the current HTTP calls and empties UI state, but the coroutine iterating its captured `pending` list remains active. The cancelled call returns a failure and the loop starts the next track. The success message says all downloads were cleared while subsequent files can be downloaded again, consuming network and storage.

Reproduction: queue two synthetic songs; block the first response; invoke `clearAllDownloads()`; observe the server receive the second song request after clearing; permit its response and verify the second audio file exists.

Fix: retain a cancellable job/generation for the complete download queue. Invalidate the batch and pending entries before cancelling calls and clearing files. Reject late callbacks and commits from that generation.

**5. P3 — Failed downloads retain uncounted temporary audio**

Locations: `DownloadStore.kt:66`–`:101`, `:48`–`:51`.

An I/O exception exits `runCatching` without deleting the `.audio.tmp` file. The explicit cancellation branches do not cover exceptions from `Call.cancel()`, truncated responses, read failures or write failures. `totalBytes()` counts only completed `.audio` files, while `listTracks()` also excludes temporary files. Failed downloads of different songs can accumulate substantial hidden storage until a full clear.

Reproduction: advertise a 100,000-byte body, send 4,096 bytes and close the connection. `download()` fails, a 4,096-byte `.audio.tmp` remains, and both the downloaded list and byte counter report zero.

Fix: use a `finally` cleanup for every unsuccessful temporary file, and remove abandoned temporary files during store initialization. Distinguish bytes retained from bytes downloaded when reporting storage usage.

**6. P2 — Audio focus denial does not prevent mpv autoplay**

Locations: `MpvPlayer.kt:472`–`:483`, `:568`–`:583`, `:668`–`:672`.

`requestAudioFocus()` records whether focus was granted but returns no decision. Both autoplay paths proceed to unpause/load the native player even when the result is `AUDIOFOCUS_REQUEST_FAILED`. This is especially relevant to API 35+ foreground restrictions and devices/apps holding focus. Android requires checking the grant before starting. The finding was also present in the earlier release review. [Android audio focus guidance](https://developer.android.com/media/optimize/audio-focus)

Fix: make focus acquisition return a result and gate both initial autoplay and resume. Represent denied/delayed focus in the Media3 state and start only after a grant. This review did not force focus denial on a physical device or claim audible interference there.

**Validation results and existing gaps**

| Check | Result |
| --- | --- |
| Existing JVM tests, `:app:testDebugUnitTest` | 2 passed |
| Debug app and audit test APK compilation | Passed |
| Five `AuditRegressionTest` checks | All reproduced their expected defects; two checks cover the account-boundary finding |
| Release-policy `TransportPolicyAuditTest` | Reproduced the native HTTP policy failure |
| `:app:lintDebug` | Failed: 1 error, 26 warnings |
| Existing `NativePlaybackTest` suite | 2 passed, 1 failed |

The lint error is `UnsafeOptInUsageError` at `MuscxPlaybackService.kt:25`: the `mpvPlayerRef: MpvPlayer?` declaration lacks the required Media3 opt-in. This is a check failure, not evidence of a runtime exploit. Scope the annotation correctly rather than disabling lint globally.

The existing playback test failed with `Decoder did not prepare the WAV`. The mpv logs show that it treats the test's `data:audio/wav;base64,...` URI as a filesystem name. This is a test/engine compatibility gap; it does not prove normal HTTP or downloaded-file playback is broken. The invalid-audio test also uses a data URI, so its success does not establish that the decoder inspected malformed audio. Serve the WAV locally or use an app-private file, and assert which engine is being tested.

Gradle's `connectedDebugAndroidTest` could not run offline because `android-test-plugin-host-additional-test-output:32.2.1` is absent from the local cache. APKs were built offline, installed with adb and run directly using AndroidJUnitRunner. Results were read from instrumentation output, because adb's process exit code alone does not indicate JUnit success.

**Reproduction artifacts**

The ignored `outputs/native-android-audit/` directory contains the test sources, Gradle initialization scripts, instrumentation transcripts, engine logs and source hashes. The scripts add tests/build types for that Gradle invocation only; the app's Gradle files and production source were left unchanged. Tests use a `ContextWrapper` to isolate their local files and preferences from the normal download/queue stores. Characterization assertions intentionally pass when the bug is present; invert them when moving a fix into the normal test suite.

Build/run the five debug characterization checks from `android-native` with the installed compatible JDK selected:

```powershell
.\gradlew.bat --offline -I ..\outputs\native-android-audit\audit.init.gradle :app:assembleDebug :app:assembleDebugAndroidTest
adb -s emulator-5554 install -r app\build\outputs\apk\debug\app-x86_64-debug.apk
adb -s emulator-5554 install -r app\build\outputs\apk\androidTest\debug\app-debug-androidTest.apk
adb -s emulator-5554 shell am instrument -w -r -e class com.muscx.player.AuditRegressionTest com.muscx.player.native.test/androidx.test.runner.AndroidJUnitRunner
```

Build/run the separate release-policy test:

```powershell
.\gradlew.bat --offline -I ..\outputs\native-android-audit\transport.init.gradle :app:assembleAudit :app:assembleAuditAndroidTest
adb -s emulator-5554 install -r app\build\outputs\apk\audit\app-x86_64-audit.apk
adb -s emulator-5554 install -r app\build\outputs\apk\androidTest\audit\app-audit-androidTest.apk
adb -s emulator-5554 shell am instrument -w -r -e class com.muscx.player.TransportPolicyAuditTest com.muscx.player.audit.test/androidx.test.runner.AndroidJUnitRunner
```

The transport test is designed for the connected emulator; do not treat its debug-signed audit variant as a production release artifact. The audit APK and its test package were removed after collecting evidence.
