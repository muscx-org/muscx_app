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

For an optimized standalone executable:

```powershell
cargo build --release --locked
```

On Windows, double-click `target\release\muscx_app.exe` in File Explorer to launch the app independently, without a terminal window. You can also create a shortcut to this executable or pin it to Start. Release builds use the Windows GUI subsystem; development builds retain a console for diagnostic output.

Artwork, icons, and fonts are bundled into release builds. On Windows, building requires Rust with the MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK. GPUI also has platform dependencies on Linux and macOS; this project is validated on Windows.

## Connect your music

Click the current library pill at the top right to see the active server and user, then choose **Change server**. API-key sessions are labeled when no username is available. You can also choose **Settings → Switch server**. Give the server a **Name**, then enter a Navidrome, Gonic, or OpenSubsonic server URL and username/password or API key. The toolbar, current-library pop-up, and Settings show that name. **Test connection** pings the server; **Connect** loads albums, artists, and playlists. Reverse-proxy subpaths are supported.

Password authentication uses the OpenSubsonic salted MD5 token scheme. A successful connection saves the server name, address, authentication token and salt (or API key) in the operating system credential vault (Windows Credential Manager on Windows). Your password itself is not saved. Sign-in restores automatically after app restarts or a shutdown and expires **30 days after connecting**; restarting does not extend it. **Settings → Sign out** removes saved sign-in. A failed network request preserves it, and **Retry saved sign-in** reconnects without re-entering credentials. Certificate validation remains enabled. Search requests and library loading run off the UI thread.

Real audio requires the **libmpv 2** shared library. Set an absolute path before launching:

```powershell
$env:MUSCX_LIBMPV = 'C:\path\to\libmpv-2.dll'
cargo run --locked
```

On Windows the app also checks its executable directory and absolute PATH directories. On Linux/macOS it checks the system library loader. Audio supports play/pause, next/previous, seeking, volume/mute, shuffle, repeat, ReplayGain, and server transcoding format selection. A missing audio engine or failed stream is shown in the app.

## Screens and interactions

- **Home:** compact 32-pixel category pills, 48-pixel quick album banners (four across on wider panels, two on narrower panels), and horizontally scrollable Picked for you and Recents rows with 172-pixel covers. Refresh rotates the picked albums; cards open album details.
- **Albums:** filter by title, artist, or genre; cycle sort order; switch grid/list view; open album details.
- **Album detail:** artwork, metadata, track list, playback, favorites, and add-to-queue actions. The track menu includes play next.
- **Artists:** select an artist, browse their albums, and play loaded tracks.
- **Playlist detail:** server playlist description, track list, playback, and queue actions.
- **Search:** artwork cards grouped into Songs, Albums, Artists, and Playlists, with All and category filters. All shows compact shelves; Show all opens the full category grid. Songs play directly, and album, artist, and playlist cards open their detail screens. Server search fetches songs, albums and artists; playlist search covers your loaded library.
- **Queue:** current-track artwork and metadata, jump to queued tracks, remove entries, clear the queue, shuffle, and repeat. The now-playing panel can also be toggled.
- **Lyrics:** large rounded type, active-line highlighting, and click-to-seek demo lyrics for Glass Harbor. Other tracks show an unavailable state; server lyrics are not implemented.
- **Connect:** editable name, URL and authentication fields, connection testing, error feedback, and demo entry.
- **Settings:** connection status, ReplayGain, stream format, volume, density, artwork fallbacks, and shortcut reference.

The bottom player remains visible across library screens. Click its timeline to seek. The continuous volume slider supports clicking, dragging (including all the way to zero), and scrolling; mute preserves the previous level. Its thumb appears on hover or while dragging, with the percentage shown in a hover box. Album and playlist headers use colors sampled from their cover art, with a short fade into the dark track area. The middle card keeps its rounded corners while scrolling. Controls use neutral colors. Update notifications slide in, fade out, and dismiss automatically (four seconds for updates, seven for errors). Album and track menus offer **Share album** and **Share artist**, which copy public Last.fm catalog links; the artist page also has a share link. Navigation has back and forward history. Home and Search are centered together as one group. The cards start at 20% Your Library, 60% middle content, and 20% Now Playing. Drag either divider between the cards to resize the adjacent cards; they share the available space and stop at minimum usable widths. The chosen proportions adapt when the window changes size and remain in effect while the app is open. Closing Now Playing gives its space to the middle card; press `Q` to show it again. Click an artist name to open that artist page; structured credits provide separate links for each artist. Artist links underline on hover and do not trigger playback or the surrounding album card. In the bottom player, the track title opens its album and artist names open their artist pages. The full queue remains accessible with `P` or the Queue button in Now Playing.

On Windows, the top toolbar doubles as the window bar, with minimize, maximize/restore, and close controls at the right. Drag an empty area beside the navigation or search to move the window, or double-click it to maximize/restore. The three-dot button at the left toggles Settings; click again to return to the previous screen. The Lyrics button in the bottom player works the same way, as do the `,` and `L` shortcuts.

The **Your Library** sidebar has Playlists, Artists, and Albums filter pills. Selecting one keeps only that pill visible and filters the sidebar without changing the main page. Click **×** or the selected pill to restore the full collection. Selecting an item opens its playlist, artist, or album while keeping the sidebar filter active.

| Shortcut | Action |
| --- | --- |
| `Space` | Play / pause |
| `/` | Focus search |
| `1`–`6` | Home, albums, artists, playlists, favorites, discover |
| `Q` | Toggle now-playing panel |
| `P` / `L` | Open queue / lyrics |
| `F` | Favorite current track |
| `]` / `[` | Next / previous |
| `S` | Toggle shuffle |
| `R` | Cycle repeat off / all / one |
| `,` | Settings |
| `Esc` | Leave text input / close track menu |

Shortcuts do not intercept typing in input fields. Text fields support selection, clipboard operations, Unicode, and IME composition.

## Current scope

Favorites and preferences are session-local. The initial server library loads up to 500 albums, with artwork requested as it enters the visible area. Albums and playlist tracks load when opened; artist playback uses already-loaded tracks. Server search returns up to 100 entries in each of Songs, Albums, and Artists. There is no offline download/cache, server-side favorite synchronization, or gapless playback yet. Artwork is held in memory. The demo uses representative catalog entries from the design, with actual counts rather than the design's illustrative library totals.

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

Set desktop `MUSCX_RELAY_URL` to `ws://127.0.0.1:8787/ws?room=your-room` (append `&token=...` when configured). Android exposes the relay URL in connection settings. On an emulator, use `adb reverse tcp:8787 tcp:8787` to reach the host relay through localhost.

The relay assigns revisions and acknowledges explicit ownership claims. During handoff, the source pauses, pending source queue writes drain, and the target loads and seeks while paused. The target confirms readiness; the relay then commits ownership and allows playback. Failed or timed-out handoffs stay paused; press Play to resume explicitly. Rebuild both clients and the relay together after protocol changes.

Automatic queue saves are serialized and restricted to the current owner. OpenSubsonic does not provide a compare-and-swap operation for queue writes: an already-transmitted server request cannot be recalled during an unrelated takeover or network partition. The coordinated handoff path drains source writes before transferring ownership.

## Attribution

Screen designs and artwork were exported from the user-specified Stitch project. Desktop font licenses are in `crates/muscx-desktop/assets/fonts/`; the Android Lato license is in `licenses/LATO-OFL.txt`. The native input implementation adapts the Apache-2.0 GPUI input example; see `THIRD_PARTY_NOTICES.md`.
