# Windows desktop release

The first supported desktop target is Windows 10/11 x64, using Rust 1.99.1/MSVC, Visual Studio C++ Build Tools and the Windows SDK. Linux/macOS and native mobile clients remain experimental. Candidate artifacts are not automatically published as stable releases.

Build/check: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --all-features --locked`, then `./scripts/package-desktop.ps1`. Use `-SkipBuild -Executable <fresh-linked-exe>` only when independently validating a release executable; an unsuccessful Cargo command is not a passed build.

## CI and delivery

The existing `CI` workflow calls `.github/workflows/desktop.yml` on pull requests
to `main`, pushes to `main`, and manual runs. The shared desktop workflow:

1. Refreshes RustSec and runs the existing lockfile-bound dependency policy and
   its rejection tests. Audit failure prevents packaging.
2. Installs the Rust version from `rust-toolchain.toml` on Windows Server 2025
   with MSVC/Windows SDK tooling, and caches Cargo downloads/build dependencies.
3. Checks formatting, strict workspace Clippy and workspace tests, then runs all
   three native controller regressions separately with isolated desktop state.
4. Downloads the checksum-pinned official libmpv 0.42.0 x64 GPL runtime and tests
   paused load, seek, EOF handling and invalid-certificate rejection with it.
   Builds the Windows x64 executable, packages both, and verifies versions,
   source commit, lockfile, runtime payload hashes, notices and archive checksum.
   Rejection tests cover wrong tags, tampered executables/DLLs and missing notices.
5. Builds a per-user Inno Setup installer using the checksum-pinned 7.1.1 compiler
   in portable build-tool mode. Smoke tests install, upgrade, compare every
   installed file with the verified ZIP, check the Start menu/uninstall entries,
   then uninstall and confirm an unrelated user file survives.
6. Uploads the portable ZIP, `muscx-VERSION-windows-x64-setup.exe`, their SHA-256
   files and installer provenance JSON as one Actions artifact, retained for
   30 days. The audit report is separate. No credentials are packaged.

The `Desktop release` workflow runs when `alpha` or a `desktop-vVERSION` tag is pushed. It
calls the same validation workflow, downloads the exact artifact by ID, rechecks
its checksum/source identity and confirms the remote tag still names the tested
commit. The literal **`alpha`** tag creates a published **prerelease** with the
installer and portable files. Versioned tags create a **draft GitHub Release**.
A rerun updates only an existing draft; it refuses to overwrite a published release. The draft
behavior uses GitHub CLI's documented [`--draft` and `--verify-tag` options](https://cli.github.com/manual/gh_release_create).

Commit and push the workflows and application changes first. Before tagging,
keep `[workspace.package].version` in `Cargo.toml`, the desktop entries in
`Cargo.lock`, and the string/numeric versions in
`crates/muscx-desktop/assets/muscx.rc` synchronized. For the current version:

```powershell
git tag -a desktop-v0.1.0 -m "Muscx desktop 0.1.0"
git push origin desktop-v0.1.0
```

Alternatively, run **Actions → Desktop release → Run workflow** and enter an
existing `alpha` or `desktop-vVERSION` tag. Manual dispatch is available once the workflow
is on the default branch. Both paths build the tag's source, rather than the
branch from which the manual run was started. The pipeline uses the built-in
`GITHUB_TOKEN`; no personal access token or signing secret is required. Only the
delivery job requests `contents: write`.

Review the resulting draft against the final acceptance gates below, sign with
the owner's certificate if required, and publish through GitHub Releases when
ready. Alpha publication is explicitly requested for testing and does not mark
the build stable. Installer and application code signing remain owner operations.
The installer is not an automatic updater.

For an alpha release from a committed, tested revision:

```powershell
git tag -a alpha -m "Muscx Windows alpha"
git push origin alpha
```

Published tags are not moved automatically. To issue a later alpha, choose a
new versioned tag and prepare it as a prerelease after review.

## Inno Setup installer

`packaging/muscx.iss` installs the verified payload under
`%LOCALAPPDATA%\Programs\Muscx` for the current user, with a Start menu shortcut,
optional desktop shortcut, folder selection and uninstall registration. The
stable AppId supports upgrades in the selected folder. Settings, recovery data
and Credential Manager entries are outside the install directory and retained
on uninstall. Sign out in Muscx first if saved sign-in should be removed.

Build from an already verified ZIP:

```powershell
$setup = ./scripts/package-desktop-installer.ps1 -Archive outputs/desktop-release/muscx-0.1.0-windows-x64.zip
```

The helper downloads/verifies the official compiler and extracts it in portable
mode under `target/installer-tools/`. No global compiler installation is needed.
End users need no Inno Setup, Rust, Cargo or MSVC build tools.

Interactive installation uses the setup executable. Unattended installation:

```powershell
.\muscx-0.1.0-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

`scripts/test-desktop-installer.ps1 -Installer $setup -Archive <zip>` runs the
install/upgrade/uninstall checks on a clean account. It refuses to run if the
same Muscx AppId is already installed and never launches Muscx. CI runs this on
the disposable Windows runner.

To repeat the package checks locally after a release build:

```powershell
$archive = ./scripts/package-desktop.ps1 -SkipBuild -RuntimeDirectory C:\libmpv
./scripts/verify-desktop-package.ps1 -Archive $archive -RequireRuntime
./scripts/test-desktop-package.ps1 -Archive $archive
```

Passing `-ExpectedTag desktop-vVERSION` to the verifier also enforces the tag
version and a clean source manifest. Packaging overwrites only the derived ZIP
and checksum for the same version; staging directories stay under `target/`.
Use `-OutputDirectory <folder>` for a separate local candidate directory.
Omit `-RuntimeDirectory` to download the checksum-pinned upstream archive.
The supplied directory must contain the exact DLL, original `LICENSE.GPL` and
both upstream `libbluray-*.jar` files listed in `packaging/desktop-runtime.json`.
Use `-WithoutRuntime` only when deliberately building an audio-less package;
the release workflow always requires a bundled runtime.

The ZIP contains the executable, pinned libmpv DLL and upstream helpers, project/third-party notices, dependency inventory, version/source/runtime manifest and optional audio setup script. An adjacent `.zip.sha256` file records the archive checksum. Release executables omit the unreviewed reference artwork and use typographic demo covers; development design assets remain in the checkout. Extract the whole ZIP into a user-writable application folder. No Rust installation or separate libmpv installation is needed. Demo mode is silent; `muscx_app.exe --demo` bypasses saved sign-in for manual UI checks. Set `MUSCX_STATE_DIR` to an absolute temporary directory before launching to isolate local state and diagnostic files during a demo check.

## Audio setup

Normal packages include `libmpv-2.dll` next to the executable and load it automatically.
The pinned archive and DLL were checked against the owner's working `C:\libmpv`
installation. The runtime reports mpv v0.42.0 and FFmpeg `git-2026-11-04-baa68e6`.
Its actual variant is **GPL**, not LGPL; see [runtime licensing and source provenance](DESKTOP_AUDIO_RUNTIME.md).

For an intentionally audio-less package, obtain a compatible x64 libmpv runtime and verify the publisher's checksum. Run `./setup-desktop-audio.ps1 -RuntimePath C:\path\to\libmpv-2.dll -ExpectedSha256 <independently-verified-publisher-hash>` from the extracted folder. The script checks hash and architecture and copies the DLL beside the executable; it does not install extra dependent DLLs or notices. Preserve those separately when a different build requires them. The app enforces TLS verification for playback and reports a missing/incompatible audio engine visibly.

`MUSCX_LIBMPV` remains an optional absolute-path override and takes precedence over the bundled DLL. Leave it unset when testing the shipped runtime's automatic discovery. Public redistribution still requires the runtime's corresponding-source/dependency notice review described in the bundled provenance notice; the draft workflow does not claim to complete that review.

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
