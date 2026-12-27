# Validation — 2026-12-27 Favourite Songs playlist and scroll axes

Favourite Songs now uses the playlist presentation: shared fallback heart artwork in the sidebar and header, owner, count and duration, Play/pause, shuffle, queue, collection search, sorting, and the existing virtualized playlist rows and sticky header. The collection remains derived from favorites and resolves available track metadata from the library, current queue and search results without duplicate songs.

GPUI 0.2.2 normally maps vertical wheel input into horizontal motion over a horizontal scroller and maps horizontal input into vertical motion over a vertical scroller. Enabled its native `restrict_scroll_to_axis` style on shelves, page/panel scrollers, popovers, dialogs and virtual lists. Vertical scrolling now passes through shelves to the page; horizontal gestures/Shift+wheel move shelves independently.

- Formatting, strict workspace/all-target/all-feature Clippy, workspace tests (76 passed, 7 opt-in integrations skipped), and the optimized workspace release build passed.
- A silent native walkthrough at 1024×680 verified vertical scrolling over the overflowing Home shelf leaves its horizontal position unchanged, horizontal scrolling moves the shelf without moving the page, and subsequent vertical scrolling preserves the changed shelf position.
- The same walkthrough verified the Favourite Songs cover/header, filtering to no matches, closing search to restore all tracks, immediate heart/count updates, the zero-song state with inactive Play, and collection playback.
- The demo used isolated state under `outputs/favorites-scroll-demo-state` and was closed after verification. No production library or account was used.

---

# Validation — 2026-12-27 persistent Now Playing and queue

Reviewed both user-supplied recordings as visual references. The native GPUI player now keeps Now Playing in the right card. Queue overlays that card with Next in queue; closing it restores Now Playing. Queue and lyrics controls preserve the middle page, scroll position, navigation history, and panel widths, including below the former 1200px drawer breakpoint. Lyrics expand inside Now Playing. Artist artwork and structured contributor roles use server metadata; absent lyrics do not create an empty lyrics card.

Collection Play applies the existing shared dispersed shuffle when enabled and source order when disabled. Direct track selection preserves the selected occurrence in shuffle mode. Collection pause/resume works across shuffled order, and enabling shuffle keeps played history and the current occurrence intact. Clear removes only upcoming tracks; full stop/clear and manual server save/resume remain in Settings.

- Formatting, strict workspace/all-target/all-feature Clippy, and all default workspace tests passed: 76 passed and 7 opt-in integrations skipped.
- Both native Windows controller integrations passed separately. The new integration checks persistent page/history/scroll/layout, ordered/shuffled collection Play, pause without reordering, preservation of played history, rejection of stale lyrics, and clearing upcoming tracks without stopping the current song.
- The silent demo walkthrough checked Queue open/close over the right card, album Play with shuffle on, and source-order restoration after disabling shuffle. The artist card was corrected to keep its natural height inside the scroller. The final release preview confirmed the full artist card and credits scroll normally and that closing Queue restores the previous Now Playing scroll position.
- The optimized workspace release build passed. The updated desktop executable is `target/release/muscx_app.exe`. Previews used `--demo` and an isolated `MUSCX_STATE_DIR` under `outputs/now-playing-demo-state`; they were closed after verification.
- Lyrics endpoint fallback and contributor metadata parsing passed synthetic tests. Live server lyrics, artist portraits, and contributor availability depend on the connected server and were not manually exercised.

---

# Validation — 2026-12-26 desktop release remediation

The full finding-by-finding implementation record and remaining owner/hardware gates are in [DESKTOP_RELEASE_REMEDIATION.md](DESKTOP_RELEASE_REMEDIATION.md). This records a release candidate; no signed stable release was published. Existing Android working-tree edits were preserved.

- Formatting and strict workspace/all-target/all-feature Clippy passed. Workspace tests passed: 56 passed, 5 opt-in integrations skipped by default. The four desktop opt-in tests were separately run successfully: native controller transitions, libmpv paused load/seek/three consecutive EOFs, untrusted playback TLS rejection and synthetic credential-vault process restart. The remaining skipped integration requires Android emulator setup.
- Native audio tests used a generated silent WAV and null output. TLS used an ephemeral self-signed localhost fixture; server-side evidence showed rejection before HTTP. No protected music was fetched or played, and no trust-store or system-volume settings changed.
- Refreshed dependency audit passed with no reported vulnerabilities/yanked packages and 15 exact documented transitive maintenance warnings. The existing proc-macro-error2 future-compatibility notice remains. The lockfile maintenance policy is hash-bound.
- The optimized Windows x64 release build passed in `outputs/desktop-build`. A final silent-demo walkthrough used `MUSCX_STATE_DIR=outputs/desktop-ui-check-state` resolved to an absolute path and `--demo`, bypassing saved sign-in. Home, album detail, playlist index, Settings and Queue rendered. Native keyboard navigation to Playlists/Settings/Queue worked.
- The initial walkthrough caught virtualized rows shrinking to content width. Explicit full widths were added to general track, detail and queue rows; formatting, strict desktop Clippy and release build passed afterward. The rebuilt album detail and main/sidebar Queue views visibly filled their panes and aligned duration/action columns. Both preview runs were closed afterward.
- While relay input had a visible caret, an individual q key inserted q without closing the panel, and Space left playback paused. The automation tool's clipboard-based multi-character input inserted a literal v; paste, full keyboard-only traversal, IME and screen-reader acceptance are not established by this walkthrough. No relay connection or production account was used.
- Final package: `outputs/desktop-release/muscx-0.1.0-windows-x64-79b2b3a1.zip`. Executable version/x64/GUI PE validation passed. ZIP executable SHA-256 matches the freshly linked release (`1C4D36FFEBB367D04EE027728A53D6AA6C39D10D5759AFF25F89BA378593E32F`). Archive SHA-256: `E3D6441BDCDADCD06F8D6DC25A158A21F920AB1C5997BD6F15919EC2958256B2`. Notices, font licenses, dependency metadata and source/lock/version manifest are present; no native DLL or reference raster artwork is included, and dependency inventory omits developer-local paths.

Real supported-server streaming/auth/transcoding, audible playback, physical media controls/sleep/output changes, two-device handoff, high-DPI/minimum-size/IME/accessibility, clean-machine installation and owner signing/publication remain release acceptance gates. Shared-core changes passed Rust workspace tests; no Android app build/device acceptance is claimed for this desktop remediation.

---

# Validation — 2026-12-23 workspace remediation and native Android redesign

Implemented the correctness findings in `REPO_ANALYSIS.md` and restyled the native Compose Android app using the attached `muscx_android` source and its installed emulator app as references. Desktop remains GPUI. Android uses Nunito headings, Lato text, warm neutral colors, rounded cover-art cards/gradients, shared collection rows, a floating pill navigation bar and a compact player. Home, Search, Library, album details, Now Playing and Queue were checked through emulator navigation; Library now opens actual collections rather than their first item. The Home mix action truthfully shuffles the connected library; AudioMuse-AI and downloads are not implemented.

Playback now uses Media3 ExoPlayer and a real media session. Incoming transfers load and seek while paused, acknowledge only after readiness, and start after authoritative relay commitment. Relay revisions and claim acknowledgements prevent stale proposals from starting playback. Account epochs and transaction IDs reject late work. Queue saves are serialized and ownership-gated; source writes finish before a coordinated handoff. Bounded relay/transport queues, connection identities, deadlines and socket cancellation cover cleanup and slow peers. Kotlin/Swift bindings were regenerated, and Android-compatible UniFFI configuration avoids APIs unavailable at min SDK 26.

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo test --workspace --all-features --locked --offline` | 44 passed; 3 opt-in integrations ignored by default |
| Strict Clippy across workspace, all targets and features | Passed |
| `cargo build --workspace --release --locked --offline` | Passed for all four workspace crates |
| Opt-in Windows libmpv test | Passed: paused load, file-loaded event, matching media path, playback, pause and seek |
| Android arm64/x86_64 Rust build and binding regeneration | Passed; ELF LOAD segment alignment is 16 KiB for both ABIs |
| Android debug app/test APK assembly and JVM tests | Passed; 2 JVM tests, including stale account work |
| Android debug lint | 0 errors, 18 warnings |
| Final APK instrumentation on API 37 x86_64 emulator | 3 passed: typed bindings, real service load/seek/play, invalid-audio rejection |
| Native Android + real relay handoff integration | Passed: duplicate track IDs, second occurrence selected, seek to 12.5 seconds, real readiness and committed playback, remote pause, matching published index/position |
| Android background handoff guard | Passed: explicit rejection and no false target commitment |

The Android integration uses `scripts/dev/mock-subsonic.py` with synthetic metadata, bundled art and silent WAV audio over ADB-reversed localhost ports. It exercises the actual native player, Rust bindings and relay, but does not establish real server streaming or audible output on physical hardware. The old installed app was used for visual reference and was not replaced: the debug build uses `com.muscx.player.native` / **muscx Native**. The testing APK is `outputs/muscx-native-debug.apk`; representative final screenshots are in `outputs/`.

After the final APK reinstall, the first handoff rerun timed out waiting for a registered Android target because its relay was disconnected. Re-pairing the app to the test room satisfied that prerequisite; the final real handoff passed in 0.70 seconds.

Android must be visible to accept autoplay handoff; an app in the background rejects it because foreground-service startup may be restricted. Existing playback can continue through the media service in the background. OpenSubsonic has no atomic queue compare-and-swap, so an already-sent request cannot be recalled during an unrelated takeover or network partition. Physical-device tests, two separate hardware devices, API 26 runtime acceptance, production signing and an iOS application remain unverified. Credential-vault code was unchanged and its opt-in test was not rerun in this pass. Existing Cargo cache hard-link warnings, the `proc-macro-error2` future-compatibility notice, and Android dependency/deprecation lint warnings remain.

---

# Validation — 2026-12-23 artist-name links and player album navigation

Reference: user-supplied screen recording 20261222-2313-55.9509230.mp4, showing artist names on catalog cards opening artist pages.

- Added individual artist links across album shelves/cards, album sidebar/list metadata, album headers, track rows, search song cards, queue rows, Now Playing, and Lyrics metadata. Names underline on hover and stop click propagation, so surrounding playback/card actions do not also fire.
- Structured track/album artist credits retain their server IDs and provide separate links. Blank and duplicate credits are filtered; band names are not split on punctuation. Artist navigation retains the selected artist ID and requests that artist's page. Album ingestion no longer assigns an album artist ID to a differently named performer.
- The bottom-player artist names open Artist. Its track title opens Album using the explicit album ID, or a matching loaded album/artist when that ID is absent. Removed the parent click handler that previously opened Queue; Queue remains available with P and the Now Playing Queue button.
- Formatting, strict locked/offline Clippy, and unit tests passed: 25 tests passed, two opt-in integrations ignored. Added tests for separate credit IDs, duplicate names, band names, structured album credits, performer ID inheritance, and album routing with explicit/missing IDs.
- Native checks against the connected Navidrome library: a Home album-card artist opened G.V. Prakash Kumar's page; a track-row artist opened Paal Dabba without starting playback. The player artist link opened Paal Dabba, and the player title opened the matching Aeroplane album. The track stayed paused at the same position during both player-link checks.
- The final release build passed and was relaunched with the saved Navidrome session. Visually verified hover underlines on a Home album-card artist and both bottom-player links. Reserved underline space prevents layout movement, and the player metadata has an explicit width so its title stays readable. Both player links again opened the correct pages while paused at the same position.

Playback was briefly exercised with app mute enabled to populate the player, then paused for navigation checks. Restored the app volume afterward and left the final release paused. System volume was unchanged. Not every link location or multi-artist credit was manually clicked; separate credit identities and ambiguous album/artist names are covered by model tests. Existing incremental-cache hard-link warnings and the proc-macro-error2 future-compatibility notice remain.

---

# Validation — 2026-12-23 toggle buttons and resizable cards

- The bottom-player Lyrics button and top-left three-dot Settings button toggle their screen open/closed, returning to the previous page on the second click. The L and comma shortcuts use the same behavior.
- Added 8-pixel draggable dividers between Your Library, middle content and Now Playing. Dragging a divider transfers space between its adjacent cards while keeping the opposite side fixed. The middle card can be resized from either edge.
- The layout enforces usable minimum widths and preserves total available space. Chosen proportions scale with the window; hiding Now Playing fills its space with the middle card, and reopening it restores its previous proportion. Width choices last for the current app session.
- Updated artist release columns and compact artist navigation, Favorites columns, and Settings text wrapping for a narrow middle card.
- Formatting and strict locked/offline Clippy passed. Unit tests: 22 passed, two opt-in integrations ignored. Geometry tests cover adjacent-space redistribution, extreme drags, 1024/1440/1920-equivalent available widths, and hiding/restoring the right card.
- Native visual checks verified both toggle buttons returning to Home, both dividers resizing their neighbors, clamping the middle card at 480 pixels, and Q closing/reopening the resized right card. The Navidrome session restored on launch.
- The final release build passed. Verified that Settings controls wrap within the 480-pixel middle card and the artist page adapts to that width. Maximizing from 1440 to 1920 pixels preserved the chosen proportions. Left the final release maximized on Home.

Real audio playback and the opt-in credential-vault/audio integration tests were not re-run for this layout change. Existing incremental-cache hard-link warnings and the proc-macro-error2 future-compatibility notice remain.

---

# Validation — 2026-12-23 gradient fade, rounded clipping, hover volume and search categories

References: the three user-supplied album/search screenshots, including the red Scene album header and dark track area.

- Album/playlist headers now have a brighter sampled-color gradient. A separate 180-pixel fade below the header returns the controls and tracks to the dark panel background, independent of collection length.
- Added a fixed corner mask after the middle card's scrolling content and sticky header. This preserves the 16-pixel rounded corners despite GPUI's rectangular content masks.
- The volume thumb and percentage box appear on hover or during dragging. Removed the permanent numeric label. Visually verified the idle track with no thumb/value and the 75% hover box with the thumb visible.
- Search now provides All, Songs, Albums, Artists, and Playlists filters. All uses artwork shelves; category filters use card grids. Server search requests album and artist matches independently of songs. Playlist search uses the loaded server library. Query changes clear stale results; failed server searches stop the loading state and fall back to matching loaded entries.
- Album, artist and track share labels now read Share album / Share artist. Their public Last.fm sharing behavior is unchanged.
- `cargo fmt --check`, strict locked/offline Clippy, and the release build passed. Unit tests: 19 passed, two opt-in integrations ignored. Added tests for independent local categories and real HTTP search responses containing albums/artists without songs.
- Checked the final native release at 1440 and 1920 pixels. The existing Navidrome sign-in restored automatically. Live scene search returned 17 songs and two albums in separate sections; verified Songs and Albums filters and opening the matching album from its card.
- Visually checked the Scene album's short fade, rounded top/bottom corners, and rounded sticky header after scrolling. Verified the shorter share labels. The final release remains open, maximized, on that album with its menu closed.

Audio playback, artist/playlist category card navigation, and minimum-width layouts were not manually re-tested. Existing incremental-cache hard-link warnings and the proc-macro-error2 future-compatibility notice remain.

---

# Validation — 2026-12-23 named servers, artwork gradients, sharing and saved sign-in

- Added a required Name field to the connection form. The toolbar, library pop-up, connection confirmation and Settings use the active server name. Names and authenticated accounts round-trip with the saved session.
- Replaced fixed peach accents, colored selections and text-input highlights with neutral controls. Album/playlist backgrounds fade from a sampled cover color; artist headers use artwork colors. Missing or monochrome covers keep a neutral fallback. Artwork sampling runs on the cover worker for server images, with a 64 MiB decode allocation limit.
- Added Share album / Share artist actions to album and track menus, plus artist-page sharing. They copy public Last.fm catalog links. Verified the copied demo album link against the actual Windows clipboard. Encoding tests cover Unicode and reserved characters; Last.fm's AC/DC URL uses a double-escaped slash.
- Replaced the segmented volume indicator with a continuous slider. Visually verified dragging to a precise level, dragging outside the track to zero, and mute. Clicking and wheel adjustment use the same volume setter.
- Replaced persistent closeable status banners with floating slide/fade notifications. Visually verified a share notification entering and automatically disappearing; updates last four seconds and errors seven seconds.
- Saved sign-in uses GPUI's OS credential-vault API (Windows Credential Manager on Windows), containing the normalized server address, chosen name, token/salt or API key, and a fixed 30-day expiry. Raw passwords are not saved. Restarting does not extend expiry. Startup reconnects automatically; failed network attempts retain the saved session and expose Retry saved sign-in. Settings includes Sign out.
- Standard unit tests: 17 passed, with the opt-in audio and credential-vault tests ignored. Session tests restore both password-token and API-key authentication and check the expiry boundary. Strict Clippy and formatting checks passed.
- Ran the opt-in Windows credential-vault integration test outside the sandbox: passed. A unique synthetic credential was written by one process, restored by another, validated, and removed. The sandbox correctly denied credential-vault access; no production credential was used or modified.
- Final `cargo build --release --locked --offline`: passed. The updated executable is `target/release/muscx_app.exe`.
- Native visual checks used the rebuilt release at 1440 pixels. Existing incremental-cache hard-link warnings and the `proc-macro-error2` future-compatibility notice remain.

A live user server, real streaming, an actual OS reboot, minimum-width connection-form scrolling, and month-long elapsed time were not manually tested. Restart persistence was verified with separate native processes; expiry was tested using controlled timestamps. Demo playback remains silent.

---

# Validation — 2026-12-23 integrated Windows window bar

Reference: user-supplied image `codex-clipboard-3de5c845-8f12-46ce-9c4a-81444b6866b8.png`.

- Replaced the separate native title strip with a 64-pixel black toolbar: three-dot Settings access and history navigation at the left, centered Home/Search, and library selection plus minimize, maximize/restore, and close at the right.
- Used GPUI's native Windows caption hit areas for the custom controls and empty draggable toolbar areas. Moved focus tracking onto the library/connection content so its automatic focus handler does not consume native caption events.
- Added a matching draggable header with window controls to the connection screen.
- Visually checked the rebuilt release at 1440 and 1920 pixels. Verified dragging changes the window position, double-clicking an empty toolbar area maximizes, the restore button restores the window, minimize works, the three-dot button opens Settings, and the connection screen's close button exits the app. Native Snap preview was observed.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, and `cargo build --release --locked --offline`: passed. Existing incremental-cache hard-link warnings and the `proc-macro-error2` future-compatibility notice remain.

Verified `/` focuses search and Escape leaves it. The updated release was left open maximized on Home in demo mode. Audio and live-server behavior were not re-tested for this window-bar change.

---

# Validation — 2026-12-22 independent Windows launch

- Windows release builds now use the GUI subsystem so launching the executable does not create a console window. Development builds retain their diagnostic console.
- Updated README launch instructions to use File Explorer, with shortcut and Start pinning options.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, and `cargo build --release --locked --offline`: passed, with the existing incremental-cache hard-link and dependency future-compatibility warnings.
- Checked the rebuilt executable's PE header: subsystem 2 (Windows GUI). Launched the executable directly and visually verified Home appeared. The updated release was left open in demo mode.

---

# Validation — 2026-12-22 card highlight padding and Home button height

- Added 8 pixels of padding inside the Home shelf hover highlights, retaining 172-pixel artwork and the existing distance between covers.
- Enlarged the toolbar Home button to a 44-pixel circle, matching the search bar height.
- Visually checked the rebuilt release at 1440 and 1920 pixels, including the card hover inset. Clicking a shelf card opened its album, and the resized Home button returned to Home.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, and `cargo build --release --locked --offline`: passed. Existing incremental-cache hard-link warnings and the `proc-macro-error2` future-compatibility notice remain.

The rebuilt release was left open maximized on Home in demo mode. Audio and live-server behavior were not re-tested for this spacing change.

---

# Validation — 2026-12-22 compact Home banners and pills

Reference: user-supplied image `codex-clipboard-828e5802-b27c-4592-977a-4b2d229a1b6a.png`.

- Restyled Home category pills to 32 pixels tall with semibold labels, grey inactive backgrounds, and a light active pill. Existing All, Albums, Playlists, and Favourites navigation remains.
- Changed quick album banners to 48 pixels tall, four across on wider middle panels and two across below 720 pixels. Banners use smaller corner radii and truncate long labels.
- Replaced the large featured block and recent-album list with Picked for you and Recents shelves. Covers are 172 pixels square with 24-pixel gaps, two-line title/artist limits, and horizontal scrolling when needed. Each shelf displays up to twelve actual library albums; Refresh rotates the picked albums.
- Kept the 20/60/20 cards, centered Home/Search group, and library pop-up.
- Visually checked the rebuilt release at 1440 and 1920 pixels. Verified horizontal scrolling reveals the trailing album at 1440 pixels, banner and shelf-card clicks open the correct album, Refresh rotates the picks, and the Albums pill opens Library.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, and `cargo build --release --locked --offline`: passed. Existing incremental-cache hard-link warnings and the `proc-macro-error2` future-compatibility notice remain.

The rebuilt release was left open maximized on Home in demo mode. Narrow-panel banner wrapping, live-server data, and audio were not manually re-tested for this visual change.

---

# Validation — 2026-12-22 centered Home/Search group and library pop-up

- Centered Home and Search as one group, with equal flexible toolbar areas on either side. Changed the card-area proportions to 20% Your Library, 60% middle content, and 20% Now Playing, after padding and gaps.
- Made the current library pill a button with a native GPUI pop-up showing the active server address, active username, and Change server. Demo mode shows Offline demo and No user signed in. API-key sessions show that the username is unavailable rather than using a draft username from the form.
- Connection details use the active Server, with its normalized base address and authenticated username. A new test checks that query credentials are omitted from the displayed address and that API-key sessions do not report the unused username field.
- Verified the rebuilt release at 1440 and 1920 pixels: Home and Search were centered together; the side cards were equal and the middle card was three times their width.
- Verified opening the pop-up, its server/user labels in demo mode, Change server navigation to the connection screen, and dismissal with Escape, an outside click, and the close button. The pop-up also closes during navigation.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, `cargo test --locked --offline`, and `cargo build --release --locked --offline`: passed. Seven tests passed; the opt-in libmpv test remained ignored. The existing incremental-cache hard-link warnings and `proc-macro-error2` future-compatibility notice remain.

The rebuilt release was left open maximized on Home in demo mode. Live-server pop-up rendering, minimum-width rendering, and audio were not manually re-tested.

---

# Validation — 2026-12-22 proportional cards and Home placement

- Moved Home directly beside the search field while keeping the search field centered in the window.
- Divided the usable card area, after outer padding and gaps, into 25% Your Library, 50% middle content, and 25% Now Playing. Removed the automatic narrow-window hiding of Now Playing; the existing close control and `Q` toggle remain available.
- Resized Now Playing artwork to fit its panel and calculated the middle screen layouts using their actual available width.
- Visually checked the rebuilt release at 1440 and 1920 pixels: the side cards had equal widths of 352 and 472 pixels respectively, and the middle card had twice that width. Home remained adjacent to the centered search field.
- Verified `Q` closes Now Playing, gives its space to the middle card, and restores the three-card layout on a second press.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, and `cargo build --release --locked --offline`: passed. The existing incremental-cache hard-link warnings and `proc-macro-error2` future-compatibility notice remain.

The rebuilt release was left open maximized in demo mode with all three cards visible. Minimum-width rendering, audio, and live-server behavior were not manually re-tested.

---

# Validation — 2026-12-22 toolbar and window chrome

- Removed the server card from the bottom of Your Library. Server connection remains available through Settings → Switch server; README instructions now use that route.
- Centered the search field in the window using equal flexible areas on either side, with the search width reduced for narrower windows. Long server labels truncate within the right area.
- Applied a dark-grey native Windows title bar and border with light caption text through DWM attributes. Native minimize, maximize, close, and title-bar dragging remain available.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, and `cargo build --release --locked --offline`: passed. The existing `proc-macro-error2` future-compatibility notice remains.
- Visually checked the rebuilt release at its initial 1440-pixel client width and maximized at 1920 pixels: search was centered, the sidebar card was absent, and the title bar was dark grey. Maximizing by double-clicking the native title bar worked.

The rebuilt release was left open maximized in demo mode. Audio and live-server behavior were not re-tested for these appearance changes.

---

# Validation — 2026-12-22 library filter interaction

Reference: user-supplied screen recording `20261222-1629-25.4330987.mp4`, showing category pills that filter the library sidebar, hide other categories, and expose a clear button.

- Added independent sidebar filters for Playlists, Artists, and Albums, using the existing app palette. The main page stays in place when filtering.
- Verified in the rebuilt release app that each category shows only its matching items; Playlists includes Favourite Songs. Only the selected pill and the clear button remain visible.
- Verified that the clear button restores the category pills and mixed collection. Clicking the selected pill also clears the filter.
- Opened a playlist, artist, and album from their filtered lists; each opened the matching detail page and preserved the sidebar filter.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, `cargo test --locked --offline`, and `cargo build --release --locked --offline`: passed. Six tests passed; the opt-in libmpv integration test remained ignored. The existing incremental-cache hard-link warnings and `proc-macro-error2` future-compatibility notice remain.

The rebuilt release app was left open in demo mode with the Albums filter selected. Live-server behavior and audio were not re-tested for this sidebar change.

---

# Validation — 2026-12-22 desktop redesign

Reference: `projects/5405872844216626860`, filtered by screen title containing `desktop` (case insensitive). Eight HTML screens were downloaded; no mobile screen files were fetched. See `design/stitch/5405872844216626860/screens.json`.

- `cargo fmt --check`: passed.
- `cargo clippy --locked --offline --all-targets -- -D warnings`: passed. The environment still reports incremental-cache hard-link warnings and the existing `proc-macro-error2` future-compatibility notice.
- `cargo test --locked --offline`: six passed; the opt-in libmpv test remained ignored.
- `cargo build --release --locked --offline`: passed. Nunito, desktop artwork, and icons are bundled.
- Visually checked the running native app: Home, Library, Album Detail, Playlist Detail, Search, Queue, Lyrics, and Settings. Checked the final release home screen and smooth timeline.
- Verified play/pause and next-track updates in the footer, current-track panel, and queue highlight; removing a queued track updated the count and duration.
- Verified demo lyric-line selection seeks to 3:05 and changes the highlighted line.
- Verified native single-key search input produces filtered, case-insensitive results. Automated clipboard-based multi-character typing produced a literal V, so clipboard paste is not counted as verified.
- Dragging the window edge did not change its observed dimensions; narrow-window behavior is implemented but was not conclusively verified through desktop automation.

No live music server was connected, and real audio streaming was not re-tested. Demo playback is silent. Lyrics are a six-line illustrative demo for Glass Harbor; server lyrics show an unavailable state. Settings continue to expose the existing supported preferences; downloaded-library management, profile editing, scrobbling, and light/system themes are not implemented.

The redesigned release executable was left open in demo mode.

---

# Validation — 2026-11-30

Validated on Windows with Rust 1.99.1 (MSVC) and GPUI 0.2.2.

- `cargo fmt --check`: passed.
- `cargo clippy --locked --offline --all-targets -- -D warnings`: passed. The sandbox reported incremental-cache hard-link warnings; dependencies also report a future-compatibility notice for `proc-macro-error2`.
- `cargo test --locked --offline`: six passed, one opt-in audio test ignored.
- Opt-in `libmpv_plays_pauses_and_seeks` test, using the existing local libmpv 2 DLL with null audio output: passed. It loads a generated WAV and checks playback initialization, pause, volume, and seeking. The seek assertion allows for the audio output buffer in the reported position.
- `cargo build --release --locked --offline`: passed. Release executable: `target/release/muscx_app.exe` (18,003,456 bytes).
- Launched the release executable and visually checked its home screen, including the corrected overview wrapping, visible shuffle button, artwork, bundled fonts, queue, and player.
- In the development build, navigated through albums, album details, artists, playlist details, search results/empty state, now playing, settings, and connection. Clicked play/pause and next; the current track, queue highlight, and footer updated.

Live OpenSubsonic server access and streaming were not tested against a user server. HTTP behavior was checked against a local mock server. Clipboard shortcut injection through the desktop automation tool did not produce reliable modifier-key behavior, so paste/select-all are implemented but not counted as manually verified. Window resizing was not conclusively verified through the automation tool.

The release was left open in demo mode. Demo controls do not play copyrighted music or require a server.
# Validation — 2026-12-26 UI/UX remediation

Implementation details and outstanding acceptance: [docs/UI_UX_REMEDIATION.md](docs/UI_UX_REMEDIATION.md).

- `cargo fmt --check`: passed.
- `cargo clippy --locked --offline --all-targets -- -D warnings`: passed. Existing incremental-cache hard-link and dependency future-compatibility notices remain.
- `cargo test --locked --offline -p muscx_app -p muscx-core`: 52 passed, four opt-in desktop tests skipped in the ordinary run.
- The native Windows controller test was also run explicitly with `--ignored --test-threads=1`: passed. It includes rejected playlist-write draft retention, queue occurrence preservation during ordering, adaptive panel reset, and existing account/request/playback boundaries.
- Release compilation passed using `cargo rustc --release --locked --offline --target-dir outputs/desktop-build -p muscx_app --bin muscx_app -- -o C:\Users\Manicharan\Projects\muscx_app\outputs\ui-ux-build\muscx_app.exe`. The separate path avoids the executable lock held by the earlier running test app. Rustc emitted expected explicit-output-path warnings. Final executable: `outputs/ui-ux-build/muscx_app.exe`.
- Opened an intermediate release in `--demo` mode with an isolated state directory. Inspected Home, the footer, album details, anchored track menus and menu arrow navigation at approximately 1440 × 960. Track rows stayed in place when the menu opened.
- Runtime inspection caught a key-press/key-release double activation problem. Source investigation confirmed GPUI's built-in key-release click; the shared controls and popover activation were corrected, compiled and checked. Final interactive retesting was stopped by the user's physical Escape key; no further Computer Use was performed afterward.
- Requested the live Windows accessibility tree. It still exposed native window controls only. Content-level Narrator support remains an open framework integration blocker, as documented in the remediation report.
- The final release was launched in isolated demo mode. Its final visual acceptance, minimum-width/DPI checks, real-server playlist writes/reconnect, drag-and-drop, physical-device handoff, and performance capture were not completed. The profiling script was added but no measured performance improvement is claimed.

No user server playlists, favorites or credentials were modified during validation. Demo playback remained paused and no music was downloaded or played. Existing unrelated working-tree changes were retained.

---



---

# Validation — 2026-12-27 monochrome controls and resumed UI checks

- Kept active icons white, removed borders from shared buttons, replaced the corner marks with small centered white mode/panel indicators, and used circular hover backgrounds. Favorites use a filled white heart. Mouse focus no longer leaves outlines on icons or song rows; keyboard focus uses a quiet background highlight.
- Space toggles playback once even when a playback control has focus. The capture handler suppresses the focused control's Space-release click and ignores held-key repeats. In the running app, Space started and paused the silent demo with Repeat focused without changing Repeat mode. Typing Space in the search field inserted a space and left playback paused.
- Tested at 1024 × 680 using `--demo --window-size=1024x680` with an isolated state directory. Home, album/playlist headers, compact search songs, Settings and the footer fit. The Continue listening title is readable. A lower-edge track popover remained inside the window without moving the track list.
- The narrow queue opens as a drawer. Clicking its content keeps it open; clicking outside closes it. The footer remains available. Standard-width anchored menu keyboard activation/dismissal/focus return was also verified.
- Created a demo playlist, renamed another demo playlist, used Add to playlist, dragged another song to the sidebar playlist and verified both added songs. Dragging a song to the footer queue produced success feedback and left playback paused. Selection/reordering/Undo had already passed the standard-width walkthrough. These are local demo checks, not live-server interoperability or reconnect acceptance.
- Fixed dialog text-event handling and retained the draft list's row height so the editor scrolls instead of collapsing its songs. At minimum height, all five demo rows retain their height and scrolling reveals Save/Cancel. Escape closes the editor and returns focus. Custom text inputs and the dialog boundary controls now register their stored focus handles as Tab stops; the final build verified a single Tab moves from Name to Description.
- ReplayGain opened an explicit choice menu; Down then Enter selected Track gain, updated the label, closed the menu once and returned focus. Stable action tooltips avoid stale on/off wording; visibly labeled buttons no longer show duplicate value tooltips.
- Final source: formatting and strict all-target Clippy passed. Core/desktop tests: 52 passed, four opt-in desktop tests skipped in the ordinary run. The native Windows controller integration was explicitly rerun and passed. The optimized release was rebuilt at `outputs/ui-ux-build/muscx_app.exe` using the command in the preceding UI/UX entry. Existing dependency future-compatibility and incremental hard-link notices remain.
- Closed only the isolated test windows. A separately running user app was left untouched. No user server playlists, favorites, credentials, Windows sound output or system volume were changed. Demo transport controls were exercised silently; no user music was fetched or played.

Two short process-counter baselines were captured on the small demo before the final focus-handle/tooltip-only adjustments. Exact executable identity and one-second samples are retained in `outputs/ui-ux-paused-visible.json` and `outputs/ui-ux-paused-minimized.json`. CPU is expressed as a percentage of one logical core, not whole-machine utilization. These are single-run observations, not performance budgets or evidence of a performance improvement.

| Scenario | Sample duration | CPU, one core | Peak sampled working set | Peak sampled private memory |
| --- | --- | --- | --- | --- |
| Paused, visible | 15.20 s | 1.65% | 75.5 MiB | 83.6 MiB |
| Paused, minimized | 15.21 s | 1.03% | 75.4 MiB | 83.6 MiB |

Narrator/content accessibility, 125/150/200% DPI and multilingual/IME/paste acceptance, a large real library and slow/disconnected server matrix, live playlist writes/reconnect, physical-device handoff, and end-to-end frame-time profiling remain open. See [docs/UI_UX_REMEDIATION.md](docs/UI_UX_REMEDIATION.md).


---

# Validation — 2026-12-27 playlist details and ellipses follow-up

- Replaced hard clipping on constrained titles/metadata with single-line ellipses. Artist links retain bounded widths, visibility, and navigation. Verified visible ellipses on narrow library labels, playlist/album names and artist credits at 1024 × 680; short artist credits remain visible in song rows, cards, the sidebar and footer.
- Playlist entries now fill their available row width. Clicked the far-right end of the main playlist index row (well beyond the short title) and opened its details. Also verified a click beyond the title near the right edge of the sidebar row in the optimized 1440 × 960 app. Panel padding remains outside the row.
- Removed the standalone Edit playlist button and the old track draft/reorder/delete editor. The playlist three-dot menu opens Edit details with cover preview, Name, multiline Description and Save. No Make private control is present. The dialog fits both tested window sizes.
- In isolated demo mode, changed the name, used Tab to focus Description, inserted a line break and text, and saved. The header displayed both updated values. Escape dismisses the dialog. Description text wraps and unfocused inputs show the beginning of their text.
- The playlist track menu exposes Remove from this playlist. Removing its first occurrence updated the visible tracks, cover collage, count and duration from five songs to four; the active footer song, paused position and favorite stayed unchanged. Filtering/sorting retain the source playlist indices, including duplicate song IDs. Fresh server order is checked before index-based removal; this check is not an atomic protocol transaction.
- `cargo fmt --all -- --check`, strict all-target Clippy, and `git diff --check`: passed. Core/desktop tests: 54 passed, four opt-in desktop tests skipped in the ordinary run. The native controller test was explicitly run and passed, including rejected-removal preservation, contextual menu actions, playback/favorites preservation, and multiline Unicode metadata edits without changing playlist contents, ownership or visibility.
- Optimized release build passed using the explicit output command recorded above; final executable: `outputs/ui-ux-build/muscx_app.exe`. Inspected that build at 1440 × 960, including the full-width sidebar row, playlist action menu, visible artist metadata, and simplified dialog. Existing incremental hard-link and dependency future-compatibility notices remain.
- Closed only the isolated debug/release test apps. The separately running installed app was left untouched. These checks used local demo data; no real server playlist, favorites, credentials or system audio settings were changed. Live-server writes/reconnect and the broader acceptance gaps in the remediation report remain unverified.


---

# Validation — 2026-12-27 terminal startup Unicode crash

- Confirmed PowerShell resolves `muscx_app` to `C:\Users\Manicharan\.cargo\bin\muscx_app.exe`. Its application log showed repeated startup panics. Reproduced the failure in a debug build using an isolated copy of local startup state, with server queue writes disabled in that copy. The process exited with `-1073740791`.
- Opt-in Rust diagnostics identified `gpui-0.2.2/src/platform/windows/direct_write.rs:595`: byte index 3 split a Unicode hyphen. GPUI's plain-text layout measurement captures mutable font runs, truncates them for ellipses, then reuses those shortened runs against the original text during another width measurement.
- Added `label.rs` for plain app labels. Each measurement starts with runs matching the original UTF-8 text, then applies truncation locally. Ellipses, inherited typography, wrapping, line clamps and alignment remain supported. Artist credits use natural inline widths again. No dependency cache was modified.
- Persistent diagnostics now record the panic's source location without its payload. Setting `MUSCX_DEBUG_PANICS=1` opts into Rust's normal console panic/backtrace output; that output is excluded from the persistent event log.
- Native Unicode regression test passed: the same measurement closure is reused at narrow and wide widths for Unicode hyphens, emoji, CJK, Tamil, Hindi, combining marks and multiline descriptions. Wider remeasurement restores the complete original text. The native controller test also passed; the ordinary core/desktop suite passed 54 tests, with five opt-in tests ignored. Formatting and strict all-target Clippy passed.
- The repaired debug build connected to the existing library, restored the paused footer/queue, displayed artwork and ellipses, and remained open without a new panic or stderr output. This check used copied startup state and did not play audio or edit a server playlist. The diagnostic app was then closed.
- Optimized release compilation passed. Backed up the old terminal executable to `outputs/terminal-startup-backup/muscx_app-before-unicode-fix.exe`, updated `.cargo/bin/muscx_app.exe`, and verified its SHA-256 matches `target/release/muscx_app.exe`. The previous linked build at `outputs/ui-ux-build/muscx_app.exe` was also updated.
- Launched the executable returned by PowerShell `Get-Command muscx_app` with normal saved state and no demo override. It stayed running, reconnected to the existing library and rendered Home, history, natural artist credits, ellipses and the paused player. No new startup panic or stderr output was recorded. Left the repaired installed app open.
