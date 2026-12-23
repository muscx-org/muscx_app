# Architecture

`muscx` is a Cargo workspace with native desktop and Android shells. The existing `muscx_android` project supplies the Android visual reference; its runtime and credentials are separate.

| Target | Implementation |
| --- | --- |
| `crates/muscx-core` | Catalog, OpenSubsonic client, queue, session data, artwork, sharing and transport-independent Connect messages/state machine |
| `crates/muscx-desktop` | GPUI views, native credentials, libmpv, cancellable WebSocket worker and ordered queue writes |
| `crates/muscx-ffi` | UniFFI client, typed Connect events and Kotlin/Swift generation |
| `crates/muscx-relay` | Axum/Tokio room coordinator with bounded outbound queues, connection IDs, message/room/peer limits and transfer deadlines |
| `android-native` | Compose UI, account-scoped coroutines, Keystore-backed saved sign-in, Media3 ExoPlayer/MediaSessionService and OkHttp Connect transport |
| `ios-native` | Generated Swift bindings; an application shell is not implemented |

Core defaults enable `client` (HTTP and session restoration) and `artwork` (image decoding). The relay disables those default features and imports only the protocol/model/URL-sharing code. GPUI is absent from the mobile binding dependency graph. Desktop `Page` and search-view categories stay in the desktop crate.

## Ownership and handoff

The relay is authoritative for room revisions. Normal state updates are accepted only from the current owner against the latest revision. A user explicitly taking playback sends a claim with a unique ID. The relay broadcasts the committed state and returns the matching claim acknowledgement; the shell starts only after that acknowledgement.

1. The source pauses and invalidates queued saves. Already-running saves finish before the transfer is sent.
2. The relay checks the owner, revision, queue and target connection. It retains paused source ownership and sends a preparation request to the target.
3. The target resolves missing tracks using its own account, prepares audio while paused, and verifies the requested file/index/seek position. Account or playback changes invalidate late preparation results.
4. The target acknowledges readiness for that transaction. The relay checks the ID, target identity, exact connection and deadline, commits a new revision with target ownership, and broadcasts the result.
5. The target starts only after that commit. The source remains paused and cannot automatically persist its stale queue.

Failure, cancellation, superseding local playback, disconnect or a 30-second deadline cancels preparation. A late acknowledgement cannot commit a cancelled transfer. Failures stay paused and offer an explicit Play/retry path. Reconnection resets revision synchronization before writes are allowed. An inactive device retains its last known remote ownership across disconnection so closing it does not implicitly save an obsolete queue.

No server credentials or stream URLs are included in Connect messages. Room membership assumes clients use the same music server and account. Remote deployments should terminate TLS and configure the relay token.

## Platform lifecycle

Desktop keeps blocking HTTP work off the GPUI thread and discards replies from previous account epochs. A staged incoming transfer additionally checks its transfer ID and current revision. libmpv readiness uses file-loaded events, the matching stream path and a confirmed seek position; immediate command errors and load deadlines produce transfer failure rather than success.

Android owns audio in a foreground `MediaSessionService`; its controller survives Activity recreation through a retained ViewModel. Position, shuffle, repeat, pause, seek and OS media controls use the actual Media3 player. Account requests use a replaceable child coroutine scope plus generation checks around native I/O. Switching/sign-out clears caches, playback and relay state. Disposal cancels the complete scope.

Queue writes are serialized and superseded snapshots are skipped. The shared OpenSubsonic server exposes no atomic queue ownership compare-and-swap: requests already sent before an unrelated takeover/network partition cannot be unsent. Coordinated handoff explicitly drains source writes before commit.

## Validation paths

Run workspace formatting, tests, strict Clippy and release builds as described in README. Relay tests include a real WebSocket transfer round trip. FFI tests exercise the exported API and typed events. Android JVM tests cover account changes during blocking native work; instrumentation checks binding loading and real paused-load/seek/play behavior through the service. Optional desktop tests cover libmpv and the native credential vault.

`scripts/dev/mock-subsonic.py` provides a localhost-only synthetic library, bundled artwork and generated silent WAV for repeatable emulator checks without accessing a real account.
