# Workspace release review remediation — 2026-12-27

Follow-up to [the workspace review](CRATES_STABLE_RELEASE_REVIEW.md). Existing user changes and the review were first committed separately as `d50c3ba`. This document records the subsequent implementation and its limits; the original review remains historical evidence.

## Numbered findings

| Finding | Change | Verification |
| --- | --- | --- |
| 1. Rejected work releases unrelated playlist writes | Removed the untyped rejection reply. Submission returns a checked boolean; each call site releases only its own pending state. Playlist write rejection synchronously retains its draft and enables retry. Catalog, search, artwork, artist, connection, favorite and handoff rejection paths handle their own state. `work` is marked `must_use`. | Native GPUI regression holds an accepted playlist write, blocks all eight workers and fills the 64-job backlog. Rejecting a catalog read does not unlock the write or allow a second Save. The same test separately rejects the mutation itself and verifies its retained draft and released guard. |
| 2. Invalid relay Docker workspace | Copies all crate targets/assets and the checked-in toolchain pin; builder is `rust:1.99.1-bookworm`. Added a Docker context ignore file. | A staged copy matching the revised Docker layout successfully loads all four workspace targets. CI builds the actual image, checks health and runs the existing two-device WebSocket acceptance against that container. Docker is unavailable locally, so the image execution remains unverified here. |
| 3. Broken client-only core feature | `client` explicitly enables `artwork`, matching its cover API dependency. | No features, client only, artwork only and defaults each compile independently with the locked offline dependency graph. CI has an isolated four-configuration matrix. |
| 4. Dependency policy/lockfile mismatch | Updated only the reviewed lock hash, retaining every exact warning exception. Added report-shape validation and isolated fail-closed policy tests. | Refreshed RustSec audit: zero reported vulnerabilities and the same 15 maintenance warnings at database commit `3efcfee55d810116c8a14adfd04077b56cf006b0`. The actual release script passes. Synthetic tests reject a changed lockfile, new advisory, vulnerability and incomplete report. |
| 5. Restore overwrites queue reorder | The shared `queue_changed` entry point advances the operation generation, so every local edit invalidates older restore/save snapshots. | Native regression reorders a duplicate-containing queue, delivers the delayed restore and old save completion, and verifies the newer order, active occurrence, progress and dirty marker survive. |
| 6. Silent critical relay reply drops | Peer broadcasts and direct replies share the same delivery-or-disconnect path, including snapshots, ClaimAck, errors, transfer failures and pongs. | Production-capacity regression exercises all five direct-reply types with zero, one and two free slots. Every reply arrives or signals disconnect. The existing two-device wire-level handoff regression passes. |

## Additional review gaps

FFI records now expose album artist, structured album artists and contributor roles, with defaults preserving existing Kotlin/Swift constructor usage. Both incoming-message exports use one bounded parser and session application path. Kotlin and Swift bindings were regenerated from the updated native library. Rust regressions cover metadata conversion and both message-size guards.

A standalone Kotlin/JNA consumer loads the actual Windows DLL and exercises duplicate queue indexes, preparation/commit, reconnect, typed/raw error propagation and repeated native-object disposal. The Android application unit suite and instrumentation-test compilation also pass against the regenerated bindings. CI additionally checks binding freshness on Linux/macOS, runs Kotlin native consumers, builds both Android ABIs and runs a Swift native consumer on macOS. These CI additions have not been executed remotely in this task. Swift execution and Android device/runtime acceptance are still separate gates; there is no independently certified iOS application.

The README, current release instructions and older remediation scope now agree that playlist editing and server lyrics are implemented candidate features. Real-server acceptance explicitly includes read-only/write failures, retained drafts, duplicate removals, optional lyrics endpoint fallback and stale lyrics responses. Connect's coordinated-revision upgrade policy is now explicit; there is no cross-version compatibility promise.

The partial Windows UIA bridge no longer invents child rectangles, advertises focus targets it cannot focus, or reports success for unsupported focus requests. Its action queue now reports delivery failure. **Full content accessibility remains unfinished implementation work:** album/song/playlist rows and login/search/editor inputs still need content providers, real layout bounds, value/selection and application focus integration. Narrator acceptance must follow that implementation. Status/transport snapshot tests cannot close this gate.

## Verification and remaining gates

Completed locally:

- Formatting and strict workspace/all-target/all-feature Clippy.
- Locked/offline workspace/all-target/all-feature tests: 79 passed, 8 opt-in integrations ignored. All three native GPUI controller tests and the Unicode-label test were separately exercised successfully.
- The four independent core feature checks.
- Refreshed dependency audit, the actual policy script and six synthetic policy cases.
- Kotlin native ABI smoke; Android unit suite and instrumentation-test compilation.
- Valid workspace loading from the revised Docker COPY layout.
- Optimized locked/offline workspace build with all features in `outputs/desktop-build`.

- Both Android release ABIs (ARM64 and x86_64) built with the installed NDK. ELF LOAD segments have 16 KiB alignment; matching libraries were copied to the ignored local `jniLibs` directories. No APK was installed or device playback attempted.
- All four generated binding files match fresh generation from the optimized Windows FFI DLL. Generation uses `--no-format` for reproducibility across installed formatter environments; the experimental API/rebuild contract is documented in `crates/muscx-ffi/README.md`.

Existing incremental-cache hard-link warnings and the `proc-macro-error2` future-compatibility notice remain.

Stable release still requires full content accessibility, actual container/Linux and Swift execution, Android device integration, supported real servers/auth modes and playlist/lyrics behavior, audible playback/recovery/transcoding/ReplayGain, actual two-device recovery, media hardware/sleep/output changes, DPI/IME/Narrator and clean-machine install/upgrade/removal using an independently reviewed libmpv runtime. Signing and publication have not been performed. These are open acceptance/implementation gates, not results inferred from the automated checks.
