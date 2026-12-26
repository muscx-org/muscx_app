# muscx-desktop release readiness review

Implementation follow-up: [DESKTOP_RELEASE_REMEDIATION.md](DESKTOP_RELEASE_REMEDIATION.md). The findings below are the original review snapshot; current status and fresh verification are tracked in that follow-up.

Reviewed 2026-12-25 (local time), at HEAD `a76dd83` plus the existing working tree. **Verdict: release candidate; not ready to label stable.**

Scope: `crates/muscx-desktop`, the shared core used by desktop, desktop Connect transport, CI and distribution documentation. The Cargo package is named `muscx_app`. Existing Android changes were left untouched. This is a source review with automated checks and isolated synthetic probes; it is not an exhaustive runtime certification. No live music account was accessed, and no protected music was fetched or played.

The older `STABLE_RELEASE_REVIEW.md` should not be used as the current checklist: this checkout has a Git repository, a project LICENSE, LGPL metadata, CI, album pagination, and a paged core search API. Several older desktop findings remain, and this review identifies additional ones.

**User-reported symptom: playback stops after some tracks. Finding 8 now includes a reproduced normal-EOF stall that fits this symptom, even with accurate duration metadata. Prioritize it alongside findings 1–5.** The user's actual server session was not captured, so this does not establish that every observed stop has the same cause.

Priority definitions: **P1** = correctness/reliability work I would require before stable; **P2** = important functional or quality deficit to fix or explicitly constrain in the release scope; **P3** = polish or maintainability work. A distribution/validation gate records missing evidence rather than claiming a reproduced defect.

## P1: fix before stable

### 1. A pending audio load can restart after another device takes ownership

**Source-confirmed; full two-device runtime reproduction outstanding.** While this desktop owns playback, start loading a slow stream. If another device claims playback, `RemoteStateUpdated` pauses this desktop but leaves an ordinary `audio_load` intact. When loading completes, `poll_audio_load()` uses the captured `autoplay` flag and calls `set_playing_local(true)` without rechecking ownership. Both devices can consequently play.

The special incoming-handoff cancellation does not cover this ordinary local load. Cancel/revoke all pending autoplay work when ownership changes, and validate the current playback generation and owner immediately before unpausing. Test a takeover between `loadfile`, file-loaded, seek completion and autoplay.

Evidence: [app.rs:1124](crates/muscx-desktop/src/app.rs#L1124), [app.rs:1215](crates/muscx-desktop/src/app.rs#L1215), [app.rs:1411](crates/muscx-desktop/src/app.rs#L1411), [app.rs:1470](crates/muscx-desktop/src/app.rs#L1470).

### 2. Changing music accounts does not detach the old Connect room

**Source-confirmed.** `connect()` invalidates HTTP replies and incoming work, but does not close/reset the relay transport, room ownership or device list. Successful library loading replaces the music server while retaining that Connect session. Transfers from account A can therefore resolve track IDs against account B; coincident IDs may identify different songs. Automatic relay restoration is also independent of restored music-account identity.

Reset/re-pair Connect on a committed account change and bind a room to a suitable account/library identity. Clear account-specific navigation, search and selection state at the same boundary. Do not transmit music-server credentials in the protocol.

Evidence: [app.rs:646](crates/muscx-desktop/src/app.rs#L646), [app.rs:780](crates/muscx-desktop/src/app.rs#L780), [app.rs:1561](crates/muscx-desktop/src/app.rs#L1561); `demo()` at line 699 shows a more complete relay reset.

### 3. An old queue restore can replace newer playback

**Source-confirmed.** `load_remote_queue()` has only the account epoch guard. `Reply::QueueLoaded` unconditionally replaces the queue and loads its current item paused. Starting another album, clearing the queue, or requesting a newer restore does not invalidate the older request. An inactive desktop's restore can also reach `start_current_at()` and claim ownership, despite being a paused queue restore.

Give playback/queue replacements operation generations. Apply a restore only if its generation remains current, and define whether restoring a paused queue should take ownership. Test delayed responses and multiple restores within one account.

Evidence: [app.rs:939](crates/muscx-desktop/src/app.rs#L939), [app.rs:1282](crates/muscx-desktop/src/app.rs#L1282), [app.rs:1713](crates/muscx-desktop/src/app.rs#L1713).

### 4. Track tables copy the entire collection once per row

**Source-confirmed; frame times and peak memory not benchmarked.** Both track-table renderers execute `tracks.to_vec()` inside the per-row iterator to capture click handlers. Rendering N tracks creates N complete copies: 2,000 rows imply approximately four million Track clones, including owned metadata. Each click makes another collection copy. Playback progress causes periodic full view notifications.

Share one immutable collection snapshot between handlers, or resolve the collection/index when clicked. This allocation pattern should be removed before exposing normal large playlists.

Evidence: [ui.rs:1540](crates/muscx-desktop/src/ui.rs#L1540), [ui.rs:1759](crates/muscx-desktop/src/ui.rs#L1759), [app.rs:1238](crates/muscx-desktop/src/app.rs#L1238).

### 5. Relay event overflow can permanently strand the UI on Connected

**Reproduced with the actual transport module in an isolated localhost probe.** When `events.try_send(Message(...))` encounters a full channel, the worker exits. Its final `Disconnected` notification uses the same full channel and can also be dropped. The UI drains events with `while let Ok(...)`, ignoring receiver disconnection. It retains `connect_connected = true` and the dead client, so automatic reconnect never starts.

The probe uses capacity 1 to deterministically reach the same path as the production capacity of 64. It observed Connected followed by a disconnected receiver, without a Disconnected event. This is a transport reproduction, not a UI load benchmark.

Treat receiver closure as a disconnect, or use a reliable terminal status channel/shared worker state. Test a stalled UI/event burst at production capacity and verify ownership cleanup and retry.

Evidence: [connect_client.rs:136](crates/muscx-desktop/src/connect_client.rs#L136), [connect_client.rs:162](crates/muscx-desktop/src/connect_client.rs#L162), [app.rs:1082](crates/muscx-desktop/src/app.rs#L1082).

### 6. Favorites, saved collections and preferences disappear on restart

**Source-confirmed and documented.** Favorites only mutate a HashSet. The desktop neither retrieves server stars nor invokes the core favorite-write API. Saved collections, volume/mute, ReplayGain, format, density, sorting/view preferences and panel proportions are also memory-only. A visible save/favorite action therefore does not produce durable user state.

Persist versioned preferences atomically and scope collection state by account. Initialize/synchronize favorites with visible failure/retry behavior, or clearly define and durably store local favorites. Test restart, failed writes, migration and accounts with overlapping IDs.

Evidence: [app.rs:1809](crates/muscx-desktop/src/app.rs#L1809), [ui.rs:2086](crates/muscx-desktop/src/ui.rs#L2086), [ui.rs:3258](crates/muscx-desktop/src/ui.rs#L3258), [layout.rs:25](crates/muscx-desktop/src/layout.rs#L25). Core server favorite APIs already exist at `server.rs:381` and `:391`.

### 7. Queue durability does not cover clear, crashes or slow shutdown

**Source-confirmed.** Automatic saves occur on Pause and normal window close. There is no local checkpoint. `clear_queue()` does not save a clear, quiet saves skip empty queues, and the close snapshot returns None for an empty queue. Clearing and exiting can leave an old server queue available for restoration. Normal close waits only three seconds, ignores save errors/timeouts and then quits; network requests can take much longer.

Use a durable local queue checkpoint and explicit debounced server save/clear semantics, preserving ownership guards. Test clear/restart, process termination, offline pause, slow shutdown, and remote ownership. Avoid relying on a close-time network request as the only durability mechanism.

Evidence: [app.rs:1642](crates/muscx-desktop/src/app.rs#L1642), [app.rs:1663](crates/muscx-desktop/src/app.rs#L1663), [app.rs:1733](crates/muscx-desktop/src/app.rs#L1733), [app.rs:1814](crates/muscx-desktop/src/app.rs#L1814), [main.rs:108](crates/muscx-desktop/src/main.rs#L108).

### 8. Normal EOF can be missed, stalling the queue; metadata can also cut tracks short

**Normal-EOF stall reproduced using the actual audio wrapper and installed libmpv, with silent media/null output.** `Audio::poll_events()` drains normal `MPV_EVENT_END_FILE` events but only reports the error reason. The shell instead checks the transient `eof-reached` property every 250 ms and compares the last sampled position with server metadata. libmpv can finish/unload the file and clear that property between polls, leaving a position below the duration and no remaining completion signal. The queue then never advances and the UI can still consider itself playing.

The probe played the existing integration test's three-second silent WAV fixture with accurate three-second metadata. The file finished/unloaded, the last sampled position was **2.427189 seconds**, `eof-reached` was false, and the shell's completion predicate did not fire during six seconds of observation. This reproduces the engine/wrapper/polling failure path, not the entire GUI or the user's live stream. mpv explicitly documents that this property can clear immediately when playback enters idle: [mpv eof-reached property](https://mpv.io/manual/stable/#command-interface-eof-reached).

There is also a separate source-confirmed early-advance problem: `progress >= Track.duration` treats integer server metadata as authoritative completion time. Rounded-down/inaccurate durations can truncate tracks. Metadata also limits seek/load positions; with duration 0, ordinary `seek()` always clamps to 0. An engine error currently stops playback, with only a transient error toast, so errors are another possible cause of reported stops.

Deliver normal end-file completion as a durable event to the playback controller; associate it with the current load/playback generation so stop/replacement/stale events never advance the wrong queue. Advance exactly once on genuine completion, applying repeat/shuffle policy. Use engine duration/readiness for seeking and keep simulated time advancement specific to demo mode. Add a multi-track end-to-end regression test, including short/exact/rounded/missing metadata, errors, replacements, repeat and seek-to-end. A paused-load/seek test does not cover this defect.

Evidence: [audio.rs:185](crates/muscx-desktop/src/audio.rs#L185), [audio.rs:208](crates/muscx-desktop/src/audio.rs#L208), [app.rs:1238](crates/muscx-desktop/src/app.rs#L1238), [app.rs:1253](crates/muscx-desktop/src/app.rs#L1253), [app.rs:1314](crates/muscx-desktop/src/app.rs#L1314), [app.rs:1773](crates/muscx-desktop/src/app.rs#L1773). Probe: `outputs/desktop-eof-probe.rs`.

## P2: functional and reliability deficits

### 9. Adding to an empty queue leaves the footer unable to start playback

**Reproduced using the real Queue type.** Several UI actions push/extend/insert directly into `queue.tracks`. A default/cleared queue retains `current = None`, so `queue.now()` remains None and `toggle_play()` immediately returns. The user must open the queue and click a row to start it.

Centralize enqueue operations and establish a valid selected occurrence when adding to an empty queue, without forcing autoplay.

Evidence: [ui.rs:1621](crates/muscx-desktop/src/ui.rs#L1621), [ui.rs:2090](crates/muscx-desktop/src/ui.rs#L2090), [ui.rs:2159](crates/muscx-desktop/src/ui.rs#L2159), [app.rs:1733](crates/muscx-desktop/src/app.rs#L1733), [core/model.rs:652](crates/muscx-core/src/model.rs#L652).

### 10. Artist playback is limited to eight already-loaded songs

**Source-confirmed.** The artist page builds its playback collection using loaded album tracks and `.take(8)`. Both Play and Shuffle use that truncated collection. An artist may show no playable tracks until an album is opened; even after loading many albums it plays at most eight songs. The same eight tracks are labeled Popular without popularity data.

Resolve the artist's intended playback collection on demand; keep display limits separate from queue construction. Show meaningful progress, cancellation and failure states.

Evidence: [ui.rs:2203](crates/muscx-desktop/src/ui.rs#L2203), [ui.rs:2214](crates/muscx-desktop/src/ui.rs#L2214), [ui.rs:2311](crates/muscx-desktop/src/ui.rs#L2311).

### 11. Catalog/search are still capped, and startup is all-or-nothing

**Source-confirmed.** Album loading now paginates, but stops at 10,000 albums without a truncation indicator. It fetches all pages, then artists, then playlists before showing the connected library. A late failure discards the entire result. Desktop search still calls `search(query)`, returning at most 100 songs/albums/artists; no desktop continuation uses the newer paged API. Show all therefore means all returned results, not all server matches.

Load incrementally with explicit progress/retry/partial results, support search continuation and surface any deliberate catalog limits. Test collections above both boundaries and failure on a later page.

Evidence: [core/server.rs:227](crates/muscx-core/src/server.rs#L227), [core/server.rs:320](crates/muscx-core/src/server.rs#L320), [app.rs:1075](crates/muscx-desktop/src/app.rs#L1075), [ui.rs:2350](crates/muscx-desktop/src/ui.rs#L2350).

### 12. Collection views are eager; catalog merging also scales poorly

**Source-confirmed; performance magnitude unmeasured.** Album grids, sidebar collections and queue/track rows build the entire element collection. Artwork requests are visibility-aware and limited to four concurrent requests, but this does not virtualize rows. Core track ingestion and album merging repeatedly scan Vec collections for IDs.

Use virtual lists/grids and indexed catalog storage where appropriate. Profile startup, scroll frame times, allocations and memory with 1,000/10,000 tracks and large album libraries while playback is active. Fix finding 4 first.

Evidence: [ui.rs:1150](crates/muscx-desktop/src/ui.rs#L1150), [ui.rs:2644](crates/muscx-desktop/src/ui.rs#L2644), [core/model.rs:318](crates/muscx-core/src/model.rs#L318), [core/model.rs:375](crates/muscx-core/src/model.rs#L375).

### 13. Artwork/cache and response memory have no overall budget

**Source-confirmed.** `covers` and `cover_colors` accumulate without eviction. Artwork bodies are fully buffered before validation; JSON responses also have no application-level byte cap. The 64 MiB palette-decoder allocation limit does not bound retained image bytes, total GPUI image/texture memory or all later decoding.

Add response byte limits, decoded-dimension limits and an image cache with a measured byte budget and eviction. Test malformed/oversized images and a long browsing session. This is a resource-management finding, not a demonstrated exploit.

Evidence: [app.rs:128](crates/muscx-desktop/src/app.rs#L128), [app.rs:1021](crates/muscx-desktop/src/app.rs#L1021), [core/server.rs:204](crates/muscx-core/src/server.rs#L204), [core/server.rs:556](crates/muscx-core/src/server.rs#L556), [core/artwork.rs:85](crates/muscx-core/src/artwork.rs#L85).

### 14. Background requests are unbounded and stale work keeps running

**Source-confirmed.** Each `work()` creates an OS thread and replies through an unbounded channel. Epoch/query checks discard stale results but do not cancel network work. Album/playlist requests are not deduplicated while loading, so repeated navigation can issue duplicate requests. A single shared `busy` boolean is cleared by unrelated completions and does not accurately represent several concurrent loads.

Use bounded workers, request identities and per-resource loading state; cancel superseded searches/account work where possible. Verify rapid navigation, slow servers and reconnect storms.

Evidence: [app.rs:421](crates/muscx-desktop/src/app.rs#L421), [app.rs:545](crates/muscx-desktop/src/app.rs#L545), [app.rs:832](crates/muscx-desktop/src/app.rs#L832), [app.rs:1067](crates/muscx-desktop/src/app.rs#L1067).

### 15. Some failures are hidden or cannot be retried normally

**Source-confirmed.** Artist request IDs remain in `artist_requests` after failure, while `Reply::Artist` silently ignores Err. That artist will not reload in the same epoch. A missing album always renders Loading even after its request fails. General errors disappear after seven seconds with no error history or persistent retry state. Seek, volume and ReplayGain errors are often discarded.

Track loading/error/retry state by resource, remove failed dedup entries, and keep actionable errors visible. Test failure followed by network recovery without restarting/reconnecting the whole app.

Evidence: [app.rs:471](crates/muscx-desktop/src/app.rs#L471), [app.rs:752](crates/muscx-desktop/src/app.rs#L752), [app.rs:889](crates/muscx-desktop/src/app.rs#L889), [ui.rs:2006](crates/muscx-desktop/src/ui.rs#L2006), [app.rs:1786](crates/muscx-desktop/src/app.rs#L1786).

### 16. Pause/resume and paused queue edits have surprising behavior

**Source-confirmed.** Ordinary Resume reloads the remote stream, waits for readiness and seeks instead of unpausing the healthy engine. During loading `playing` remains false, so another toggle starts another load rather than cancelling pending autoplay. Remote Pause is ignored while loading because it checks `self.playing`. Removing the selected track always starts its replacement, including when the queue was paused.

Represent loading/paused/playing/buffering/error separately. Preserve pause intent across loads and queue edits; resume the existing engine when valid. Test Pause during loading and removal while paused.

Evidence: [app.rs:1306](crates/muscx-desktop/src/app.rs#L1306), [app.rs:1618](crates/muscx-desktop/src/app.rs#L1618), [app.rs:1733](crates/muscx-desktop/src/app.rs#L1733), [app.rs:1819](crates/muscx-desktop/src/app.rs#L1819).

### 17. Handoff preparation does serial network work against a short deadline

**Source-confirmed.** Missing tracks are fetched one by one. Newly fetched tracks are not added to the local lookup map during resolution, so repeated uncached IDs are fetched repeatedly. Network fetches can each wait 20 seconds, while the handoff protocol deadline is 30 seconds; audio preparation has its own 25-second deadline. Cancelled/superseded resolution keeps doing its network work even though its reply is later ignored.

Deduplicate fetches, use bounded concurrency/cancellation and retain queue occurrence order when rebuilding tracks. Apply one remaining-deadline budget throughout preparation. Test a cold-cache large queue and duplicate IDs.

Evidence: [app.rs:1561](crates/muscx-desktop/src/app.rs#L1561), [app.rs:1595](crates/muscx-desktop/src/app.rs#L1595), [app.rs:1420](crates/muscx-desktop/src/app.rs#L1420), [core/connect.rs:11](crates/muscx-core/src/connect.rs#L11).

### 18. Relay liveness and claim completion have no end-to-end timeout

**Source-confirmed design gap; a network-blackhole reproduction was not performed.** The worker sends periodic Ping but does not require Pong within a deadline. Read timeouts are retried indefinitely. A pending local claim has no shell timeout. A connection that stops delivering responses can therefore remain Connected with Play waiting for acknowledgement. Some state/ack/cancel sends also ignore a failed bounded send.

Add receive/heartbeat and claim deadlines, fail closed on control-delivery failure, and restore a clear retry path. Test a half-open socket and full outgoing queue.

Evidence: [connect_client.rs:128](crates/muscx-desktop/src/connect_client.rs#L128), [connect_client.rs:144](crates/muscx-desktop/src/connect_client.rs#L144), [app.rs:1282](crates/muscx-desktop/src/app.rs#L1282), [app.rs:1216](crates/muscx-desktop/src/app.rs#L1216).

### 19. Large queue saves construct very long GET URLs

**Measured construction; server/proxy rejection is deployment-dependent.** All save parameters are appended to a GET URL. A probe using 2,000 synthetic 32-character IDs produced a **72,138-byte URL** before current/position fields. This is a compatibility risk with request-target limits on servers/reverse proxies. The UI queue itself has no cap matching the Connect protocol's 2,000-track limit, so a locally playable queue may also be impossible to publish/transfer.

Use an appropriate supported request-body mechanism/capability path or a clearly enforced, tested limit with visible errors. Test the actual supported server/proxy combinations; do not silently truncate queues.

Evidence: [core/server.rs:178](crates/muscx-core/src/server.rs#L178), [core/server.rs:185](crates/muscx-core/src/server.rs#L185), [core/server.rs:486](crates/muscx-core/src/server.rs#L486), [core/connect.rs:12](crates/muscx-core/src/connect.rs#L12).

### 20. Typing in the relay URL field triggers global shortcuts

**Source-confirmed.** `keyboard()` checks focus on seven text fields but omits `relay_url_input`. Typing `s`, `r`, `q`, `p`, `l`, digits, `/` or Space there can toggle state, navigate away or steal focus instead of entering the URL normally.

Base shortcut suppression on text-input context or include every field. Test keyboard entry, paste, selection and IME for the relay field.

Evidence: [app.rs:1831](crates/muscx-desktop/src/app.rs#L1831), [ui.rs:3234](crates/muscx-desktop/src/ui.rs#L3234).

### 21. IME selection conversion is unsafe with mixed-width Unicode prefixes

**Source-level counterexample; native IME reproduction outstanding.** `replace_and_mark_text_in_range()` converts the new composition-relative UTF-16 selection against the entire edited content, then adds the insertion byte offset. The conversion must instead be relative to the inserted composition. For example, inserting ASCII `a` after an emoji prefix can yield a selection beyond the resulting string length; later slicing those selection positions can panic. The initial text-input example this was adapted from is not sufficient validation of the customized widget.

Extract/test the conversion logic for emoji/CJK/combining-mark prefixes and validate native Windows IME replacement/selection. Long input also clips without horizontal caret scrolling, making long URLs/API keys difficult to edit.

Evidence: [input.rs:360](crates/muscx-desktop/src/input.rs#L360), [input.rs:382](crates/muscx-desktop/src/input.rs#L382), [input.rs:493](crates/muscx-desktop/src/input.rs#L493), [input.rs:656](crates/muscx-desktop/src/input.rs#L656).

### 22. Keyboard accessibility is incomplete

**Source-confirmed structural gap; no screen-reader acceptance run.** Shared buttons, icon controls, links and rows are clickable Divs with mouse handlers and focus redirected to the application root. They do not establish individual focus targets, Tab traversal, visible keyboard focus or Enter/Space activation. Shortcut keys do not cover all actions, including connection-form and collection operations. Accessible control naming/roles need verification with the chosen GPUI/platform stack.

Implement a reusable focusable control layer and test keyboard-only connection, browsing, queue operations, errors and settings. Include high contrast, 125/150/200% scaling and screen-reader testing in acceptance.

Evidence: [ui.rs:325](crates/muscx-desktop/src/ui.rs#L325), [ui.rs:361](crates/muscx-desktop/src/ui.rs#L361), [ui.rs:383](crates/muscx-desktop/src/ui.rs#L383), [input.rs:283](crates/muscx-desktop/src/input.rs#L283).

### 23. Catalog data never refreshes after it has loaded

**Source-confirmed.** Albums/playlists are fetched only while their tracks are empty; successful artist requests remain deduplicated. No desktop catalog-refresh action updates populated collections. Home Refresh only rotates an in-memory array. Changes made in another client, including playlist edits, remain stale until reconnect/restart. Test connection also increments the live account epoch and invalidates work even though it does not commit an account switch.

Add explicit refresh/invalidation and per-resource freshness state. Keep connection testing side-effect-free for the active session. Test remote playlist edits and test-connection while an album is loading.

Evidence: [app.rs:421](crates/muscx-desktop/src/app.rs#L421), [app.rs:471](crates/muscx-desktop/src/app.rs#L471), [app.rs:646](crates/muscx-desktop/src/app.rs#L646), [ui.rs:1330](crates/muscx-desktop/src/ui.rs#L1330).

## Distribution and verification gates

### 24. No complete desktop release artifact/process exists in this checkout

**Gate.** The desktop deliverable is a bare EXE with an externally supplied libmpv runtime. There is no desktop installer/portable-bundle workflow, pinned audio-runtime acquisition/verification, application icon/version resource, upgrade/uninstall procedure, release checksum generation or desktop release instructions beyond building and launching. The toolchain/MSRV is not pinned/documented in Cargo metadata. Windows is the only platform with recorded validation.

Choose and state the first supported platform. Produce a reproducible portable bundle or installer, or a dependable explicit dependency-setup flow. Verify the artifact on a Windows machine without Rust, developer PATH entries or a preinstalled libmpv. Test non-ASCII paths and upgrades. Plan owner code-signing separately; it is not part of this review.

Evidence: [README.md](README.md), [desktop/Cargo.toml](crates/muscx-desktop/Cargo.toml), [audio.rs:46](crates/muscx-desktop/src/audio.rs#L46), [Cargo.toml](Cargo.toml), [.github/workflows/ci.yml](.github/workflows/ci.yml).

### 25. Audio TLS behavior depends on whichever libmpv build is found

**Gate; not a claim that the installed DLL bypassed TLS.** The loader accepts external libmpv builds, and initialization neither explicitly sets/checks `tls-verify` nor pins the runtime build. HTTP metadata uses reqwest, but playback uses a separate network stack. mpv documents a build-dependent exception to certificate-verification defaults: [mpv TLS options](https://mpv.io/manual/stable/#options-tls-verify).

Explicitly require and check verification for streaming, pin the supported runtime, and test invalid-certificate rejection in the shipped artifact. Test redirect/authentication and reverse-proxy behavior across metadata and playback. Do not infer stream TLS behavior from successful metadata requests.

Evidence: [audio.rs:46](crates/muscx-desktop/src/audio.rs#L46), [audio.rs:91](crates/muscx-desktop/src/audio.rs#L91), [app.rs:1339](crates/muscx-desktop/src/app.rs#L1339).

### 26. CI does not build or test the desktop

**Gate.** CI checks formatting across the workspace but only runs Clippy/tests for core and relay on Ubuntu. It has no Windows desktop build, desktop tests, FFI check, release artifact smoke test or native-runtime integration job. Local passes do not protect the main desktop product against future changes. There is no automated dependency-advisory gate; a fresh advisory scan was not performed in this review (`cargo-audit` is not installed).

Add Windows desktop check/test/Clippy/release-build jobs and a reproducible runtime integration path. Add a dependency audit with explicit triage rather than claiming zero vulnerabilities from a clean compiler run.

Evidence: [.github/workflows/ci.yml](.github/workflows/ci.yml).

### 27. Desktop controller tests and real acceptance evidence are missing

**Gate.** The desktop has six normally executed tests: three layout, two queue-writer and one transport-cleanup test. There are no tests of `Muscx` playback/account/request transitions in `app.rs`. Core/relay protocol tests do not exercise shell behavior such as findings 1–3 and 16. The opt-in audio test checks paused file load/path/readiness/seek using a silent WAV and null output; it does not prove audible streaming or end-to-end playback controls.

Required evidence: real supported servers/auth modes; audible playback/EOF/transcoding/ReplayGain; pause/resume/seek; duplicate and large queues; slow/offline/recovery; close/crash/restart; two-device takeover and reconnect; sleep/wake, output-device loss/change; minimum-size/high-DPI/multiple-monitor windows; keyboard/clipboard/IME; and clean-machine installation. Test only platforms advertised as supported, and publish that matrix.

Evidence: desktop source tests, [VALIDATION.md](VALIDATION.md), [audio.rs:235](crates/muscx-desktop/src/audio.rs#L235).

### 28. Distribution notices and support diagnostics need completion

**Gate/quality gap.** A project LGPL LICENSE now exists. The notices still refer to old `src/input.rs` and `assets/fonts/` paths. Android native notices do not establish provenance/license/source obligations for a future Windows audio bundle. Album artwork attribution describes its origin but does not document redistribution permission. This review does not determine legal compliance.

Inventory the actual shipped executable/assets/native runtime, retain applicable notices and source/provenance records, and correct paths. Add persistent, sanitized diagnostics: release uses the GUI subsystem, startup errors are mainly `eprintln!`/`expect`, and most runtime errors are transient toasts. Verify that diagnostic export excludes credentials and authenticated URLs. Include app/runtime version and actionable failure context.

Evidence: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), [main.rs:1](crates/muscx-desktop/src/main.rs#L1), [main.rs:80](crates/muscx-desktop/src/main.rs#L80), [main.rs:106](crates/muscx-desktop/src/main.rs#L106), [app.rs:746](crates/muscx-desktop/src/app.rs#L746).

## P3 and release-scope decisions

These are separate from the correctness blockers. Missing optional features need not prevent a narrowly defined stable release, but visible promises should match actual behavior.

- **Truthful Home labels:** Recents is the first twelve loaded newest albums, not listening history. Picked for you rotates the album list rather than using recommendations. Label them accordingly or implement the intended data source. Evidence: `ui.rs:1238`.
- **Incomplete browse entry points:** Songs clears search and opens an empty search page rather than listing songs. Playlists opens the first playlist rather than a playlist index. The sidebar provides access to collections, but those main entry points are misleading. Evidence: `ui.rs:1423`, `app.rs:1879`.
- **Duplicate occurrence highlighting:** detail track rows compare track ID with the current track, so repeated copies of a song all look current. The dedicated queue correctly compares occurrence index. Preserve that distinction throughout playback views. Evidence: `ui.rs:1758`, `ui.rs:2648`.
- **Settings labels/coverage:** Original (FLAC) actually requests raw/original media, which may be MP3/AAC/etc. Compact density changes the generic table while the detail table stays at 64 pixels. Make settings accurate and consistent. Evidence: `ui.rs:1545`, `ui.rs:1764`, `ui.rs:3251`.
- **Desktop integrations:** there is no OS media-key/system-now-playing integration, output-device selector or explicit sleep/device-change handling. Prioritize media keys and lifecycle reliability for a desktop music player; hardware acceptance remains necessary even when libmpv handles part of this.
- **Features absent from the desktop:** real server lyrics, scrobbling and playlist create/edit/delete are available partly in core but unwired in desktop. Offline downloads/cache and gapless playback are also absent. Either document them as outside the first release or implement and validate them if promised. Demo lyrics must remain clearly illustrative.
- **Controller/view coupling:** `app.rs` is 1,892 lines and `ui.rs` exceeds 3,000 lines, with direct queue mutations inside render callbacks. Extract playback/loading/account/persistence controllers and reusable controls to make the required state-transition tests practical. Refactoring alone is not a release acceptance criterion.
- **Dependency maintenance:** current commands report a `proc-macro-error2 2.0.1` future-incompatibility notice. Track the upstream/dependency update. Incremental-cache hard-link warnings are environmental build warnings, not demonstrated application failures.

## Verification performed

| Check | Current result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo test --workspace --all-features --locked --offline` | 46 passed, 3 ignored |
| `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` | Passed; cache/future-compatibility notices remain |
| Existing opt-in `audio::tests::libmpv_plays_pauses_and_seeks` | Passed using `C:\libmpv\libmpv-2.dll`, silent WAV, null output |
| `cargo build --release -p muscx_app --locked --offline` | Compilation/link produced a fresh 25,434,112-byte executable, but Cargo failed replacing `target/release/muscx_app.exe` with access denied (OS error 5), both inside and outside the sandbox. The command did not pass; the exact replacement-denial cause is unconfirmed. Fresh linked output was preserved as `outputs/muscx-desktop-release-review.exe` and inspected as x64 Windows GUI PE. |
| Actual Queue empty-enqueue probe | Confirmed `now() == None` after adding a track |
| Actual Connect transport full-event-channel probe | Confirmed missing disconnect event and closed receiver |
| Large save URL construction probe | 72,138 bytes for 2,000 synthetic 32-character IDs |
| Normal EOF using actual Audio wrapper + shell polling predicate | Reproduced missed completion with accurate duration; file unloaded, last position 2.427189 seconds, queue did not advance |

Probe source and executable are in ignored `outputs/desktop-review-probes.rs` and `outputs/desktop-review-probes.exe`. They use synthetic metadata and a localhost WebSocket; application source was not modified. They isolate findings 5, 9 and 19 rather than pretending to reproduce every UI interaction.

`outputs/desktop-eof-probe.rs` / `.exe` separately reproduce finding 8 using the existing silent audio-test fixture, actual `audio.rs`, null output and the shell's 250 ms completion predicate. The temporary silent fixture was removed after the probe. This probe adds completion coverage missing from the existing opt-in audio test.

Not performed: fresh desktop GUI walkthrough, live account access, audible streaming, clean-machine install, full two-device desktop runtime test, credential-vault integration rerun, dependency-advisory scan, Linux/macOS builds, performance benchmark or legal review. Historical validation was used only as context and is not represented as current coverage.

## Recommended work order

1. Reliable normal-EOF advancement, playback generation/ownership invariants and stale restore rejection; reliable transport termination.
2. Remove quadratic collection copying; centralize queue operations and cover empty/paused/duplicate cases.
3. Durable preferences/favorites/queue checkpoints; correct EOF and load/pause intent.
4. Incremental/refreshable catalog/search, bounded work/cache and recoverable errors.
5. Keyboard/IME/accessibility, a pinned Windows runtime bundle and desktop CI.
6. Run and record the real-server/hardware/clean-install acceptance matrix before changing the release label to stable.
