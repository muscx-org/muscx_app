# Desktop release remediation

Updated 2026-12-27: this document's verification record is historical. [Workspace remediation](CRATES_RELEASE_REMEDIATION.md) records the subsequent fixes and current acceptance gates. Desktop playlist editing and server lyrics are now candidate features requiring real-server acceptance; the original exclusion below is superseded. Content accessibility remains implementation work.

Implementation follow-up to [the original review](DESKTOP_RELEASE_REVIEW.md), completed against the current working tree on 2026-12-26. Application changes stay native Rust/GPUI. Existing Android working-tree edits were preserved.

The reproduced intermittent playback stall is fixed: normal end-file events are retained and matched to the current libmpv playlist occurrence. Real streams no longer advance based on rounded server metadata or a transient EOF property. Stale completion/error events cannot stop or advance a replacement load. Actual libmpv tests cover three consecutive completions, seek/pause/readiness and untrusted TLS rejection.

**Status: implemented release candidate, with the manual acceptance gates below still open.** A passing compiler/audit/null-output test does not establish audible streaming, hardware behavior or clean-machine installation. No stable release was published or signed.

## Finding-by-finding disposition

| Review | Implementation and verification |
| --- | --- |
| 1. Pending load after takeover | Playback generation/occurrence guards revoke pending autoplay on remote ownership changes. Native shell regression covers takeover during an ordinary load. |
| 2. Account/room mixing | Committed account changes detach/reset Connect, clear account navigation/search/cache state, and require explicit pairing. Relay URLs are vault-scoped by account and restored only into the input field. Room peers must still use the same account/server; this is an explicitly documented protocol assumption, not a new credential-based peer-authentication scheme. |
| 3. Stale queue restore | Queue operation generations reject delayed restore results after clear/replacement/edits. A paused restore does not claim ownership or start audio. Covered by native shell regression. |
| 4. Quadratic row copies | Track handlers share one Arc collection snapshot per list. Track/detail/queue/sidebar/artist/playlist/album-grid rows render through virtual lists. No complete collection clone is made per row. GPU frame-time acceptance remains open. |
| 5. Lost relay disconnect | Closed event receivers transition the shell out of Connected, including when the terminal event could not fit. Failed outgoing control sends close the socket so the shell receives termination. Native receiver-closure regression passes. |
| 6. Session-only state | Versioned atomic local settings, account-scoped saved collections/queue recovery and preferences. Server-backed stars initialize/synchronize, reject overlapping writes and repair refresh/mutation races. Failed mutations roll back visibly. Local persistence/clear/migration tests pass; real-server star acceptance remains open. |
| 7. Queue durability | Immediate local snapshots on queue changes, five-second position/preferences checkpoints and a local flush on close. Empty clears have a durable pending-server marker and cannot accidentally resume the stale server queue while pending. Ownership write restrictions survive restart. Server saves are serialized/debounced; closing no longer blocks on a network write. |
| 8. EOF stall/metadata | Normal EOF and errors are identified by libmpv occurrence IDs. Metadata duration is not a real-stream completion trigger; seeks use engine duration when available. Three consecutive silent/null-output completions pass against installed libmpv. |
| 9. Empty enqueue | Central Queue/app enqueue methods select the first occurrence without autoplay, preserve duplicate entries and preserve the active occurrence when appending. Core and native shell regressions pass. |
| 10. Artist playback | Play/Shuffle resolve the artist's albums/tracks with bounded parallel work. The eight-track loaded preview is separate and labeled as a preview. Real-server large-discography acceptance remains open. |
| 11. Catalog/search limits | Desktop connects after the first album page, then loads remaining pages/artists/playlists independently. No silent 10,000-album ceiling; non-advancing pagination fails visibly. Search has continuation and stale-query generation checks. Partial catalog results survive failure. |
| 12. Eager views/merging | Virtual collection rows and batch album/track ID indexes. A functional 10,000-track update/merge test passes; two ingestion passes measured about 32 ms on this machine. This is a metadata benchmark, not a UI frame-time claim. |
| 13. Resource memory | JSON response cap 16 MiB; artwork response cap 4 MiB. Artwork is dimension/allocation limited and normalized to a bounded, non-animated PNG before UI decoding. Cover cache retains at most 64 images and 16 MiB compressed data. Malformed/oversized artwork regression passes. |
| 14. Unbounded work | Eight I/O workers, 64 queued jobs and a bounded 128-reply channel. Queued old-account jobs skip I/O; duplicate collection loads are guarded. Backlog/worker-limit regression passes. Saturation is visible and retryable rather than spawning additional threads. |
| 15. Recovery/errors | Per-resource loading/error/retry state, retryable failed artists, collection retry buttons, persistent dismissible errors and sanitized diagnostic export. Server Refresh updates current collections and catalog. Actual offline/recovery acceptance remains open. |
| 16. Pause/resume/edits | Healthy paused streams resume directly. Pending loads honor pause intent; cancelling incoming handoff prevents later autoplay. Removing a selected item preserves paused state. Native shell tests cover pause/removal and enqueue. |
| 17. Handoff deadline | Missing IDs are deduplicated and resolved with at most four requests at once; ordered duplicate occurrences are reconstructed. One incoming preparation budget includes resolution and readiness. Source writes drain before the outgoing transfer deadline begins. Superseded/account-changed work is cancelled before further lookups. Real two-device acceptance remains open. |
| 18. Liveness/claims | Relay receive/heartbeat deadline, bounded sends that fail closed, source-preparation and claim deadlines, cancellation and backoff/retry paths. Uncertain ownership blocks queue writes and automatic resume until re-pairing or explicit independent mode. Network-blackhole acceptance remains open. |
| 19. Large GET saves | Long requests negotiate the OpenSubsonic formPost extension. Unsupported servers receive a visible size/capability error instead of an oversized GET. A 2,000-ID localhost HTTP test verifies POST body/auth/ordering and short request target. Connect's separate 2,000-track protocol limit remains explicit. |
| 20. Relay typing | Relay input is included in shortcut suppression. In the release UI, typing q left the queue panel open and Space left playback paused. Clipboard-based multi-character automation inserted a literal v, so paste/IME acceptance remains open. |
| 21. IME/long fields | Composition-relative UTF-16 selections convert against inserted text, with Unicode-boundary regression tests. Caret/selection/hit testing account for horizontal scrolling. Native IME acceptance remains open. |
| 22. Keyboard/accessibility | Shared buttons, links, artist credits and detail controls have focus targets/activation and visible focus. Virtual lists retain focus/scroll handles and support arrows/Page Up/Page Down/Home/End. Full keyboard-only and screen-reader acceptance is still required; no screen-reader certification is claimed. |
| 23. Refresh | Explicit Refresh reloads catalog/stars/current collection. Loaded metadata is retained across partial errors; deleted catalog entries are reconciled after a complete refresh. Connection testing does not change the active account epoch or cancel playback work. |
| 24. Distribution | Rust 1.99.1 pin, Windows icon/version resources, x64 GUI PE validation, portable candidate packaging, checksum/source/lock/dependency manifest, notices and hash/architecture-checked audio setup. Release build succeeds in `outputs/desktop-build`; clean-machine and owner-signing acceptance remain open. |
| 25. Playback TLS | Initialization requires tls-verify=yes and a network deadline, then reads verification back and fails closed if not enabled. The installed mpv 0.42.0 runtime rejected an untrusted localhost certificate before sending HTTP. A repeatable test harness is included. Other runtime builds require their own acceptance/provenance review. |
| 26. CI/audit | Windows workspace fmt/Clippy/test/release-build/candidate job, native controller regression job, Linux core/relay checks and a fail-closed dependency audit. Patched serde_json to 1.0.157 and removed yanked lock entries. Fresh audit: zero reported vulnerabilities/yanked packages; 15 exact transitive maintenance warnings documented and lock-hash-bound. Remote GitHub execution was not triggered. |
| 27. Coverage | Added real shell state-transition coverage plus EOF, Unicode, state version/restart/clear, bounded worker, ordered resolution, large POST, artwork-limit and 10,000-track regressions. Synthetic native credential-vault restart test also passes. Real server/device acceptance matrix remains open. |
| 28. Notices/diagnostics | Corrected workspace notice paths; optimized release executables omit reference raster artwork and use typographic demo covers. No unreviewed native runtime is bundled. Candidate inventory omits developer-local paths. Fixed event-code logs and clipboard diagnostics exclude credentials, URLs and track metadata. Any future native bundling requires exact provenance/source/notice review. |

## Additional scope/polish decisions

- Home labels say Recently added and From your library; artist previews are not called Popular. Songs opens an explicitly labeled loaded-song view, and Playlists opens the collection index.
- Queue occurrence indexes distinguish duplicates. Detail density follows the preference; Original format no longer assumes FLAC.
- Windows system media controls/media keys are implemented using SMTC. Actual hardware, sleep/wake, Bluetooth and output-device acceptance remains open; the default system output is used.
- Offline downloads/disk media cache, gapless playback, recommendations/history, scrobbling, a device selector and iOS remain outside the first Windows release scope. Server lyrics and desktop playlist editing are implemented candidate features with acceptance gates in the current release instructions.
- Playback guards, state storage, bounded workers, parallel catalog resolution, diagnostics and Windows media integration are separate modules. The GPUI shell still orchestrates them; splitting every screen/controller further is maintenance work rather than proof of release readiness.

## Verification record

Current results:

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings`: passed.
- `cargo test --workspace --all-features --locked --offline`: **56 passed, 5 opt-in tests ignored**. Four desktop opt-in tests were separately exercised below; Android emulator acceptance remains outside this desktop task.
- Native desktop controller regression: passed using temporary state and synthetic localhost accounts, with no production sign-in access.
- Native libmpv paused-load/seek and three consecutive EOF regression: passed with null output and a silent test fixture.
- Untrusted TLS fixture: passed; server-side observation confirms certificate rejection before any HTTP request. No trust-store settings were changed.
- Native credential-vault restart regression: passed outside the sandbox using a unique synthetic credential, removed after verification.
- Dependency release script: passed against the refreshed RustSec database and the reviewed lockfile. See [dependency review](docs/DESKTOP_DEPENDENCIES.md).
- Release build: passed with `cargo build --release -p muscx_app --locked --offline --target-dir outputs/desktop-build`. This avoids replacing the older executable that Windows denied during the original review.
- Portable packaging: exercised with the release executable; version/x64/GUI PE checks, manifest, dependency inventory, notices, ZIP and checksum produced successfully.
- Native release UI: launched in silent demo mode with an isolated state directory and saved sign-in bypassed. Home, album details, playlist index, Settings and Queue rendered. Keyboard navigation to Playlists/Settings/Queue worked; q and Space remained text input while the relay field was focused. No relay was connected. The walkthrough caught content-width virtual rows; track/detail/queue rows now explicitly fill their lists. Final layout recheck is recorded in VALIDATION.md. The preview was closed afterward. No production credentials, live tracks or system volume settings were used.

The existing incremental-cache hard-link warnings and proc-macro-error2 future-compatibility notice remain. The exact maintenance-warning exception list is not a vulnerability exception. There is no claim of zero unknown defects.

## Release-owner acceptance still required

1. Real supported servers/auth modes, audible playback/EOF/repeat/seek/transcoding/ReplayGain, favorite write failures and cold-cache full-discography playback.
2. Actual two-device handoff, network loss/reconnect and ownership recovery; every paired device must use the same music account/server.
3. Windows hardware media keys, sleep/wake, Bluetooth/output changes, minimum-size/high-DPI/multiple-monitor behavior, native IME and screen-reader/keyboard acceptance.
4. A clean Windows machine without Rust/developer PATH/runtime installations, upgrade/removal/state recovery and the independently reviewed audio runtime configuration.
5. Owner signing identity and deliberate stable-release publication. No signing identity, external acceptance result or distribution-rights grant was invented.

These are remaining evidence/owner gates, not completed tests. [Desktop release instructions](docs/DESKTOP_RELEASE.md) provide the package/setup/recovery process. No Android implementation files were changed by this remediation; shared-core behavior remains covered by workspace tests.
