# Native Android stable-release review

Reviewed 24 December 2026 UTC, HEAD `dc4376e81084a5eedd07065819aa9ac7625c28e2`.

**Verdict: hold the stable release. The app is suitable for continued candidate testing, with several user-visible correctness defects still open.**

This review covers `android-native`, the Rust core/UniFFI paths it calls, native audio integration, packaging, and the running `com.muscx.player.native` app. The separate React Native project was outside scope. Production source was not changed. The pre-existing untracked `BUG_HUNT_REPORT.md` was preserved; its findings were checked against current source rather than assumed current.

## What was verified

| Check | Current result |
| --- | --- |
| Emulator | x86_64, Android API 37, 4,096-byte memory pages |
| Installed app | Launched `com.muscx.player.native`, version `0.1.0-native`; subsequently installed a fresh debug build |
| Manual UI | Saved Navidrome account restored; Home, Library, saved search, search results, artist detail, Now Playing, Queue, and Library Songs opened |
| Library observation | 385 albums; Songs displayed 100 songs |
| JVM tests | 9 passed: account request isolation, search ranking, transport URL policy |
| Existing emulator tests | 9 passed: 4 native/service tests and 5 bug-hunt regressions |
| Additional review checks | 4 defects reproduced using isolated fixtures; these characterization assertions pass when the defect exists |
| Shared Rust tests | 40 passed; 1 opt-in emulator handoff test ignored |
| Debug build and test APK | Passed |
| Minified release APK and AAB build | Passed |
| Debug lint | 0 errors, 28 warnings |
| Full release lint | 0 errors, 23 warnings |
| APK ZIP alignment | `zipalign -c -P 16 -v 4` passed |
| Native ELF alignment | All 10 packaged libraries across arm64-v8a/x86_64 passed static 16 KiB segment checks |
| Release APK signing | Unsigned; `apksigner verify` reports `DOES NOT VERIFY` |

The service tests exercise existing generated silence, paused preparation, seeking, playback position advancement, duplicate track IDs, and invalid media. They do not establish audible music quality, Bluetooth reliability, or long-running background operation. No system volume or network setting was changed. The normal app was reopened after instrumentation.

Builds used installed native libraries already present in the ignored `jniLibs` directory. A clean-machine reconstruction of those binaries was not performed. The minified production APK was built and statically inspected; it was not installed because it is unsigned and has a different application ID from the requested debug app.

## Fix before stable

### 1. Offline cold startup cannot expose existing downloads — high, reproduced

`restoreSavedSession()` assigns `client` only after both `ping()` and `library()` succeed. `refreshDownloadsState()` returns an empty list without a client, and local queue restoration also requires a client. A valid saved account and completed local files therefore do not enable offline use after a cold launch when the server is unreachable.

The isolated check downloaded a synthetic file into the actual account namespace, saved a valid encrypted session and queue, closed its local server, and constructed the real ViewModel. Restoration failed, the client/account remained unavailable, and both UI downloads and queue stayed empty while the completed file still existed on disk.

**Required change:** reconstruct a locally usable account independently of remote validation. Expose that account's downloaded catalog and queue immediately; refresh server data asynchronously with an explicit offline state. Define behavior for expired credentials and keep account isolation intact.

Acceptance: cold-launch with the server unavailable, open Downloads, play a completed local file, then reconnect without losing the local queue.

Evidence: `MuscxViewModel.kt:371`, `:382`, `:386`, `:582`, `:1612`, `:2203`. Reproduction: `ReleaseReviewTest.offlineColdStartCannotExposeExistingDownloads`.

### 2. Recreating the UI controller pauses live service playback — high, reproduced

When a ViewModel connects to the service, it calls `syncPlayer()` and then `restoreLocalQueueIfEmpty()`. `syncPlayer()` immediately returns when the ViewModel queue is empty, even if the service already has a live playlist. The restore then loads the disk snapshot through `loadPlayback(... autoplay = false)`, replacing and pausing the service's live queue.

The lifecycle check started the actual service with the existing silent WAV fixture, observed playback advance, disposed the first ViewModel, and constructed a second one for the same account. The second ViewModel restored the older checkpoint and changed the existing service's `playWhenReady` to false. This simulates ViewModel destruction/recreation; it was not an OS-driven task-removal test.

**Required change:** adopt an existing service playlist, index, position, repeat/shuffle, volume and playback state before considering disk restore. Load a disk checkpoint only when the service itself has no usable queue. Keep service-owned state authoritative during UI reconnection.

Acceptance: play, finish/destroy the activity while keeping the service alive, reopen, and verify uninterrupted playback and the exact current queue/position.

Evidence: `MuscxViewModel.kt:291`, `:582`, `:2249`, `:2352`, `:2765`. Reproduction: `ReleaseReviewTest.recreatedViewModelPausesExistingServicePlayback`.

### 3. A delayed server queue restore overwrites newer selections — high, reproduced

`loadRemoteQueue()` captures the account but has no playback-operation generation check. A delayed result always calls `playTracks(... autoplay = false)`. The existing `playbackVersion` does not protect this path.

The check delayed the real server-queue response, selected a new local queue, confirmed that selection, then released the response. The older server queue replaced the newer one. The same race can affect a user who clears or changes playback while waiting for Restore server queue.

**Required change:** assign generations to asynchronous playback/restore operations. Discard responses superseded by a newer playback decision, clear, handoff or restore. Apply the same rule to delayed album Play actions.

Acceptance: delay a restore, start another collection or clear the queue, then release the response; the latest user action must win.

Evidence: `MuscxViewModel.kt:1222`, `:2231`, `:2533`. Reproduction: `ReleaseReviewTest.delayedRemoteRestoreOverwritesNewerQueue`.

### 4. Removing a completed download causes the first re-download to be skipped — medium, reproduced

`removeDownload()` calls `cancelDownload()`, which adds the track ID to `cancelledDownloads` even when no download worker exists. A later download batch consumes that marker and skips the track. Its task disappears without making an HTTP request; a second attempt succeeds after consuming the marker.

The check completed a synthetic download, removed it through the real ViewModel, requested it again, and verified that no second request arrived and no file/task remained. A second tap then issued the request and completed.

**Required change:** associate cancellation with an active job/attempt rather than retaining a track-level marker indefinitely. A new explicit download attempt must have a new identity and must not inherit an older cancellation.

Evidence: `MuscxViewModel.kt:1639`, `:1679`, `:1783`, `:1809`. Reproduction: `ReleaseReviewTest.firstRedownloadAfterRemovingCompletedTrackIsSkipped`.

### 5. Library Songs is limited to one 100-song page — medium, source and UI confirmed

Library Songs and the generic Songs collection call `c.search(query)`. Core `search()` fetches 100 songs at offset zero, and these library screens do not expose continuation. The emulator displayed exactly 100 songs. Sorting and filtering operate on that subset. Global Search has a separate paginated path, so its Load more button does not solve this library limitation.

Album loading now does paginate in 500-item pages, with a separate 10,000-album ceiling. The README's old statement that library loading stops at 500 albums is stale.

**Required change:** give the library its own paginated song collection with explicit loading/error/end states, and define sorting/filtering across the full collection. Surface any intentional album ceiling.

Evidence: `MuscxViewModel.kt:783`, `:1553`; `crates/muscx-core/src/server.rs:228`, `:320`; `ui/LibraryScreens.kt:182`, `:216`, `:489`.

## Further correctness work identified in source

- **Queue durability and write ordering:** add/remove/reorder operations do not checkpoint immediately. Saves happen at playback replacement, Pause and activity Stop, so later edits and background progression can be lost on process death. Local saves run on the general scope without an account/operation generation; an already scheduled save is not serialized with clear/sign-out. Use ordered, versioned, account-scoped checkpoints in the playback layer. Evidence: `MuscxViewModel.kt:566`, `:628`, `:2004`, `:2015`, `:2032`, `:2049`, `:2316`, `:2326`; `MainActivity.kt:106`; `QueueStore.kt:28`, `:135`. This review did not force the late-save race.
- **End-of-track timer uses song identity instead of queue occurrence:** `sleepTimerTrackKey` is the track ID, and the timer fires only when the current track ID changes. Consecutive duplicate songs and repeat-one therefore miss the intended boundary. Timer state also belongs to the ViewModel rather than the service and disappears when that ViewModel is destroyed. Use a service-owned playback transition/occurrence identity. Evidence: `MuscxViewModel.kt:817`, `:2389`. Not separately runtime-reproduced.
- **Pagination cancellation state:** a superseded `loadMoreSearch()` response returns on a changed query before clearing `searchLoadingMore`; `updateSearch()` does not reset that flag. A slow older load can leave the next query's Load more operation disabled. Give initial search and continuation a shared query generation and reset loading state when queries change. Evidence: `MuscxViewModel.kt:672`, `:844`, `:865`. Not separately runtime-reproduced.

These deserve regression coverage alongside the reproduced cases. The roughly 2,800-line ViewModel combines catalog work, downloads, queue persistence, timers, Connect and playback; extracting service/playback and account-scoped repositories will make these lifecycle rules easier to enforce.

## Distribution and acceptance gates

1. **Produce a signed release and settle app identity/upgrades.** Release configuration has no signing config; the built APK is unsigned. Debug uses `com.muscx.player.native`, while release uses `com.muscx.player`, version code 1. Test the actual intended package/key/version upgrade path with preserved data. Android requires signed installable APKs, and Play bundle uploads also require signing. [Android signing documentation](https://developer.android.com/studio/publish/app-signing).
2. **Make a clean checkout build the native app reproducibly.** Native `.so` files are ignored. Gradle does not invoke Rust/UniFFI/JNI preparation. `build-mpv.ps1` verifies hashes but only accepts jars already present in a machine-local Gradle cache; it provides no acquisition path. Document/automate pinned dependency acquisition, matching binding/library generation, provenance and release packaging. Existing CI runs formatting and core/relay Rust checks only; add Android JVM tests, lint, minified build and emulator regressions. Evidence: `.gitignore`; `build-mpv.ps1:12`, `:17`; `build-rust.ps1`; `.github/workflows/ci.yml`.
3. **Run physical ARM64 and supported-API acceptance.** This run used only API 37 x86_64 on 4 KiB pages. Test the minified signed artifact on ARM64 and the minimum API 26, plus representative API 33/35+ devices. Cover audible FLAC/ALAC/AAC/Opus/MP3/WAV playback, seeking, multi-track/gapless transitions, repeat/shuffle, lock-screen/notification controls, screen-off/Doze, calls/audio focus, Bluetooth and headphone disconnect, network transitions, expired sessions and server loss. Test ExoPlayer fallback explicitly. The current audio-focus grant gate exists, but denial/interruption behavior was not forced on hardware. [Android audio-focus guidance](https://developer.android.com/media/optimize/audio-focus).
4. **Exercise a real 16 KiB runtime and bundle-delivered APKs.** Static ELF/ZIP checks passed, which closes the static alignment concern for this built APK. The connected emulator is 4 KiB; a 16 KiB runtime and APKs produced from the AAB remain untested. [Android page-size validation guidance](https://developer.android.com/guide/practices/page-sizes).
5. **Verify release materials and operational readiness.** Root LICENSE and native component notices are now present. Complete a per-artifact native dependency/source/build/license inventory and verify the materials shipped to users; this was not a legal-compliance determination. Add release instructions, checksums, change notes, a privacy/data-handling description and a credential-redacted diagnostic route. Run a long-session/large-library acceptance test and record startup, scrolling, memory, battery and background-playback results. No performance benchmark or crash-free beta interval was established here.
6. **Finish accessibility and device-layout acceptance.** Several controls now have improved semantics, but this run did not establish TalkBack navigation, large-font layouts, landscape, tablets or RTL. The launcher remains a densityless bitmap drawable with lint warnings; provide adaptive/round icons and review system presentation before public distribution.

The UI broadly worked in this emulator session. No new fatal exception appeared in the inspected runtime log sample. That bounded observation is not a crash-free or stability certification.

## Findings from earlier reports that have changed

Current source contains unique per-occurrence mpv queue UIDs, focus-grant checks before autoplay, explicit Android transport URL validation, account/download generations and namespaces, queued-batch cancellation, temporary-file cleanup, and the corrected Media3 opt-in. The matching available JVM/device regressions passed. Native playback tests now use private file URIs rather than unsupported data URIs and passed.

Do not carry the old duplicate-UID crash, cancelled-batch continuation, stale download commit, temporary-file leak, lint failure or data-URI test failure into a current release-blocker list without new evidence. Hardware focus-denial and release-policy integration acceptance remain separate checks.

The README needs to reflect libmpv-first playback with ExoPlayer fallback, implemented downloads, album pagination, and current ABI-specific debug APK names.

## Evidence and reproduction

Review artifacts are in the ignored `outputs/native-stable-review/` directory; no production source was edited. Fixture contexts isolate preferences/files from the normal user's session and download store. Checks that require playback use the existing silent test fixture. The characterization tests deliberately assert the current defective behavior; invert them when promoting fixes into regression tests.

- `../outputs/native-stable-review-build.log`: successful debug/release/test APK/AAB/JVM/lint build.
- `../outputs/native-stable-review-rust-tests.log`: shared Rust tests.
- `../outputs/native-stable-review/lint-release.log`: full release lint.
- `../outputs/native-stable-review/instrumentation.log`: 9 existing checks and the first 2 characterization checks.
- `../outputs/native-stable-review/characterization.log`: final run of all 4 characterization checks.
- `../outputs/native-stable-review/tests/com/muscx/player/ReleaseReviewTest.kt`: isolated reproductions.
- `../outputs/native-stable-review/elf-alignment.json`: packaged-library segment checks.

From `android-native`, with Android Studio's JBR selected as `JAVA_HOME`:

```powershell
.\gradlew.bat --offline :app:testDebugUnitTest :app:lintDebug :app:lintRelease :app:assembleDebug :app:assembleDebugAndroidTest :app:assembleRelease :app:bundleRelease
.\gradlew.bat --offline -I ..\outputs\native-stable-review\review.init.gradle :app:assembleDebug :app:assembleDebugAndroidTest
adb -s emulator-5554 install -r app\build\outputs\apk\debug\app-x86_64-debug.apk
adb -s emulator-5554 install -r app\build\outputs\apk\androidTest\debug\app-debug-androidTest.apk
adb -s emulator-5554 shell am instrument -w -r -e class com.muscx.player.NativePlaybackTest,com.muscx.player.BugHuntRegressionTest,com.muscx.player.ReleaseReviewTest com.muscx.player.native.test/androidx.test.runner.AndroidJUnitRunner
```

The `bundle` task changes this project's ABI split selection for its whole Gradle invocation, so the first command produces a universal debug APK; the second invocation produces ABI-specific debug APKs. Inspect output metadata rather than assuming a filename. Read instrumentation's JUnit result; adb exit status alone does not establish test success.

**Recommended order:** fix the reproduced playback/offline/download defects and complete library paging; add the corresponding regression tests; make native build/signing reproducible; then run the signed minified candidate through device, upgrade, offline and long-session acceptance before applying a stable label.
