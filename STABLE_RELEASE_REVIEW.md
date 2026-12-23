# Stable release review — 2026-12-23

Verdict: **keep this as a release candidate until the reliability, persistence, performance and distribution gates below are closed.** The native UI and shared-core architecture are a useful foundation, and the current automated checks pass. The remaining work includes specific correctness problems as well as unfinished product behavior.

Scope: current `muscx_app` filesystem snapshot, primarily the Windows GPUI desktop client, with shared core/relay review and a conditional native Android section. The separate `muscx_android` project was not reviewed. There is no `.git` directory here, so this is not a commit-based audit. Application source was not changed. Findings described as source-confirmed were established by inspection, not by reproducing the full UI interaction.

## Fix before stable

### 1. Isolate desktop account changes from Connect sessions

**High; source-confirmed.** `connect()` advances the account epoch and cancels incoming work, but neither it nor successful `Reply::Library` handling disconnects/reset the existing relay session. `demo()` does reset the relay. Transport events are read separately from epoch-tagged HTTP replies.

Consequently, changing from account/server A to B can leave this desktop registered in A's room, with A's ownership state. An incoming transfer then resolves A's track IDs against B's active server. IDs are server-scoped; coincident IDs can identify different music. The protocol currently relies on users pairing the same account manually.

Change: disconnect and reset Connect during a committed account switch, invalidate old saves and transfers, clear account-specific navigation/search/favorites state, and require appropriate re-pairing. Consider an account/library identifier in pairing without transmitting credentials. Test switching during an incoming transfer, outgoing preparation and remote control.

Evidence: `crates/muscx-desktop/src/app.rs:608`, `:661`, `:741`, `:1038`, `:1453`; `ARCHITECTURE.md` ownership assumptions.

### 2. Prevent a delayed queue restore from overriding newer playback

**High; source-confirmed.** `load_remote_queue()` starts a request identified only by the account epoch. `Reply::QueueLoaded` unconditionally replaces the queue and starts the restored item paused. Starting another album, clearing the queue or issuing another restore within the same account does not invalidate that request.

Example: click Load queue, start another album while the request is delayed, then receive the response. The older restore replaces the new queue and pauses/reloads playback.

Change: give playback replacements and queue restores an operation generation. Apply a restore only while its originating operation is current, and define restore behavior when another device owns playback. Add a delayed-response regression test around the desktop controller.

Evidence: `crates/muscx-desktop/src/app.rs:896`, `:1605`, `:1621`, `:1706`.

### 3. Remove quadratic track-list copying and virtualize long collections

**High performance risk; source-confirmed, not benchmarked.** Both `table()` and `detail_track_table()` call `tracks.to_vec()` inside the per-row renderer. Rendering N rows therefore creates N complete copies of the N-track collection for click handlers. A 2,000-track playlist entails roughly four million Track clones in one render. Playback progress also triggers view updates while playing.

All playlist/queue rows and album-grid rows are built eagerly. Lazy artwork fetching helps network traffic but does not virtualize the view tree.

Change: share one immutable collection snapshot across handlers, or capture a collection identity/index and resolve it on click. Use GPUI virtual lists for long track, queue and library views. Preserve the intended ordering after filtering/sorting, and distinguish duplicate queue occurrences by index or entry identity.

Acceptance: profile 1,000/10,000-track collections, scrolling and playback together; record frame times, allocation counts and memory. Set targets from those measurements rather than claiming an unmeasured speedup.

Evidence: `crates/muscx-desktop/src/ui.rs:1538`, `:1540`, `:1757`, `:1759`, `:2648`; progress notifications in `crates/muscx-desktop/src/app.rs:1172`.

### 4. Make user state durable

**High product priority; documented and source-confirmed.** Desktop favorites only modify an in-memory HashSet. Volume, ReplayGain, format, view choices, saved collections and panel widths also reset. The core already exposes starred retrieval and favorite mutations, but desktop does not use them. Queue saves occur on Pause and normal close; close waits only three seconds, and an empty queue produces no close snapshot. A crash can lose the current queue, and clearing then closing can leave an older saved server queue available.

Change: persist versioned preferences atomically; scope collection state by server/account; initialize favorites from the server and synchronize changes with visible failure handling. Keep a local queue checkpoint and define explicit server resume/save/clear behavior. Preserve ownership restrictions on remote queue writes.

Acceptance: restart/crash recovery; two accounts with overlapping IDs; failed favorite writes; queue clear; slow/offline shutdown; upgrades from an older settings format.

Evidence: `crates/muscx-desktop/src/app.rs:1701`, `:1534`, `:1625`; `crates/muscx-desktop/src/main.rs:106`; `crates/muscx-desktop/src/ui.rs:3243`; core endpoints in `crates/muscx-core/src/server.rs:338`.

### 5. Finish complete-library browsing and normal artist playback

**High for large libraries; source-confirmed.** Initial loading fetches one newest-albums page of at most 500 items. Search returns at most 100 items per category with no continuation. Local filtering therefore searches the loaded subset. Artist Play/Shuffle uses already loaded album tracks and truncates them to eight, so even the label “Play loaded tracks” can represent only part of those loaded tracks.

Change: add paginated/incremental album and search APIs, visible loading/retry/end states, and cancellation. Resolve artist albums/tracks when Play is requested; keep any eight-song display limit separate from the playback queue. A failed artist request should be retryable: the current deduplication set retains failed IDs and the error is ignored.

Evidence: `crates/muscx-core/src/server.rs:227`, `:299`; `crates/muscx-desktop/src/ui.rs:2203`, `:2214`, `:2311`; `crates/muscx-desktop/src/app.rs:433`, `:852`.

### 6. Produce a reproducible release artifact and test it on a clean machine

**Distribution gate.** The documented desktop artifact is a bare executable with a separately supplied libmpv library. No installer/release automation, root application LICENSE or CI workflow is present in this snapshot. Cargo metadata declares MIT; THIRD_PARTY_NOTICES covers fonts/input but does not inventory a bundled audio engine and its native dependencies. Some notice paths still use the pre-workspace layout.

Change: choose a supported first-release platform, preferably Windows first given the validation record. Produce a portable bundle or installer containing a pinned, verified audio runtime and required notices, or provide a dependable guided dependency setup. Add application icon/version metadata, upgrade/uninstall behavior, checksums, release notes and a documented release process. Add CI for formatting, tests, Clippy, release build and native/runtime smoke checks. Pin the toolchain and document native prerequisites. Establish distribution rights/provenance for bundled artwork and native dependencies; this review does not determine legal compliance.

Test the actual extracted/installed artifact on Windows without Rust, developer PATH entries or a preinstalled `C:\libmpv`. Also test non-ASCII paths and migration of saved sign-in/preferences. Code signing is desirable for public Windows distribution; treat owner credentials as a separate release operation.

Evidence: `README.md:25`, `:40`; `crates/muscx-desktop/src/audio.rs:46`; `Cargo.toml`; `THIRD_PARTY_NOTICES.md`.

## Optimize next

- **Bound artwork memory:** replace unlimited `covers`/`cover_colors` growth with a byte-budgeted cache and eviction. A palette decoder allocation limit does not bound the total retained compressed images or GPUI textures. Limit response bytes before buffering artwork; metadata JSON also currently reads without an application size cap.
- **Bound background work:** `work()` spawns a new OS thread per request. Use a bounded worker pool or shared async service, cancel superseded searches, and limit duplicate album/playlist loads. Keep account/operation guards even when cancellation is available.
- **Make handoff resolution fit its deadline:** missing songs are fetched serially, and repeated unknown IDs are fetched again. Deduplicate lookups, use bounded concurrency and retain duplicate queue occurrences when reconstructing the ordered result. A 30-second handoff deadline can otherwise expire for an ordinary uncached playlist.
- **Use audio events and precise playback state:** avoid treating rounded server duration as authoritative EOF; current code advances when metadata duration is reached as well as on engine EOF. Read actual engine duration/buffering state, use EOF events for completion, and expose retry/skip on failure. Ordinary Resume currently reloads and seeks the stream; resume a healthy paused engine directly.
- **Measure idle and long-session behavior:** startup time, memory after browsing thousands of covers, scroll frame times, minimized CPU use, and thread/socket counts after reconnecting. The 250 ms tick is a candidate for event-driven wakeups, but the quadratic rendering issue is the clearer first target.
- **Separate controllers from rendering:** extract playback/handoff, catalog requests, settings and persistence from `app.rs`; split `ui.rs` by screen and shared components. Add controller tests for cancellation and state transitions, rather than tests that merely mirror widget construction.

Evidence: `crates/muscx-desktop/src/app.rs:507`, `:988`, `:1172`, `:1453`, `:1625`; `crates/muscx-core/src/server.rs:185`, `:513`.

## Additions worth including in the first stable desktop release

1. **OS media integration:** Windows media keys and system now-playing controls, with truthful metadata/state and playback behavior through minimize, sleep and output-device changes.
2. **Server-backed favorites and real history:** these should survive restarts. Home's current Recents shelf is simply the first loaded albums, not listening history. Either use the server recent-albums endpoint/local history or label it accurately. Picked for you currently rotates loaded albums rather than using recommendations.
3. **Real lyrics with capability fallback:** core already implements lyrics endpoints; desktop still presents demo lyrics/unavailable. Add synchronized/unsynchronized handling and a clear unsupported state.
4. **Basic playlist management:** create/rename, add/remove tracks and refresh after another client edits. Reuse core APIs and preserve duplicate tracks and displayed ordering.
5. **Scrobbling:** now-playing and completed-listen reporting with clear opt-in/setting, cancellation and duplicate-submission protection.
6. **Accessible navigation and recovery:** keyboard focus for controls/rows, visible focus, accessible names, high-DPI checks, persistent actionable connection/playback errors and diagnostic export that excludes credentials/authenticated URLs.

Gapless playback, offline downloads, a disk media cache, advanced recommendations, more themes and iOS can follow stable. If any is promised as a release feature, its acceptance tests become a release gate.

## Native Android companion: additional blockers

These apply only if `android-native` ships with this release. They are not findings about the separate React Native project.

- **Duplicate queue entries violate Media3's UID requirement.** `MpvPlayer.getState()` uses `item.mediaId` as each `MediaItemData` UID, while `mediaItem(track)` sets that mediaId to the track ID. Adding the same track twice therefore duplicates UIDs. The locally installed Media3 1.6.0 source explicitly throws `Duplicate MediaItemData UID in playlist`. Use stable identities per queue occurrence, preserving them across insert/remove operations. Add a service-level duplicate-track test for the selected mpv engine. Evidence: `MpvPlayer.kt:277`, `:294`; `MuscxViewModel.kt:1345`. [Official Media3 contract](https://developer.android.com/reference/androidx/media3/common/SimpleBasePlayer.State.Builder#setPlaylist(java.util.List%3Candroidx.media3.common.SimpleBasePlayer.MediaItemData%3E)). This conclusion is source-confirmed; a new Android runtime reproduction was not performed.
- **Audio focus denial is not enforced by the mpv adapter.** `requestAudioFocus()` records denial, but callers continue to unpause/load autoplay. Gate autoplay on the grant and test denial/transient loss/Bluetooth behavior on hardware. Evidence: `MpvPlayer.kt:379`, `:462`, `:526`.
- **Build reproducibility and validation have drifted.** The service now prefers the custom mpv adapter with ExoPlayer fallback; README/VALIDATION describe ExoPlayer. `build-mpv.ps1` requires private machine-local cached jars, and the documented build path does not invoke it. Make pinned dependencies obtainable from a clean checkout, automate JNI/Rust/binding generation, verify both engine paths and update documentation.
- **Production packaging remains open:** release signing configuration, release APK/AAB validation, native notices/source provenance, actual packaged library alignment, API 26 acceptance and audible/background playback on physical hardware. Existing emulator validation in VALIDATION.md is historical evidence, not a current run of the changed adapter.

## Verification in this review

- `cargo fmt --all -- --check`: passed.
- `cargo test --workspace --all-features --locked --offline`: **45 passed, 3 ignored** (credential vault, libmpv and Android-emulator handoff).
- `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings`: passed.
- `cargo build --workspace --release --locked --offline`: passed for the workspace.
- Opt-in `libmpv_plays_pauses_and_seeks` test with the installed DLL and null audio output: passed. It verifies paused load/readiness, matching media path and seek; it does not establish audible output or real-server streaming.
- Read-only runtime query of installed `C:\libmpv\libmpv-2.dll`: mpv v0.42.0, `tls-verify=yes`. Desktop initialization does not explicitly set that option; pin/verify the shipped runtime and test invalid-certificate rejection rather than assuming all external builds share defaults. [mpv's documentation explains the build-dependent defaults](https://mpv.io/manual/stable/#options-tls-verify).

No live account was accessed or changed. No fresh desktop UI, audible output, clean-machine installation, Android build/device run, credential-vault integration or dependency-advisory audit was performed. Existing Cargo cache hard-link warnings and `proc-macro-error2` future-compatibility warning remain.

Recommended order: account/queue correctness → shared track snapshots and virtualization → durable state and full catalog → packaging/CI → real-server/hardware release acceptance. Add features after these foundations are dependable.
