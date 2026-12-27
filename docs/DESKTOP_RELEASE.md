# Windows desktop release

The first supported desktop target is Windows 10/11 x64, using Rust 1.99.1/MSVC, Visual Studio C++ Build Tools and the Windows SDK. Linux/macOS and native mobile clients remain experimental. Candidate artifacts are not automatically published as stable releases.

Build/check: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --all-features --locked`, then `./scripts/package-desktop.ps1`. Use `-SkipBuild -Executable <fresh-linked-exe>` only when independently validating a release executable; an unsuccessful Cargo command is not a passed build.

The ZIP contains the executable, project/third-party notices, dependency inventory, version/source manifest and audio setup script. An adjacent `.zip.sha256` file records the archive checksum. Release executables omit the unreviewed reference artwork and use typographic demo covers; development design assets remain in the checkout. It does **not** redistribute an unreviewed native audio runtime. Extract the whole ZIP into a user-writable application folder. No Rust installation is needed to run the executable. Demo mode is silent; `muscx_app.exe --demo` bypasses saved sign-in for manual UI checks. Set `MUSCX_STATE_DIR` to an absolute temporary directory before launching to isolate local state and diagnostic files during a demo check.

## Audio setup

Obtain an x64 libmpv 2 runtime from a publisher you trust. Verify the publisher's version, checksum, build configuration, dependent DLL requirements, notices and source/provenance information. Do not use a hash copied solely from the downloaded file as evidence of publisher identity.

Run `./setup-desktop-audio.ps1 -RuntimePath C:\path\to\libmpv-2.dll -ExpectedSha256 <independently-verified-publisher-hash>` from the extracted folder, then launch `muscx_app.exe`. The script checks hash and architecture and installs beside the executable; it does not change PATH or administrator/system directories. The app explicitly enforces TLS verification for playback. It reports a missing/incompatible audio engine visibly.

Alternatively set `MUSCX_LIBMPV` to an absolute DLL path before launching. The locally tested mpv 0.42.0 DLL is only a test runtime, not an approved redistribution artifact. Its accompanying `LICENSE.GPL` is a reason to review the actual build rather than assume LGPL provenance from the app's license.

## State, upgrade and removal

Preferences, saved collections, local queue checkpoints and favorites are account-scoped in `%LOCALAPPDATA%\muscx\desktop-state-v1.json`; saved sign-in remains in Windows Credential Manager. Schema 0 migrates to schema 1. Corrupt or newer state is retained rather than overwritten. Back up the state file before recovery/migration. Do not edit it while Muscx is open.

For upgrades, close Muscx, replace application files from a verified ZIP, retain the reviewed runtime/notices, and restart. Portable removal deletes the extracted application folder. Sign out first to remove saved credentials. Remove `%LOCALAPPDATA%\muscx` only if local settings/recovery data should also be deleted. No automatic state deletion occurs.

Windows media keys/system now-playing controls are wired to the actual playback state. The system default audio output is used. Hardware testing of sleep/wake, device changes, Bluetooth and media-key behavior remains required.

Settings → Copy diagnostics copies a sanitized snapshot without credentials, URLs or track metadata. A bounded log of fixed event codes is retained in `%LOCALAPPDATA%\muscx\desktop-diagnostics.log`.

## Declared first-release scope

Candidate code paths include album/artist/playlist browsing, playlist creation/add/details/remove, structured/plain server lyrics, paged search, full artist playback, server stars, persistent local preferences/recovery, queue operations, libmpv playback, Windows media controls and optional Connect. Playlist acceptance must cover read-only playlists, rejected/failed writes, draft retention/retry and duplicate song removal. Lyrics acceptance must cover optional endpoint fallback, no lyrics, synced seeking and switching tracks during a request. Pair Connect explicitly after selecting a music account; every device in a room must use the same server/account. Account switches detach the room. Songs lists songs loaded from opened collections/search; global search reaches the server.

Offline downloads, disk media caching, gapless playback, recommendations, listening history, scrobbling, an output-device selector and an iOS application are outside this first-release scope. Labels describe recently added albums, rotating library picks and loaded-track previews. Missing optional features are not advertised as implemented.

The Windows UIA bridge exposes status/navigation/transport only. Actual collection rows and login/search/editor inputs still require content-level providers with real geometry, value/selection and focus behavior. Full screen-reader sign-in, search and playlist editing are implementation and Narrator acceptance gates; existing snapshot tests do not certify them. See [workspace remediation](../CRATES_RELEASE_REMEDIATION.md) for the current dispositions.

Connect is an experimental coordinated protocol: deploy matching client and relay source revisions and regenerate/rebuild mobile bindings with their native library. There is no cross-version wire compatibility promise or version negotiation yet. Upgrade the relay and every paired client together and reconnect the room.

## Final acceptance gates

Before a stable label, record real-server/authentication/transcoding tests, audible multi-track playback/EOF/repeat/seek, two-device handoff/reconnect, offline/crash/clear/restart recovery, media keys and sleep/device changes, minimum-size/high-DPI/multiple-monitor behavior, keyboard/clipboard/IME/screen-reader use, and a clean Windows install without developer PATH entries. Test invalid-certificate rejection using the exact shipped/recommended runtime. CI and null-output tests do not establish those hardware/user acceptance results.

Record redistribution rights/provenance for artwork and every bundled native component. Source origin alone is not a redistribution grant. If an asset cannot be cleared, replace it or omit it before publishing. Review corresponding-source/notice requirements for the exact runtime configuration. Owner signing identity/certificate and final release publication remain owner operations; this task does not manufacture or substitute a signing identity.
