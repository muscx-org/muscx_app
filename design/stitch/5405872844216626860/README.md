# Desktop design references

Source: https://stitch.withgoogle.com/projects/5405872844216626860

Only the eight screen titles containing `desktop` (case insensitive) were downloaded. Mobile screen files were not fetched. `screens.json` records their exact resource names.

- [Home](home-desktop.html)
- [Library](library-desktop.html)
- [Search](search-desktop.html)
- [Album Detail](album-detail-desktop.html)
- [Playlist Detail](playlist-detail-desktop.html)
- [Queue](queue-desktop.html)
- [Lyrics](lyrics-desktop.html)
- [Settings](settings-desktop.html)

The original HTML exports are preserved verbatim, including embedded images. Artwork was also extracted to `assets/art/` for the native renderer. Stitch returned empty screenshot resources for these screens.

The native GPUI implementation follows the black surfaces, peach accents, rounded three-column shell, global search, library sidebar, persistent player, and now-playing panel. All active app typography uses bundled Nunito instead of the reference fonts (Libre Baskerville, Lato, and Red Hat Mono). Font source: https://github.com/google/fonts/tree/main/ofl/nunito; license: `assets/fonts/nunito-OFL.txt`.

Demo catalog names and artwork follow these references. Counts reflect the smaller demo catalog. Downloads, storage management, scrobbling, server lyrics, account profile editing, and light/system themes are not implemented. Demo lyric timings are illustrative. Existing server connection, streaming, search, queue, and audio settings continue to use native controls.
