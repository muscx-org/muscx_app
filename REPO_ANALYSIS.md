# Repository analysis — 2026-12-23

## Remediation update

The findings below describe the original review snapshot. The seven correctness issues have since been addressed:

- Real Media3 playback replaces Android's timer simulation. Both clients prepare incoming audio paused and verify loading/seek before acknowledging; playback begins only after the relay commits ownership. Failures and timeouts retain a paused source, with an explicit local retry.
- Account epochs, cancellation scopes and transfer identities discard stale Android and desktop results. Android retains its controller through rotation, disconnects on account changes, and checks ordered playlist IDs before indexed removal.
- Relay-assigned revisions, explicit claim acknowledgements and transactional transfer IDs coordinate playback ownership. Pending or inactive clients cannot automatically save their queue. Queue writes are serialized and superseded writes are skipped; coordinated handoffs drain earlier source writes.
- Relay registration and cleanup identify individual connections. Bounded queues, payload/peer limits, deadlines and slow-peer disconnects replace unbounded buffering. Desktop transport has bounded channels and deterministic socket shutdown.

Typed UniFFI events, generated-language runtime checks, optional core HTTP/artwork features, desktop-local presentation types, workspace documentation and Android build exclusions were also added. Repeated Android layouts now share Compose components, following the attached `muscx_android` project and installed reference app.

Current verification and remaining limits are recorded at the top of [VALIDATION.md](VALIDATION.md). OpenSubsonic offers no atomic queue compare-and-swap: a request already sent before an unrelated takeover or network partition cannot be recalled. Android must be visible to accept autoplay handoff; a background target rejects it explicitly. Physical-device acceptance and an iOS application remain outside the verified result.

## Original review snapshot

The workspace split is a useful foundation: the desktop UI remains native GPUI, while networking, models, artwork and the handoff protocol are shared with mobile through UniFFI. The main unfinished work is playback lifecycle and cross-device coordination. Compiling successfully does not yet establish reliable handoff.

This review covers the current filesystem snapshot. There is no `.git` directory in this checkout, so changes could not be compared against a previous commit. Application source was not modified.

## Crate responsibilities

| Crate | Current responsibility | Assessment |
| --- | --- | --- |
| `muscx-core` | OpenSubsonic HTTP client, catalog, queue, session data, artwork, sharing, Connect protocol | Sensible reusable boundary; 27 unit tests, including local HTTP fixtures. Playback ownership still needs stronger coordination. |
| `muscx-desktop` / `muscx_app` | GPUI UI, native credentials, libmpv, WebSocket transport | Platform code is separated appropriately. App state, transport and asynchronous transfer completion need lifecycle guards. |
| `muscx-ffi` | Typed Kotlin/Swift records and client methods, JSON bridge for Connect | Thin wrapper is appropriate. No crate tests currently exercise its public API or generated-language interoperability. |
| `muscx-relay` | Axum/Tokio rooms, discovery and message routing | Working routing skeleton with one unit test. Registration lifetime, state ordering and slow-client handling need work. |

`android-native` has a Compose application and generated Rust bindings, but playback remains a simulation. `ios-native` contains generated Swift bindings and headers; it does not yet contain an iOS application target.

## Findings, in priority order

### 1. High: handoff can report success without usable playback

- Android `playTracks()` only updates UI state and starts a timer; `startTimer()` advances the position by 500 milliseconds. `MuscxPlaybackService.mediaSession` is never initialized. There is no actual Android audio engine wired into this path.
- Android acknowledges incoming transfers immediately after that simulated start.
- Desktop also acknowledges after calling `start_current_at()`, which returns `()` and can return early when loading libmpv or starting a stream fails. The caller still sends `TransferAck` and replaces the error with a success toast. Later asynchronous stream errors also occur after acknowledgement.
- The source pauses when sending and only displays transfer failures; it has no timeout or recovery state. The core changes ownership before acceptance and retains the failed target after `TransferFailed`.

Result: a desktop-to-Android handoff can silence playback while both interfaces report success. A desktop target with unavailable libmpv has a similar false-success path.

Fix: make transfer acceptance depend on an initialized playback engine and a successful load/seek result. Track a pending transfer with its source snapshot, target, timeout and explicit failure behavior. Restore ownership on failure and give the user a clear retry/resume action.

Evidence: `android-native/app/src/main/java/com/muscx/player/MuscxViewModel.kt:725,895,921`; `MuscxPlaybackService.kt:14`; `crates/muscx-desktop/src/app.rs:881,1087,1162,1023`; `crates/muscx-core/src/connect.rs:270,343`. A diagnostic probe reproduced ownership remaining on the failed target.

### 2. High: Android requests can survive sign-out and server switching

Android requests capture a `MuscxClient`, perform work on `Dispatchers.IO`, then apply the result without checking that the active account still matches. `signOut()` cancels the timer, but does not invalidate outstanding library, album, playlist or transfer requests. A late connection result can assign `client = c` after sign-out. A late transfer can repopulate the queue and start its timer.

Successful server switching also retains the previous queue, position, track cache and several selections/overrides. Track IDs are scoped to a server, so cached entries from another server must not be reused for incoming handoff lookups.

Fix: use an account generation identifier, discard results from older generations, reset server-scoped state on successful switching, and cancel the entire coroutine scope on disposal. The desktop's existing epoch handling is a useful model.

Evidence: `android-native/app/src/main/java/com/muscx/player/MuscxViewModel.kt:139,176,212,242,866,948`; desktop epoch guard at `crates/muscx-desktop/src/app.rs:689`.

### 3. High: Connect does not yet enforce one active playback owner

Each device increments its own revision. Equal revisions with different owners are accepted because incoming states are rejected only when strictly older. The relay stores incoming states without comparing revisions or validating ownership. Desktop does not publish live state updates and ignores `RemoteStateUpdated`; Android does not publish or consume that event in its bridge either. Playback actions are not gated on current ownership.

Diagnostic probes reproduced two independent clients accepting conflicting owners at the same revision, and a relay snapshot regressing from revision 10 to revision 1. Newly registering devices receive that regressed snapshot.

Fix: define an authoritative ordering/ownership rule, correlate acknowledgements with pending transfers, and integrate ownership transitions with actual playback. Publishing state and applying remote ownership must be part of normal player actions.

Evidence: `crates/muscx-core/src/connect.rs:258,301,315`; `crates/muscx-relay/src/main.rs:229,250`; `crates/muscx-desktop/src/app.rs:1005`; `android-native/app/src/main/java/com/muscx/player/ConnectBridge.kt:198`.

### 4. Medium: older asynchronous transfers can replace newer ones

Revision validation happens when a message arrives, before missing tracks are fetched. Once that work finishes, desktop's `Reply::TransferTracks` and Android's transfer coroutine replace the queue without checking that this transfer is still current. A slow earlier transfer can therefore overwrite a newer transfer or subsequent local playback.

Fix: attach a transfer generation/revision to completion work and accept the result only while that transfer remains pending. Invalidate it on a new transfer, local queue replacement, account change or disconnect.

Evidence: `crates/muscx-desktop/src/app.rs:881,1196,1244`; `android-native/app/src/main/java/com/muscx/player/MuscxViewModel.kt:866`.

### 5. Medium: relay registration can leave ghost devices or remove a replacement connection

Registering another device ID on the same socket inserts a second peer without removing the first. Disconnect cleanup remembers only the latest ID. Registering the same ID from a second socket replaces the entry, but cleanup of the original socket unconditionally removes that ID, including the replacement connection.

Fix: bind registration to a connection identifier, define whether re-registration is allowed, and remove a peer only if the stored connection still matches the closing socket.

Evidence: `crates/muscx-relay/src/main.rs:160,201`. A diagnostic probe reproduced two peer entries after the same connection registered two IDs.

### 6. Medium: desktop transport lacks deterministic shutdown

`ConnectClient` has no shutdown handle or `Drop` implementation. When its sender is dropped, `while let Ok(msg) = out_rx.try_recv()` stops draining, but the surrounding socket loop continues through read timeouts. If the relay stays idle, the thread and registered peer can remain alive. Replacing a relay connection can therefore retain the old connection.

Fix: handle channel disconnection explicitly, send a WebSocket close frame, and exit the worker. Add connection/handshake and write deadlines as well as the existing read timeout.

Evidence: `crates/muscx-desktop/src/connect_client.rs:17,51`; `crates/muscx-desktop/src/app.rs:1155`.

### 7. Medium: an inactive source can overwrite the active device's saved queue

Desktop saves its local queue on shutdown whenever a nonempty queue and server exist, regardless of Connect ownership. After handing off, that queue and position remain on the old device. Closing it later can overwrite a more recent queue saved by the target. Independently spawned queue saves can also complete out of order.

Fix: serialize/coalesce saves per account and restrict automatic persistence to the current owner. Define how manual save interacts with ownership. This should follow the ownership work above.

Evidence: `crates/muscx-desktop/src/main.rs:117`; `crates/muscx-desktop/src/app.rs:1277,1300`.

## Additional improvements

- Relay outbound queues are unbounded. Use bounded queues, a slow-peer disconnect policy, and explicit limits for queue payloads, peers and pending registrations before exposing the relay to sustained use. The current default bind address is loopback and the global token is optional.
- The relay imports only the Connect protocol but still depends on the HTTP client and image decoders through `muscx-core`; `cargo tree` confirms both `reqwest` and `image` in its dependency tree. Feature-gate those modules or extract a small protocol crate if relay build size/time becomes a concern. The FFI dependency graph excludes GPUI.
- Consider exporting typed UniFFI Connect events instead of manually building and parsing event JSON in Rust and Kotlin. Keep JSON for the WebSocket wire format, and add a generated-binding smoke test so event-field changes are checked across the boundary.
- Android's repeat-one and shuffle settings are not applied by its timer-driven `nextTrack()` path. Implement these against the real playback controller rather than expanding the simulated player.
- Android playlist removal sends the displayed index directly. Refresh and compare the ordered track IDs before removing so changes from another client do not remove a different track. This is a consistency check, not an atomic server transaction.
- Keep presentation types such as `Page` in the desktop crate if they are not shared domain concepts. `ui.rs` is roughly 154 KB and `app.rs` roughly 57 KB; shared components and a dedicated playback/handoff coordinator would make integration tests easier.
- Update documentation for the workspace. Root `default-members` includes only desktop, so the README's plain `cargo test` skips the core and relay suites. Architecture paths still call the implemented FFI/relay targets planned and refer to `android/`, `ios/`, and `relay/` rather than current directories.
- Extend `.gitignore` before adding version control: Android `.gradle/`, build outputs and `local.properties` are not excluded. Decide deliberately whether generated bindings and native libraries should be checked in or regenerated.

## Validation

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo test --workspace --all-targets --locked --offline` | Passed: core 27, relay 1, desktop 3; 2 opt-in desktop integrations ignored; FFI 0 tests |
| `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` | Passed |
| `cargo build --workspace --release --locked --offline` | Passed for all four workspace crates |
| Four isolated diagnostic probes | All reproduced the behaviors described above |

The probes are under ignored `target/repo-review/`; they use an unchanged copy of relay source and the real shared core. Their passing assertions demonstrate current defects, not desired behavior. Reproduce with `cargo test --manifest-path target/repo-review/Cargo.toml --offline --target-dir target review_probes`.

Existing incremental-cache hard-link warnings and the `proc-macro-error2` future-compatibility notice remain. Android/iOS builds, generated-binding runtime interoperability, native UI interaction, credential-vault access, real audio and live two-device handoff were not exercised in this review.

Recommended implementation order: real Android playback and truthful transfer completion; account/transfer lifecycle isolation; authoritative ownership and ordered persistence; relay/transport cleanup; generated-binding and end-to-end handoff tests.
