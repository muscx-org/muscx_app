# Muscx desktop design

Adapted from the [Spotify reference on getdesign.md](https://getdesign.md/spotify/design-md).
Apply its content-first hierarchy and geometry where they fit the native desktop app.
Muscx keeps its own name, bundled Nunito font, neutral controls and existing navigation.
Spotify green is excluded; album artwork remains the source of expressive color.

## Surfaces and color

| Role | Value | Use |
| --- | --- | --- |
| Canvas | `#000000` | Window gutters and persistent transport |
| Panel | `#121212` | Library, browsing and Now Playing panels |
| Card | `#181818` | Settings sections and listening card |
| Elevated | `#1f1f1f` | Pills, menus and supporting cards |
| Hover | `#2a2a2a` | Interactive hover and selected library rows |
| Border | `#333333` | Dividers and input boundaries |
| Text | `#ffffff` | Titles and primary text |
| Secondary | `#b3b3b3` | Artist names and supporting text |
| Muted | `#929292` | Timestamps and quiet labels |
| Accent | `#eeeeee` | Primary actions and active states |
| On accent | `#121212` | Text and icons on light controls |

The native token source is `crates/muscx-desktop/src/theme.rs`.
Use shade contrast in place of outlines on content cards and artwork. Retain input
boundaries and visible keyboard focus; focus must work on light and dark buttons.
Menus and dialogs keep strong shadows. Artwork headers retain sampled cover gradients.

## Typography, spacing and shapes

- Nunito throughout. Section headings: 24 px bold; feature headings: 18 px bold;
  card titles and actions: 14 px bold; body: 14 px; metadata: 12–13 px.
- Keep sentence case for readable actions and existing music metadata.
- Use an 8 px spacing rhythm, 16 px panel corners, 8 px card corners and 6 px
  artwork corners (4 px for small thumbnails).
- Buttons and search are full pills; transport controls are circles. Selected
  filters use the light accent with dark text. Inactive controls use charcoal.
- Cards use consistent inset artwork and a visible hover surface. Artist links
  remain independently clickable. Selected library items use a persistent surface
  and stronger title weight.

## Scope and responsive behavior

Preserve native GPUI rendering, adjustable three-panel proportions, virtualized
collections, persistent transport and existing playback behavior. The listening
card uses cover art, compact metadata and a naturally sized action. It stacks on
narrow middle panels. Search keeps a clear hover/focus outline. Check Home, album
detail, library selection, settings, queue and the 1024 × 680 minimum window.
