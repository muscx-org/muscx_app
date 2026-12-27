# muscx

A native music client workspace: **GPUI 0.2.2** on desktop and **Kotlin/Compose + Media3** on Android, sharing a Rust OpenSubsonic core through UniFFI. Desktop uses the eight Desktop screens from [Stitch project 5405872844216626860](https://stitch.withgoogle.com/projects/5405872844216626860); Android follows the existing `muscx_android` app's Nunito/Lato typography, artwork headers, floating player and navigation.

| Directory | Purpose |
| --- | --- |
| `crates/muscx-core` | Shared catalog, networking, queues and Connect protocol |
| `crates/muscx-desktop` | Native GPUI desktop shell and libmpv playback |
| `crates/muscx-ffi` | Typed Kotlin/Swift API and binding generator |
| `crates/muscx-relay` | Bounded WebSocket rooms and playback ownership coordinator |
| `android-native` | Compose app and Media3 foreground playback service |
| `ios-native` | Generated Swift bindings; no iOS application target yet |

Android build and emulator instructions are in [android-native/README.md](android-native/README.md). The design reference app is not required to build this workspace.

## Run

```powershell
cargo run --locked
```

With no saved sign-in, the app opens with an offline demo library using the desktop artwork, neutral controls, cover-art gradients, black surfaces, rounded panels, and layout from Stitch. The UI uses bundled **Nunito**, a soft, rounded sans-serif, in place of the fonts in the reference screens. Demo playback advances the player and queue without producing audio; the demo does not include music files.

The desktop styling also adapts the [Spotify reference from getdesign.md](https://getdesign.md/spotify/design-md): layered charcoal surfaces, shared inset album cards, pill actions, stronger library selection and an artwork-led Continue listening card. Primary actions stay neutral white. The adaptation is documented in [DESIGN.md](DESIGN.md), with native GPUI tokens in `crates/muscx-desktop/src/theme.rs`.

For an optimized standalone executable:

```powershell
cargo build --release --locked
```

On Windows, double-click `target\release\muscx_app.exe` in File Explorer to launch the app independently, without a terminal window. You can also create a shortcut to this executable or pin it to Start. Release builds use the Windows GUI subsystem; development builds retain a console for diagnostic output.

Icons and fonts are bundled into release builds. Reference raster artwork remains development-only; release demo covers use typographic fallbacks. Live server artwork is fetched with response/dimension limits and a bounded memory cache. On Windows, building requires Rust with the MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK. GPUI also has platform dependencies on Linux and macOS; this project is validated on Windows.

## Connect your music

Click the current library pill at the top right to see the active server and user, then choose **Change server**. API-key sessions are labeled when no username is available. You can also choose **Settings → Switch server**. Give the server a **Name**, then enter a Navidrome, Gonic, or OpenSubsonic server URL and username/password or API key. The toolbar, current-library pop-up, and Settings show that name. **Test connection** pings the server; **Connect** loads albums, artists, and playlists. Reverse-proxy subpaths are supported.

Password authentication uses the OpenSubsonic salted MD5 token scheme. A successful connection saves the server name, address, authentication token and salt (or API key) in the operating system credential vault (Windows Credential Manager on Windows). Your password itself is not saved. Sign-in restores automatically after app restarts or a shutdown and expires **30 days after connecting**; restarting does not extend it. **Settings → Sign out** removes saved sign-in. A failed network request preserves it, and **Retry saved sign-in** reconnects without re-entering credentials. Certificate validation remains enabled. Search requests and library loading run off the UI thread.

Windows portable packages include the pinned official **libmpv 2** runtime beside the executable. Extract the whole ZIP and launch Muscx; no separate audio-engine installation is needed. For a source build, or to select another runtime, set an absolute path before launching:

```powershell
$env:MUSCX_LIBMPV = 'C:\path\to\libmpv-2.dll'
cargo run --locked
```

On Windows the app also checks its executable directory and absolute PATH directories. On Linux/macOS it checks the system library loader. Audio supports play/pause, next/previous, seeking, volume/mute, shuffle, repeat, ReplayGain, and server transcoding format selection. A missing audio engine or failed stream is shown in the app.

## Screens and interactions

- **Home:** compact 32-pixel category pills, 48-pixel quick album banners (four across on wider panels, two on narrower panels), and horizontally scrollable Picked for you and Recents rows with 172-pixel covers. Refresh rotates the picked albums; cards open album details.
- **Albums:** filter by title, artist, or genre; cycle sort order; switch grid/list view; open album details.
- **Album detail:** artwork, metadata, track list, playback, favorites, and add-to-queue actions. The track menu includes play next.
- **Artists:** select an artist, browse their albums, and resolve the complete artist collection for Play/Shuffle. The displayed loaded-track preview is separate from playback.
- **Playlist detail:** server playlist description, track list, playback, and queue actions. Create playlists, add songs, edit writable playlist details, and remove individual song occurrences. Failed writes retain the draft for review and retry.
- **Favorite Songs:** a playlist view with a shared heart cover, owner, song count and duration, Play/pause, shuffle, add to queue, in-collection search and sorting. Hearts keep the collection synchronized with your favorites; the track list uses the same rows and sticky playback header as playlists.
- **Search:** artwork cards grouped into Songs, Albums, Artists, and Playlists, with All and category filters. All shows compact shelves; Show all opens the full category grid. Songs play directly, and album, artist, and playlist cards open their detail screens. Server search fetches songs, albums and artists; playlist search covers your loaded library.
- **Now Playing:** persistent right panel with cover artwork, track title and artists, available lyrics, album artist artwork, and song credits (including contributor roles supplied by the server).
- **Queue:** overlays only Now Playing. It shows Next in queue, with artwork and artist names, click to play, remove, drag to reorder, and Clear for upcoming songs. Closing it reveals Now Playing at its previous scroll position.
- **Lyrics:** appears in Now Playing only when lyrics are available. Structured server lyrics fall back to plain artist/title lyrics. Synced lines highlight during playback and support click to seek; Show more expands the card. Glass Harbor includes demo lyrics.
- **Connect:** editable name, URL and authentication fields, connection testing, error feedback, and demo entry.
- **Settings:** connection status, ReplayGain, stream format, volume, density, artwork fallbacks, and shortcut reference.

The bottom player remains visible across library screens. Click its timeline to seek. The continuous volume slider supports clicking, dragging (including all the way to zero), and scrolling; mute preserves the previous level. Its thumb appears on hover or while dragging, with the percentage shown in a hover box. Album and playlist headers use colors sampled from their cover art, with a short fade into the dark track area. The middle card keeps its rounded corners while scrolling. Vertical wheel input scrolls the page over horizontal shelves; horizontal gestures or Shift+wheel scroll the shelf without moving the page. Controls use neutral colors. Update notifications dismiss after four seconds; actionable errors stay visible until dismissed or replaced by a newer message. Album and track menus offer **Share album** and **Share artist**, which copy public Last.fm catalog links; the artist page also has a share link. Navigation has back and forward history. Home and Search are centered together as one group. The cards start at 20% Your Library, 60% middle content, and 20% Now Playing. Drag either divider between the cards to resize the adjacent cards; they share the available space and stop at minimum usable widths. The chosen proportions adapt when the window changes size and persist across restarts. Now Playing stays visible at every window width. The Queue button, `Q`, and `P` toggle a queue overlay confined to that same right card; the main card keeps its width, page, and scroll position. Close or `Esc` returns to Now Playing. Click an artist name to open that artist page; structured credits provide separate links for each artist. Artist links underline on hover and do not trigger playback or the surrounding album card. In the bottom player, the track title opens its album and artist names open their artist pages. Collection Play uses the existing artist-dispersed shuffle algorithm when shuffle is enabled and the original collection order when disabled. Direct track selection keeps the chosen occurrence first in shuffle mode. Pause/resume preserves the prepared queue. Enabling shuffle changes upcoming tracks without replaying the history. Settings → Playback can stop and clear the entire queue; Settings → Connections retains manual server queue save/resume.

On Windows, the top toolbar doubles as the window bar, with minimize, maximize/restore, and close controls at the right. Drag an empty area beside the navigation or search to move the window, or double-click it to maximize/restore. The three-dot button at the left toggles Settings; click again to return to the previous screen. The Lyrics button and `L` expand/collapse lyrics inside Now Playing. The `,` shortcut toggles Settings.

The **Your Library** sidebar has Playlists, Artists, and Albums filter pills. Selecting one keeps only that pill visible and filters the sidebar without changing the main page. Click **×** or the selected pill to restore the full collection. Selecting an item opens its playlist, artist, or album while keeping the sidebar filter active.

| Shortcut | Action |
| --- | --- |
| `Space` | Play / pause |
| `/` | Focus search |
| `1`–`6` | Home, albums, artists, playlists, favorites, discover |
| `Q` / `P` | Toggle queue over Now Playing |
| `L` | Expand/collapse available lyrics in Now Playing |
| `F` | Favorite current track |
| `]` / `[` | Next / previous |
| `S` | Toggle shuffle |
| `R` | Cycle repeat off / all / one |
| `,` | Settings |
| `Esc` | Leave text input / close track menu |

Shortcuts do not intercept typing in input fields. Text fields support selection, clipboard operations, Unicode, and IME composition.

## Current scope

Preferences and panel proportions persist locally. Favorites initialize from the server and synchronize star/unstar changes with failure feedback. Saved collections and a paused local recovery queue are scoped by server/account; changes and periodic position checkpoints use versioned atomic local storage. Clear operations retain a pending server-clear marker until acknowledged, preventing accidental resurrection of the older server queue. Saved sign-in remains in the OS credential vault.

The first 500-album page appears promptly, then remaining pages, artists and playlists load independently. Loaded data survives partial failures and Refresh retries catalog/current collection requests. Server search returns 100 entries per category per page with Load more results. Track, queue, album, artist and sidebar collections use bounded visible-row rendering. Full artist playback resolves albums on demand rather than using its eight-track preview.

The first stable scope is Windows x64. Playlist editing and server lyrics are implemented candidate features and require real-server acceptance. Offline downloads/disk media caching, gapless playback, recommendation/history services, scrobbling and a device selector remain outside that scope. Windows system media controls are implemented; real hardware/server acceptance is still required. Windows UI Automation currently covers status, navigation and transport controls; content rows and text inputs are not yet exposed, so full screen-reader operation remains a release blocker. See [desktop release and acceptance instructions](docs/DESKTOP_RELEASE.md), [workspace remediation status](CRATES_RELEASE_REMEDIATION.md), and [dependency policy](docs/DESKTOP_DEPENDENCIES.md).

The eight new desktop HTML exports and their resource manifest are preserved in `design/stitch/5405872844216626860/`. Mobile screens were not downloaded. Earlier design references remain in `design/stitch/`; they are references only. The app renders native GPUI elements and does not embed a browser or webview.

## Development

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
cargo test --workspace --all-targets --locked --offline
cargo build --workspace --release --locked --offline
```

An opt-in Windows credential-vault test writes a unique synthetic credential, restores it in a second process, then removes it. Run it outside a sandbox that denies credential access:

```powershell
cargo test --locked --offline credential_vault_survives_process_restart -- --ignored --test-threads=1
```

An opt-in libmpv integration test uses a generated silent WAV and null audio output:

```powershell
$env:MUSCX_TEST_LIBMPV = 'C:\path\to\libmpv-2.dll'
cargo test --locked --offline libmpv_plays_pauses_and_seeks -- --ignored
```

`cargo run` defaults to the desktop package. Use `--workspace` for checks so core, FFI and relay tests are included. Desktop sources live in `crates/muscx-desktop/src`; shared catalog/network sources live in `crates/muscx-core/src`.

## Cross-device playback

Run `cargo run -p muscx-relay --locked`. The default bind address is `127.0.0.1:8787`; configure `MUSCX_RELAY_BIND` and optionally `MUSCX_RELAY_TOKEN` for another deployment. For remote access, put the relay behind a TLS reverse proxy and configure clients with `wss://`. Pair only clients using the same music server/account in one room.

Connect the relay explicitly in Settings after selecting the music server/account. Automatic account restoration does not silently rejoin a previous room. Network reconnects use backoff within that account session.

The relay assigns revisions and acknowledges explicit ownership claims. During handoff, the source pauses, pending source queue writes drain, and the target loads and seeks while paused. The target confirms readiness; the relay then commits ownership and allows playback. Failed or timed-out handoffs stay paused; press Play to resume explicitly. Rebuild both clients and the relay together after protocol changes.

Automatic queue saves are serialized and restricted to the current owner. OpenSubsonic does not provide a compare-and-swap operation for queue writes: an already-transmitted server request cannot be recalled during an unrelated takeover or network partition. The coordinated handoff path drains source writes before transferring ownership.

## Attribution

Screen designs and artwork were exported from the user-specified Stitch project. Desktop font licenses are in `crates/muscx-desktop/assets/fonts/`; the Android Lato license is in `licenses/LATO-OFL.txt`. The native input implementation adapts the Apache-2.0 GPUI input example; see `THIRD_PARTY_NOTICES.md`.

## Desktop candidate packaging

Use `./scripts/package-desktop.ps1` for a Windows portable candidate with version resources, monochrome app icon, manifest, notices, dependency inventory and checksums. It bundles the checksum-pinned official mpv 0.42.0 x64 GPL runtime; `-RuntimeDirectory C:\libmpv` reuses the matching local installation. Runtime payload hashes, licensing and provenance are recorded in the package. Use `-WithoutRuntime` for an intentionally audio-less candidate. `muscx_app.exe --demo` launches silent UI checks without reading saved sign-in. Settings includes Refresh and Copy diagnostics. [Release instructions](docs/DESKTOP_RELEASE.md) explain upgrade/removal, state migration, dependencies and remaining acceptance gates, including [native runtime source requirements](docs/DESKTOP_AUDIO_RUNTIME.md).

GitHub Actions validates the Windows desktop app, builds the portable ZIP and an Inno Setup installer, and tests installation/upgrades/uninstall on pull requests and `main` pushes. The `alpha` tag publishes an experimental GitHub prerelease with both packages, checksums and installer metadata. Matching `desktop-vVERSION` tags prepare draft releases. See the [CI and delivery instructions](docs/DESKTOP_RELEASE.md#ci-and-delivery) for versioning, artifacts and publication.
