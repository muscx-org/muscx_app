# Rust workspace stable-release review

Implementation follow-up: see [workspace remediation and current acceptance gates](CRATES_RELEASE_REMEDIATION.md). The findings and probe results below describe the reviewed pre-fix snapshot.

Reviewed 2026-12-27 on Windows/MSVC, against HEAD `0922ef22da8470bb49ed420b6959744777a3908a` and the existing working-tree changes. The workspace contains `muscx-core`, `muscx-desktop` (Cargo package `muscx_app`), `muscx-ffi`, and `muscx-relay`.

**Verdict: do not label the current workspace stable.** It is suitable for a controlled release candidate after the correctness and distribution issues below are addressed. The shared-core architecture, bounded work, queue occurrence handling, persistence and test coverage are substantial improvements over the earlier review snapshots. Nevertheless, passing the default workspace checks currently misses reproducible defects and broken release paths.

This review covers the four Rust crates and their integration, Cargo configuration, CI, relay container and Windows packaging. Android/iOS build scripts and generated-binding integration were inspected as FFI consumers; this is not a new certification of either native application. Existing source edits were preserved. Characterization probes were added only to an isolated copy under `outputs/stable-review/source-probe`; production Rust files were not changed.

## Verdict by crate

| Crate | Assessment | Main remaining concern |
| --- | --- | --- |
| `muscx-core` | Closest to a release candidate; not ready as a stable reusable library | The declared client-only feature configuration does not compile. Supported-server behavior still needs release acceptance. |
| `muscx-desktop` / `muscx_app` | Release candidate with correctness fixes still required | Work rejection can release an unrelated mutation guard; queue reordering does not invalidate an old restore. Hardware, clean-machine and content accessibility acceptance remain incomplete. |
| `muscx-relay` | Usable for controlled testing; not ready for the documented stable distribution | The Docker file layout fails Cargo workspace loading, and critical direct replies can disappear under backpressure. |
| `muscx-ffi` | Experimental/mobile release candidate | Windows Rust tests pass, but they do not establish Kotlin/Swift ABI integration. Current track conversions omit new core metadata. Decide the supported API contract before freezing it. |

## Findings to resolve before stable

### 1. P1 — An unrelated rejected request unlocks an in-flight playlist mutation

**Evidence: source plus an isolated native GPUI controller reproduction.**

Every rejected worker submission emits the same untyped `Reply::WorkRejected` ([app.rs:1223](crates/muscx-desktop/src/app.rs#L1223)). Handling it clears `playlist_write_pending`, regardless of which operation was rejected ([app.rs:1553](crates/muscx-desktop/src/app.rs#L1553)). Playlist create/add/edit/remove methods use that flag to prevent overlapping writes ([library_editor.rs:405](crates/muscx-desktop/src/library_editor.rs#L405), [library_editor.rs:448](crates/muscx-desktop/src/library_editor.rs#L448), [library_editor.rs:523](crates/muscx-desktop/src/library_editor.rs#L523)).

Consequently, an accepted slow playlist write can still be running when a rejected cover/catalog/search read re-enables Save or Add. Retrying can submit another mutation, including duplicate additions or playlist creation. The same handler clears unrelated resource/loading state even though accepted requests remain in flight.

The probe sets an accepted-write state and injects the real rejection reply through the controller channel. It confirms that the mutation flag is cleared while the editor remains open. It does not claim to have performed duplicate writes against a real server.

**Required fix:** make submission failure specific to its operation/request ID. Only that request may release its pending state. Check rejected submissions at their call sites instead of resetting all operations globally.

**Acceptance:** block an accepted playlist mutation, saturate/reject an unrelated read, and verify a second mutation cannot be submitted until the original completes. Test rejection of the mutation itself separately, retaining its draft and enabling a deliberate retry.

### 2. P1 distribution gate — The documented relay Docker build omits required workspace source targets

**Evidence: reproduced Cargo manifest-loader failure using the Dockerfile's copied file layout.**

[Dockerfile:6](crates/muscx-relay/Dockerfile#L6) copies all workspace manifests but copies source only for core and relay. Cargo still loads the desktop manifest, which has no explicit binary target and requires `src/main.rs` to identify one. A staged copy matching those COPY instructions fails before compilation with:

```text
failed to load manifest for workspace member .../crates/muscx-desktop
no targets specified in the manifest
```

The FFI manifest also references source files omitted from this layout. `cargo build -p muscx-relay` does not bypass workspace manifest loading. The image also uses a floating builder tag without copying the checked-in toolchain pin.

**Required fix:** provide every workspace target needed for manifest loading, or build a deliberately separate valid relay workspace. Pin the builder/compiler arrangement and add the actual image build to CI.

**Acceptance:** build the documented Docker command from a clean checkout, launch the container, verify health and perform a WebSocket claim/handoff. Docker itself was not available for a full container run in this review; the workspace-loader failure was reproduced locally.

### 3. P1 library release gate — `muscx-core`'s client-only feature is broken

**Evidence: reproduced compiler failure.**

`client` and `artwork` are declared as independent features in [Cargo.toml:9](crates/muscx-core/Cargo.toml#L9). However, [server.rs:636](crates/muscx-core/src/server.rs#L636) and the return at line 639 reference `crate::artwork` unconditionally, while [lib.rs:1](crates/muscx-core/src/lib.rs#L1) gates that module on the artwork feature.

```powershell
cargo check -p muscx-core --no-default-features --features client --locked --offline
```

This fails with two E0433 errors. No-default-feature and artwork-only checks pass. The normal workspace build enables both features and hides the defect.

**Required fix:** make `client` explicitly enable artwork if that dependency is intentional, or gate/separate the artwork-specific client API. This does not break the current default Windows app, but it does invalidate the advertised reusable-crate configuration.

**Acceptance:** independently compile no features, client only, artwork only and defaults in CI. Do not rely on workspace feature unification for this matrix.

### 4. P1 release gate — The dependency policy rejects the current lockfile

**Evidence: the exact release script fails before invoking its auditor.**

[audit-desktop.ps1:8](scripts/audit-desktop.ps1#L8) rejects the current Cargo.lock hash:

- Recorded policy: `EBD3B546418B18F339FF01DEFECBE3549165D1A88CA8B44147451625A795C1F0`.
- Current file: `5364CE1F5A45D42B8DC1213060C3750DA085755107C7230FB63BF4CBA3BA0A27`.

The observed error is `Lockfile changed: re-audit and review the exact maintenance-warning policy.` The CI dependency job uses this same script, so the current inputs deterministically fail its precondition; remote GitHub execution was not tested.

A separate fresh audit of the actual lockfile completed successfully against RustSec database commit `3efcfee55d810116c8a14adfd04077b56cf006b0`: **zero reported vulnerabilities and 15 unmaintained-package warnings**. Its warning list contains the same package/version/advisory tuples listed in the policy. This is a release-policy synchronization failure, not evidence of a newly discovered vulnerable dependency. The raw report is [raw-dependency-audit.json](outputs/stable-review/raw-dependency-audit.json).

**Required fix:** review the current lockfile and refreshed audit, then deliberately update the approved hash/policy as appropriate. Keep the fail-closed check.

**Acceptance:** the actual release script passes for the reviewed lockfile, then fails when that file or an unapproved advisory changes.

### 5. P2 correctness — A delayed queue restore overwrites a newer user reorder

**Evidence: reproduced in the actual native controller in the isolated source copy.**

[move_queue_entry](crates/muscx-desktop/src/library_editor.rs#L582) changes queue order and calls `queue_changed()`, but neither method increments `queue_generation` ([app.rs:3220](crates/muscx-desktop/src/app.rs#L3220)). The restore handler checks only that generation before replacing the queue ([app.rs:1956](crates/muscx-desktop/src/app.rs#L1956)).

Sequence: request Resume server queue, reorder upcoming entries before the response returns, then receive the original restore. Its generation remains valid and it replaces the user's newer ordering. The probe uses two upcoming entries, preserving the current occurrence, and confirms the original order returns. This is narrower than the earlier fixed clear/replacement race: those paths already increment the generation.

**Required fix:** all queue edits that supersede a restore must invalidate it, ideally through a single mutation entry point. Review save-completion identity at the same boundary.

**Acceptance:** delay a restore, reorder upcoming duplicate/nonduplicate occurrences, deliver the response, and retain the newer order/current occurrence.

### 6. P2 reliability — Critical relay replies still have a silent-drop path

**Evidence: reproduced at the production outbound capacity of 16.**

`Peer::send_text` disconnects a peer when its queue is full, but the free [send function](crates/muscx-relay/src/main.rs#L153) ignores `try_send` failure. Room snapshots, errors, pongs and the [claim acknowledgment](crates/muscx-relay/src/main.rs#L377) use this second path.

The probe leaves one outbound slot available and processes a Claim. The committed State fills the last slot; ClaimAck is dropped; the stop signal remains false and the connection stays open. Desktop waits for its matching acknowledgment before preparing playback and eventually reaches its claim timeout/reconnect path. This is a recoverable delay/failure, not proof of permanent UI deadlock.

**Required fix:** use a consistent delivery-or-disconnect rule for critical direct replies. Consider state/ack ordering as one operation under the same backpressure policy.

**Acceptance:** stall a receiver at production capacity and exercise ClaimAck, rejection snapshots and transfer failures. Every critical reply is delivered or causes an observable disconnect; none silently disappears.

## Additional gaps and scope decisions

### FFI contract and integration

[FfiTrack](crates/muscx-ffi/src/lib.rs#L119) and its conversion omit the core Track's `album_artist`, `album_artists` and `contributors` fields ([model.rs:15](crates/muscx-core/src/model.rs#L15)). Kotlin/Swift consumers therefore cannot access the metadata now available to desktop through these records. Add parity or explicitly document the narrower supported contract before promising a stable binding API.

The typed `apply_incoming` enforces the 1 MiB message limit, while `apply_incoming_json` parses without that same guard ([lib.rs:962](crates/muscx-ffi/src/lib.rs#L962)). Consolidate shared parsing/validation to prevent these two exported paths drifting further.

The two Rust FFI tests cover session serialization and typed Connect events. They do not load the built library through generated Kotlin/Swift bindings. CI has no Android ABI/binding-generation or Swift consumer job. The Android build script regenerates both languages and builds ARM64/x86_64 locally, but the Swift directory contains generated bindings rather than an independently tested iOS application. A stable FFI release needs generated-binding freshness checks and consumer smoke tests on its supported targets, including duplicate queues, error propagation, reconnect and object lifetime.

### Accessibility has a concrete content gap

The custom Windows UIA snapshot is a fixed collection of status/navigation/transport nodes ([accessibility.rs:88](crates/muscx-desktop/src/accessibility.rs#L88)). It does not expose the actual album/song/playlist rows or the login/search/editor input fields. Child rectangles are synthesized by dividing the window into rows, and child `SetFocus` returns success without moving application focus. This bridge is useful initial plumbing, but it is not full content accessibility. Passing its snapshot tests does not demonstrate that a screen-reader user can sign in, search for a song or edit a playlist. Actual Narrator testing was not performed here.

### Current documentation does not match the current feature surface

The desktop now exposes playlist creation/details/add/remove UI and requests server lyrics. README and the older release/remediation documents still list desktop playlist editing and/or server lyrics outside first-release scope. These paths must either receive release acceptance or be deliberately excluded from the shipped build and documented accordingly. An old acceptance checklist cannot certify the changed surface.

### Practical release acceptance remains open

For the first stable Windows release, record evidence for real supported servers/auth modes, audible multi-track playback and recovery, repeat/seek/transcoding/ReplayGain, playlist/star mutation failures, real two-device ownership/handoff with disconnects, sleep/wake and output changes, high DPI/multiple monitors, clipboard/IME/keyboard and screen-reader use, plus install/upgrade/removal on a clean Windows machine with the intended libmpv distribution. The package relies on a separately supplied native runtime, so the exact end-user runtime/setup is part of acceptance.

For relay, record clean Linux/container startup and shutdown plus deployment limits/health checks. For FFI, record actual supported-language/ABI consumer execution. Coordinated protocol changes currently require rebuilding clients and relay together; make that compatibility policy explicit for release users. This review did not access production accounts, play music, operate hardware media devices, or run native Android/iOS acceptance.

## Fresh verification

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| Strict workspace/all-target/all-feature Clippy, locked/offline | Passed |
| Workspace/all-target/all-feature tests, locked/offline | 76 passed, 7 opt-in tests ignored |
| Native desktop controller regression | Passed separately |
| Native player-panel/shuffle regression | Passed separately |
| Native repeated Unicode label measurement regression | Passed separately |
| Core no-default-feature and artwork-only checks | Passed |
| Core client-only feature check | Failed: two E0433 errors |
| Relay Docker file-layout manifest probe | Failed as expected: desktop target absent |
| Existing dependency release script | Failed: policy/lockfile hash mismatch |
| Separate refreshed RustSec audit | Completed: 0 reported vulnerabilities; 15 maintenance warnings |
| Desktop characterization probe | Reproduced stale restore after reorder and unrelated mutation-guard release |
| Relay characterization probe | Reproduced lost ClaimAck without disconnect |
| `cargo build --release --workspace --all-features --locked --offline --target-dir outputs/desktop-build` | Passed; all four crates and the UniFFI CLI built |
| Windows portable candidate packaging | Passed using the freshly built executable; PE/version/dependency/manifest/ZIP/checksum steps completed |

The probes pass because they assert the observed defective behavior; they are not regression tests establishing correctness. Probe source is retained under [source-probe](outputs/stable-review/source-probe). Run the controller probe with `cargo test --manifest-path outputs/stable-review/source-probe/Cargo.toml -p muscx_app --locked --offline --target-dir target release_review_reproduces -- --ignored --test-threads=1 --nocapture` and the relay probe with the same manifest/target directory, `-p muscx-relay release_review_claim_ack -- --nocapture`. Set `MUSCX_STATE_DIR` to an absolute directory under review outputs for isolated diagnostics.

The audio/TLS/credential-vault/Android opt-in tests were not rerun in this review. Previous validation documents are historical evidence only. The three native tests listed above were rerun successfully. Existing incremental-cache hard-link warnings and the `proc-macro-error2` future-compatibility notice remain; they did not fail Clippy or the tests.

The unsigned review package is `outputs/desktop-release/muscx-0.1.0-windows-x64-c9beddec.zip`, produced by the existing packaging script. It is a build/packaging check, not a stable-release endorsement. No signing, tag or publication was performed.

## Recommended release order

1. Fix request-specific rejection handling, queue edit invalidation and critical relay reply backpressure; retain regression tests against the corrected behavior.
2. Repair the core feature contract and relay Docker build, and add those missing build configurations to CI.
3. Reconcile dependency policy, current feature scope, FFI metadata/API decisions and accessibility expectations.
4. Build a reviewable candidate from an identified source snapshot, run the real server/device/clean-machine acceptance matrix and record results.
5. Apply the owner's release identity and publish stable only when those gates are met.

There is no need for a wholesale rewrite. The most valuable next work is closing these specific correctness and release-validation gaps.
