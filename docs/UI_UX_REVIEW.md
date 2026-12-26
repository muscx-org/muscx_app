# Muscx desktop UI/UX review

Reviewed on 2026-12-26 against the running native Windows app and the current desktop source.

## Assessment

Muscx has a coherent visual foundation: soft Nunito typography, rounded dark surfaces, artwork-led collection headers, a persistent player, and useful direct artist/album links. The largest gains now come from clearer interaction rules, stronger library-management workflows, and layouts that adapt to the task and available space.

The design direction should remain a calm, personal music library. Keep the current native GPUI implementation and rounded typography. Let artwork supply visual variety; strengthen hierarchy through spacing, weight, contrast, and consistent controls.

## Review scope and evidence

- Opened `outputs/desktop-build/release/muscx_app.exe`, the newer release candidate, rather than the older executable under `target/release`.
- The saved Navidrome session restored. Inspected Home, Albums, a loaded album, a loaded 110-song playlist, artist details, populated search results, Settings, an empty Queue, and unavailable Lyrics.
- Compared the original roughly 1440-pixel window, a roughly 1062-pixel window, and a maximized roughly 1920-pixel window. These are captured window dimensions, not a comprehensive DPI/device matrix.
- Opened a track action menu, navigated through artist links and library controls, and compared browsing with Now Playing open and closed.
- Requested the Windows accessibility tree. It exposed the application window and native window controls, with no content-level app controls in that observation. This warrants a dedicated accessibility investigation; no screen-reader acceptance test was performed.
- Cross-checked recommendations against `crates/muscx-desktop/src/ui.rs`, `app.rs`, `layout.rs`, and the shared server API. Existing filtering, grid/list view, density, keyboard handlers, favorites synchronization, state persistence, virtualized rows, request generations, and search debounce were taken into account.
- No music was played or downloaded. No playlists, favorites, server configuration, or source implementation were changed. No performance benchmark was run.
- Automated multi-character entry and modified keyboard chords did not reliably produce the intended text. Search results were inspected for the query actually entered; this is not evidence that normal typing or paste is broken for users.

## Priority 1: Make everyday interactions predictable

### 1. Use an adaptive browsing layout

**Observed:** An empty Now Playing panel occupies about one fifth of the default width. It repeats the empty state already visible in the bottom player. At the narrow width, sidebar names become difficult to distinguish, filter pills wrap, and the queue heading crowds Save/Resume; Open is no longer visible in that row. Closing the right panel immediately gives results more room.

**Change:** Start without the right panel when there is no active session, while respecting a user's explicit panel preference. On narrower windows, present Now Playing/Queue as a drawer. Use content width to choose the layout; a starting breakpoint around 1200 pixels should be tuned against actual content and DPI. Offer a compact sidebar and a one-click layout reset alongside the existing resizable dividers.

**Success check:** At the supported minimum width, no queue action is clipped, the player remains usable, and primary browsing content remains readable. Opening or closing a drawer preserves selection and scroll position.

### 2. Replace inline track menus with anchored popovers

**Observed:** Opening the ellipsis for Back in Black inserts a large action card above the track and shifts the row and following sections downward.

**Change:** Anchor a compact menu to its trigger without changing document flow. Keep Play next, Add to queue, Add to playlist, Favorite, and navigation actions in consistent positions. Separate sharing and destructive actions. Support Escape, outside click, keyboard navigation, viewport collision handling, and focus return.

**Success check:** The track stays at the same screen position while its menu opens and closes, including near the bottom of a scrolled list.

### 3. Clarify icons and control states

**Observed/source:** Settings is hidden behind the top-left ellipsis. Album controls contain several unlabeled symbols. Shared icon buttons use small targets and no tooltip helper was found. Some settings that look like dropdowns cycle values on click.

**Change:** Provide descriptive tooltips with shortcuts, descriptive accessibility names, and larger invisible hit areas. Use actual choice menus for sort, ReplayGain, and streaming format. Use switches for binary appearance preferences. Distinguish active shuffle/repeat/favorite states with shape or an indicator as well as tone. Disable unavailable actions with an explanation.

**Success check:** A new user can identify Settings, add-to-queue, play-next, shuffle, repeat mode, and panel visibility without trial clicks.

### 4. Treat accessibility as a release requirement

**Observed/source:** The Windows accessibility snapshot lacked content controls. The source already has Tab focus and Enter/Space activation on several shared helpers, but these do not establish screen-reader support or complete keyboard traversal.

**Change:** Investigate the GPUI-to-Windows accessibility path. Expose names, roles, values, selected/toggled/disabled states, and loading/error announcements. Make lists navigable with arrows, allow keyboard adjustment of volume/seek, provide visible focus, and return focus after menus and dialogs close. Check secondary text contrast, text scaling, reduced motion, and multilingual input.

**Success check:** With a keyboard and Narrator, a user can find a track, inspect it, queue it, favorite it, adjust playback, and recover from an error. Validate this manually; source inspection alone is insufficient.

## Priority 2: Complete the core music-library experience

### 5. Expose playlist creation and editing

**Observed/source:** The inspected desktop surfaces support browsing/playback/queue actions, but no desktop calls to create/update/delete playlist APIs were found. Those APIs already exist in the shared core.

**Change:** Add Create playlist, Add to playlist with search and a new-playlist option, rename/description editing, track removal, and ordering. Expose ownership/capability restrictions for read-only playlists. Add multi-select, Shift-range selection, drag-and-drop to playlists/queue, and keyboard alternatives. Supply Undo for reversible removals and clear feedback for server failures.

**Success check:** Build and edit a playlist entirely in the desktop app; reconnect and verify the result. A failed write must not silently look successful.

### 6. Make search optimized for finding songs

**Observed:** Songs and albums both appear as large artwork cards. Song titles truncate, and artwork consumes much of the vertical space. Category filters and Show all already exist.

**Change:** Keep artwork grids for albums and playlists. Use compact song rows with title, artist, album, duration, and explicit actions; optionally retain a card view. Add a strong best-match area, search history, a visible clear button, and useful no-result recovery. Where available, show local matches immediately while server results arrive. Label paginated counts as loaded counts or use server totals so a page of 100 songs does not imply an exact total.

**Success check:** A user can distinguish two recordings of the same song and queue the desired one without opening multiple pages. Stale results never replace a newer query.

### 7. Give Home a purpose beyond repeating the collection

**Observed:** Quick albums, From your library, and Recently added show overlapping releases. The page is visually attractive but offers limited help deciding what to play.

**Change:** Prioritize Continue listening when a resumable session exists, Recently played when history exists, Recently added, and a clearly explained rediscovery shelf. Allow pinned albums/playlists and shelf customization. Use accurate labels such as From your library when selection is not personalized. Keep a clear hierarchy and avoid duplicating the same few releases across the first viewport.

**Success check:** Returning listeners can resume in one action and reach a pinned favorite without searching. A fresh account gets a useful alternative rather than empty personalized shelves.

### 8. Make queue and device actions self-explanatory

**Observed:** Queue exists both as a right panel and a full page. Save/Resume/Open appear even in the empty context. Settings exposes a relay WebSocket URL and connection terminology. Cross-device implementation already exists; device handoff should not be described as entirely missing.

**Change:** Give the player a clear device button opening a picker for this computer and available Muscx devices. Distinguish an OS audio-output choice from a remote playback handoff. Put relay setup under advanced connection settings, with a guided setup path. Show Connecting, Waiting for device, Transferring, Active on device, and recovery states. Make Save/Resume explicitly refer to the server queue. Keep the side queue lightweight and reserve editing/reordering for its expanded view.

**Success check:** A user understands where playback will occur before acting, and a failed transfer has a clear recovery path. Two-device behavior needs real acceptance testing.

### 9. Improve artist pages and metadata presentation

**Observed:** Opening an artist adds another artist index inside the central pane alongside the existing library sidebar. Missing artist art falls back to initials. Copy such as Loaded track preview and 1 albums exposes implementation details or grammatical roughness. A long playlist name breaks in the middle of a word; multi-hour duration appears as 417:03.

**Change:** Make a clicked artist open a focused detail page; keep the artist index in the Artists browsing view or make it collapsible. Use available server artist images, separate albums/singles where metadata permits, and show useful songs/history without claiming completeness for partial data. Use natural labels such as Songs in your library. Handle singular/plural counts, long titles, Unicode, and durations such as 6 hr 57 min. Offer rename for owned playlists while preserving actual stored names.

**Success check:** Names remain distinguishable at narrow widths and larger text sizes. An artist detail page makes its scope and available actions clear.

## Priority 3: Polish feedback, responsiveness, and distinctive features

### 10. Stabilize loading and recovery

**Observed:** Collection pages briefly show Loading tracks while recommendations occupy the area below. Once tracks arrive, those sections move. Cover artwork initially uses typographic fallbacks before loading.

**Change:** Reserve the expected track-list region with skeleton rows, distinguish loading covers from genuinely missing art, and retain useful cached content during refresh. Put failed-resource Retry near the resource. Use actionable empty states, and distinguish offline, empty, loading, unavailable, and failed states. Keep background connection status separate from transient notifications.

**Success check:** Delayed tracks and artwork do not cause disruptive layout jumps. A disconnected server offers a clear retry path without implying cached music is playable offline.

### 11. Simplify Settings and production copy

**Observed/source:** The first Settings viewport emphasizes server and relay setup before common playback preferences. Lyrics opens to a message about Glass Harbor demo lyrics even in the connected-library context. The UI has different labels for related concepts, including Favorites/Favourites/Favourite Songs.

**Change:** Group Settings into Playback, Appearance, Library, Connections, and Advanced; add a small navigation list as the page grows. Put frequent preferences before advanced transport setup. Use consistent regional spelling and action labels. When no song is selected, Lyrics should say Play a song to view lyrics. If server lyrics are unsupported, explain that directly and offer useful navigation; keep demo-specific copy in demo mode.

**Success check:** A connected user never needs to interpret demo or transport implementation details to understand the current state.

### 12. Profile responsiveness before adding more visual effects

**Source:** Virtualized lists, bounded artwork handling, background requests, search generations, a 400 ms search debounce, and conditional notifications already provide useful foundations. No benchmark in this review establishes a performance defect.

**Change:** Measure scrolling/frame time with large collections, slow-server search and cancellation, memory during artwork browsing, and idle CPU with playback paused and the window minimized. Investigate repeated per-render allocation/filtering or cover decoding only if profiling identifies it. Optimize placeholder-to-cover transitions and prefetch nearby visible content within existing bounds.

**Success check:** Establish a repeatable baseline before setting performance budgets. For a chosen 60 Hz test device, target smooth scrolling within its frame budget and immediate local feedback while network work remains asynchronous.

### 13. Add distinguishing features after the foundations

Suggested order, subject to actual user needs and server support:

1. Offline albums/playlists with download progress, storage controls, retry, and clear availability.
2. Server-provided synchronized/plain lyrics with proper unavailable states.
3. Rule-based smart playlists and useful history-based rediscovery, with truthful explanations.
4. A compact mini-player and focused Now Playing view.
5. Sleep timer, local output selection, and additional playback preferences after device testing.

Do not add every feature at once. Validate the complete journey from discovery to queueing to playlist management first.

## Suggested implementation sequence

| Pass | Scope | Relative effort | Exit condition |
| --- | --- | --- | --- |
| 1 | Anchored menus, tooltips/control states, adaptive empty panel, copy and choice controls | Small to medium | No moving menus or clipped primary actions at supported widths |
| 2 | Accessibility investigation and shared component improvements | Medium to large; framework dependent | Core keyboard and screen-reader journey passes |
| 3 | Playlist editor, multi-select, queue ordering, song-focused search | Medium to large | A complete library-management journey works and survives reconnect |
| 4 | Home relevance, focused artist pages, device picker, stable loading | Medium to large | Returning-user and slow-server journeys are clear |
| 5 | Offline/lyrics/mini-player based on demand, plus measured optimization | Large; capability dependent | Each feature has complete success, failure, and recovery states |

Effort is relative scope, not a calendar estimate. Build these improvements into shared GPUI menu, button, field, list-row, feedback, and panel components so behavior remains consistent across screens.

## Validation before calling the experience polished

- Test the core journeys with first-time and returning listeners, including a large library and ambiguous track names.
- Check the supported minimum window, common desktop widths, and 125/150/200 percent scaling with long multilingual names.
- Verify keyboard-only use, Narrator, text entry/paste/IME, and focus restoration on the actual Windows runtime.
- Exercise loading, timeouts, disconnected servers, read-only playlists, rejected playlist writes, and unavailable devices.
- Measure task completion, misclicks, unexpected navigation, perceived waiting, frame time, idle CPU, and memory. Compare before and after rather than relying only on visual preference.

This review recommends changes; it does not claim those changes, runtime performance targets, screen-reader support, real audio, offline playback, or cross-device acceptance have been implemented or verified.
