use crate::{
    app::{LibraryFilter, Muscx},
    input::TextInput,
    layout::{DIVIDER_WIDTH, Divider, PanelDrag, PanelSizes},
    library_editor::{Choice, PlaylistDialog, collection_duration, collection_rows, counted},
    model::*,
    theme::*,
};
use gpui::{prelude::*, *};

// Existing status roles remain neutral alongside the adapted reference palette.
const GREEN: u32 = 0xd0d0d0;
const PINK: u32 = 0xdddddd;
const ORANGE: u32 = 0xbcbcbc;

fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
/// Prevent GPUI from translating vertical wheel input into horizontal shelf
/// movement (or horizontal input into vertical page movement).
fn scroll_axis_only<T: Styled>(mut element: T) -> T {
    element.style().restrict_scroll_to_axis = Some(true);
    element
}
fn panel() -> Div {
    col().p_5().gap_4().rounded(px(CARD_RADIUS)).bg(rgb(CARD))
}
fn text(value: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .whitespace_normal()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(crate::label::LabelText(value.into()))
}
fn caption(value: impl Into<SharedString>, color: u32) -> Div {
    text(value, 12., color).font_family(FONT)
}
fn heading(value: impl Into<SharedString>, size: f32) -> Div {
    text(value, size, TEXT)
        .font_family(FONT)
        .font_weight(FontWeight::BOLD)
}
fn icon(name: &str, size: f32, color: u32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(size))
        .text_color(rgb(color))
        .flex_shrink_0()
}
fn rule() -> Div {
    div().w_full().h(px(1.)).bg(rgb(BORDER)).flex_shrink_0()
}
fn titlebar_drag_region(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .h_full()
        .window_control_area(WindowControlArea::Drag)
}
fn badge(value: impl Into<SharedString>, color: u32) -> Div {
    caption(value, color)
        .px_2()
        .py_1()
        .rounded_full()
        .bg(rgb(ELEV))
        .border_1()
        .border_color(rgb(BORDER))
}
fn field(input: &Entity<TextInput>, cx: &App) -> Stateful<Div> {
    let focus = input.focus_handle(cx);
    div()
        .id(("field", input.entity_id()))
        .w_full()
        .px_3()
        .py_2()
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(BG))
        .track_focus(&focus)
        .focus(|style| style.border_color(rgb(TEXT)))
        .child(input.clone())
        .cursor_text()
        .on_click(move |_, window, _| window.focus(&focus))
}

fn shade(color: u32, strength: f32) -> u32 {
    let channel = |shift: u32| (((color >> shift) & 255_u32) as f32 * strength).round() as u32;
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

// GPUI's content masks clip to rectangles, so cover the outside of each rounded
// corner after painting the scrolling children and sticky header.
fn card_corner_mask() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |bounds, _, window, _| {
            let radius = PANEL_RADIUS;
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
                let position = |x: f32, y: f32| {
                    bounds.origin
                        + point(
                            px(if right { width - x } else { x }),
                            px(if bottom { height - y } else { y }),
                        )
                };
                let mut path = PathBuilder::fill();
                path.move_to(position(0., 0.));
                for step in 0..=32 {
                    let angle = -std::f32::consts::FRAC_PI_2
                        - std::f32::consts::FRAC_PI_2 * step as f32 / 32.;
                    path.line_to(position(
                        radius + radius * angle.cos(),
                        radius + radius * angle.sin(),
                    ));
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(BG));
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

#[derive(Clone)]
struct TrackDrag {
    tracks: Vec<Track>,
}
impl Render for TrackDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        caption(format!("Add {}", counted(self.tracks.len(), "song")), TEXT)
            .p_3()
            .rounded(px(8.))
            .bg(rgb(ELEV))
            .shadow_lg()
    }
}

#[derive(Clone)]
struct QueueDrag {
    from: usize,
    tracks: std::sync::Arc<Vec<Track>>,
}
impl Render for QueueDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        caption(self.tracks[self.from].title.clone(), TEXT)
            .p_3()
            .rounded(px(8.))
            .bg(rgb(ELEV))
            .shadow_lg()
    }
}

struct ControlTooltip(SharedString);
impl Render for ControlTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        text(self.0.clone(), 12., TEXT)
            .px_3()
            .py_2()
            .rounded(px(8.))
            .bg(rgb(ELEV))
            .border_1()
            .border_color(rgb(BORDER))
            .shadow_lg()
    }
}
fn control_label(glyph: &str, _active: bool, _repeat: u8) -> String {
    match glyph {
        "settings" => "Settings (,)".into(),
        "more" => "More actions".into(),
        "home" => "Home (1)".into(),
        "back" => "Back".into(),
        "forward" => "Forward".into(),
        "shuffle" => "Toggle shuffle (S)".into(),
        "repeat" => "Repeat mode (R): off, queue, one song".into(),
        "heart" => "Toggle favorite (F)".into(),
        "queue" => "Toggle queue (Q / P)".into(),
        "next" => "Next track (])".into(),
        "previous" | "prev" => "Previous track ([)".into(),
        "play" => "Play (Space)".into(),
        "pause" => "Pause (Space)".into(),
        "volume" => "Mute / unmute".into(),
        "lyrics" => "Lyrics (L)".into(),
        "close" => "Close (Escape)".into(),
        "circle-plus" => "Pin collection to Home".into(),
        "circle-check" => "Unpin collection from Home".into(),
        "search" => "Find songs".into(),
        "plus" => "Add to queue".into(),
        _ => glyph.replace('-', " "),
    }
}

#[derive(Clone, Copy)]
enum SidebarItem {
    Favorites,
    Playlist(usize),
    Album(usize),
    Artist(usize),
}
impl SidebarItem {
    fn index(self) -> usize {
        match self {
            Self::Favorites => 0,
            Self::Playlist(i) => i * 3 + 1,
            Self::Album(i) => i * 3 + 2,
            Self::Artist(i) => i * 3 + 3,
        }
    }
}

impl Muscx {
    fn selection_actions(&self, cx: &Context<Self>) -> Div {
        row()
            .gap_2()
            .flex_wrap()
            .child(caption(
                format!("{} selected", self.selected_tracks.len()),
                TEXT,
            ))
            .child(self.button(
                "selection-queue",
                "Add to queue",
                Some("queue"),
                false,
                cx,
                |s, _, _| {
                    s.enqueue(s.selected_tracks.clone(), false);
                    s.message("Selection added to queue", false);
                },
            ))
            .child(self.button(
                "selection-playlist",
                "Add to playlist…",
                Some("playlist"),
                false,
                cx,
                |s, w, cx| {
                    s.open_playlist_dialog(PlaylistDialog::Add(s.selected_tracks.clone()), w, cx)
                },
            ))
            .child(self.button(
                "selection-clear",
                "Clear selection",
                None,
                false,
                cx,
                |s, _, _| {
                    s.selected_tracks.clear();
                    s.track_selection_anchor = None;
                },
            ))
    }
    fn popup(&self, cx: &Context<Self>) -> impl IntoElement {
        let entries = self.menu_entries();
        let count = entries.len();
        anchored()
            .position(self.menu_anchor)
            .snap_to_window_with_margin(px(8.))
            .child(
                col()
                    .id("action-popover")
                    .track_focus(&self.menu_focus)
                    .occlude()
                    .w(px(264.))
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .map(scroll_axis_only)
                    .p_2()
                    .gap_1()
                    .rounded(px(12.))
                    .bg(rgb(ELEV))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|s, _, w, cx| s.close_popup(w, cx)))
                    .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                        match e.keystroke.key.as_str() {
                            "down" => s.menu_index = (s.menu_index + 1) % count.max(1),
                            "up" => {
                                s.menu_index =
                                    (s.menu_index + count.saturating_sub(1)) % count.max(1)
                            }
                            "home" => s.menu_index = 0,
                            "end" => s.menu_index = count.saturating_sub(1),
                            "enter" | "space" => {}
                            "escape" => s.close_popup(w, cx),
                            "tab" => {
                                s.close_popup(w, cx);
                                if e.keystroke.modifiers.shift {
                                    w.focus_prev();
                                } else {
                                    w.focus_next();
                                }
                            }
                            _ => {}
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .on_key_up(cx.listener(|s, e: &KeyUpEvent, w, cx| {
                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            if let Some((_, action)) = s.menu_entries().get(s.menu_index) {
                                s.run_menu_action(action.clone(), w, cx);
                            }
                        }
                    }))
                    .children(entries.into_iter().enumerate().map(|(i, (label, action))| {
                        text(label.clone(), 13., TEXT)
                            .id(("popover-item", i))
                            .px_3()
                            .py_2()
                            .rounded(px(6.))
                            .bg(rgb(if self.menu_index == i { BORDER } else { ELEV }))
                            .when(label.starts_with("Share") && i > 0, |el| {
                                el.border_t_1().border_color(rgb(BORDER))
                            })
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(BORDER)))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.run_menu_action(action.clone(), w, cx);
                                cx.stop_propagation();
                            }))
                    })),
            )
    }
    fn edit_details_modal(&self, playlist: &Playlist, cx: &Context<Self>) -> AnyElement {
        div()
            .id("playlist-details-backdrop")
            .absolute()
            .inset_0()
            .size_full()
            .bg(rgba(0x000000bb))
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                col()
                    .id("playlist-details-dialog")
                    .track_focus(&self.menu_focus)
                    .w(px(568.))
                    .max_w_full()
                    .max_h(relative(0.95))
                    .overflow_y_scroll()
                    .map(scroll_axis_only)
                    .p_6()
                    .gap_5()
                    .rounded(px(14.))
                    .bg(rgb(ELEV))
                    .shadow_lg()
                    .child(
                        row()
                            .justify_between()
                            .child(heading("Edit details", 24.))
                            .child(
                                self.ib(
                                    "close-playlist-details",
                                    "close",
                                    false,
                                    cx,
                                    |s, w, cx| s.close_playlist_dialog(w, cx),
                                )
                                .track_focus(&self.dialog_first_focus),
                            ),
                    )
                    .child(
                        row()
                            .items_start()
                            .gap_4()
                            .flex_shrink_0()
                            .child(self.playlist_artwork(playlist, 176.))
                            .child(
                                col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_3()
                                    .child(
                                        col().gap_1().child(caption("Name", SECONDARY)).child(
                                            field(&self.playlist_name, cx)
                                                .rounded(px(6.))
                                                .bg(rgb(0x333333))
                                                .border_0(),
                                        ),
                                    )
                                    .child(
                                        col()
                                            .gap_1()
                                            .child(caption("Description", SECONDARY))
                                            .child(
                                                field(&self.playlist_comment, cx)
                                                    .h(px(112.))
                                                    .rounded(px(6.))
                                                    .bg(rgb(0x333333))
                                                    .border_0(),
                                            ),
                                    ),
                            ),
                    )
                    .when_some(self.playlist_error.clone(), |el, error| {
                        el.child(text(error, 13., TEXT))
                    })
                    .child(
                        row()
                            .justify_end()
                            .gap_3()
                            .flex_shrink_0()
                            .when(self.playlist_write_pending, |el| {
                                el.child(caption("Saving…", SECONDARY))
                            })
                            .child(
                                self.button(
                                    "save-playlist-details",
                                    "Save",
                                    None,
                                    true,
                                    cx,
                                    |s, _, cx| s.save_playlist_dialog(cx),
                                )
                                .track_focus(&self.dialog_last_focus)
                                .h(px(44.))
                                .px_6()
                                .min_w(px(100.))
                                .when(self.playlist_write_pending, |el| {
                                    el.opacity(0.5).cursor_default()
                                }),
                            ),
                    ),
            )
            .into_any_element()
    }
    fn playlist_modal(&self, cx: &Context<Self>) -> AnyElement {
        let dialog = self.playlist_dialog.as_ref().unwrap();
        if let PlaylistDialog::Edit(playlist) = dialog {
            return self.edit_details_modal(playlist, cx);
        }
        let query = self.playlist_search.read(cx).content.to_lowercase();
        let add = matches!(dialog, PlaylistDialog::Add(_));
        div()
            .id("playlist-dialog-backdrop")
            .absolute()
            .inset_0()
            .size_full()
            .bg(rgba(0x000000bb))
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                col()
                    .id("playlist-dialog")
                    .w(px(568.))
                    .max_w_full()
                    .max_h(relative(0.95))
                    .overflow_y_scroll()
                    .map(scroll_axis_only)
                    .track_focus(&self.menu_focus)
                    .p_5()
                    .gap_4()
                    .rounded(px(14.))
                    .bg(rgb(ELEV))
                    .shadow_lg()
                    .child(
                        row()
                            .justify_between()
                            .child(heading(
                                if add {
                                    "Add to playlist"
                                } else {
                                    "Create playlist"
                                },
                                22.,
                            ))
                            .child(
                                self.ib("close-playlist-editor", "close", false, cx, |s, w, cx| {
                                    s.close_playlist_dialog(w, cx)
                                })
                                .track_focus(&self.dialog_first_focus),
                            ),
                    )
                    .when(self.playlist_write_pending, |el| {
                        el.child(caption("Saving…", SECONDARY))
                    })
                    .when_some(self.playlist_error.clone(), |el, error| {
                        el.child(text(error, 13., TEXT))
                    })
                    .when(add, |el| {
                        el.child(field(&self.playlist_search, cx))
                            .child(self.button(
                                "add-create-playlist",
                                "New playlist…",
                                Some("plus"),
                                false,
                                cx,
                                |s, w, cx| {
                                    if s.playlist_write_pending {
                                        return;
                                    }
                                    if let Some(PlaylistDialog::Add(tracks)) =
                                        s.playlist_dialog.take()
                                    {
                                        s.open_playlist_dialog(PlaylistDialog::New(tracks), w, cx);
                                    }
                                },
                            ))
                            .child(
                                col().gap_2().children(
                                    self.library
                                        .playlists
                                        .iter()
                                        .filter(|p| p.name.to_lowercase().contains(&query))
                                        .enumerate()
                                        .map(|(i, playlist)| {
                                            let writable = self.playlist_writable(playlist);
                                            let playlist = playlist.clone();
                                            self.button(
                                                ("add-to-playlist-choice", i),
                                                &playlist.name.clone(),
                                                Some("playlist"),
                                                false,
                                                cx,
                                                move |s, _, _| s.add_to_playlist(playlist.clone()),
                                            )
                                            .w_full()
                                            .when(!writable || self.playlist_write_pending, |el| {
                                                el.opacity(0.5).cursor_default()
                                            })
                                        }),
                                ),
                            )
                            .when(
                                !self
                                    .library
                                    .playlists
                                    .iter()
                                    .any(|p| p.name.to_lowercase().contains(&query)),
                                |el| {
                                    el.child(caption(
                                        "No matching playlists. Create one above.",
                                        SECONDARY,
                                    ))
                                },
                            )
                    })
                    .when(!add, |el| {
                        el.child(
                            col()
                                .gap_2()
                                .child(caption("Name", SECONDARY))
                                .child(field(&self.playlist_name, cx)),
                        )
                        .child(self.button(
                            "save-playlist",
                            "Save",
                            None,
                            true,
                            cx,
                            |s, _, cx| s.save_playlist_dialog(cx),
                        ))
                    })
                    .child(
                        self.button(
                            "cancel-playlist-editor",
                            "Cancel",
                            None,
                            false,
                            cx,
                            |s, w, cx| s.close_playlist_dialog(w, cx),
                        )
                        .track_focus(&self.dialog_last_focus),
                    ),
            )
            .into_any_element()
    }
    fn virtual_list<R: IntoElement>(
        &self,
        id: impl Into<ElementId>,
        count: usize,
        cx: &Context<Self>,
        render: impl 'static + Fn(std::ops::Range<usize>, &mut Window, &mut App) -> Vec<R>,
    ) -> UniformList {
        let id = id.into();
        let (handle, focus) = self
            .virtual_scrolls
            .borrow_mut()
            .entry(id.clone())
            .or_insert_with(|| (UniformListScrollHandle::default(), cx.focus_handle()))
            .clone();
        let keys = handle.clone();
        uniform_list(id, count, render)
            .map(scroll_axis_only)
            .track_scroll(handle)
            .track_focus(&focus)
            .tab_index(0)
            .on_key_down(cx.listener(move |_, event: &KeyDownEvent, _, cx| {
                if count == 0 {
                    return;
                }
                let top = {
                    let state = keys.0.borrow();
                    state
                        .deferred_scroll_to_item
                        .as_ref()
                        .map(|d| d.item_index)
                        .unwrap_or_else(|| state.base_handle.logical_scroll_top().0)
                };
                let target = match event.keystroke.key.as_str() {
                    "down" => top.saturating_add(1),
                    "up" => top.saturating_sub(1),
                    "pagedown" => top.saturating_add(8),
                    "pageup" => top.saturating_sub(8),
                    "home" => 0,
                    "end" => count - 1,
                    _ => return,
                };
                keys.scroll_to_item_strict(target.min(count - 1), ScrollStrategy::Top);
                cx.stop_propagation();
                cx.notify();
            }))
    }

    fn page_track_rows<R: IntoElement>(
        &self,
        count: usize,
        row_height: f32,
        cx: &Context<Self>,
        render: impl 'static + Fn(std::ops::Range<usize>, &mut Window, &mut App) -> Vec<R>,
    ) -> Stateful<Div> {
        let scroll = self.detail_scroll.clone();
        div()
            .id("page-song-list")
            .w_full()
            .flex_shrink_0()
            .focusable()
            .tab_index(0)
            .on_key_down(cx.listener(move |_, event: &KeyDownEvent, _, cx| {
                let offset = scroll.offset();
                let y = match event.keystroke.key.as_str() {
                    "up" => offset.y + px(row_height),
                    "down" => offset.y - px(row_height),
                    "pageup" => offset.y + px(row_height * 8.),
                    "pagedown" => offset.y - px(row_height * 8.),
                    "home" => px(0.),
                    "end" => Pixels::MIN,
                    _ => return,
                };
                scroll.set_offset(point(offset.x, y.min(px(0.))));
                cx.stop_propagation();
                cx.notify();
            }))
            .child(crate::page_rows::PageRows {
                count,
                row_height,
                render: Box::new(move |range, window, app| {
                    render(range, window, app)
                        .into_iter()
                        .map(IntoElement::into_any_element)
                        .collect()
                }),
            })
    }
    fn cover_tint(&self, art: &str) -> u32 {
        self.cover_colors.get(art).copied().unwrap_or(0x282828)
    }
    fn cover_gradient(&self, art: &str) -> Background {
        linear_gradient(
            180.,
            linear_color_stop(rgb(shade(self.cover_tint(art), 0.36)), 0.),
            linear_color_stop(rgb(PANEL), 1.),
        )
    }
    fn cover_header_gradient(&self, art: &str) -> Background {
        linear_gradient(
            180.,
            linear_color_stop(rgb(self.cover_tint(art)), 0.),
            linear_color_stop(rgb(shade(self.cover_tint(art), 0.6)), 1.),
        )
    }
    fn page_art(&self) -> String {
        match &self.page {
            Page::Album(id) => self
                .library
                .albums
                .iter()
                .find(|a| &a.id == id)
                .map(|a| a.cover_art.clone()),
            Page::Playlist(id) => self
                .library
                .playlists
                .iter()
                .find(|p| &p.id == id)
                .map(|p| {
                    if !p.cover_art.is_empty() {
                        p.cover_art.clone()
                    } else {
                        self.library
                            .playlist_covers(p)
                            .first()
                            .map(|(art, _)| art.clone())
                            .unwrap_or_default()
                    }
                }),
            _ => None,
        }
        .unwrap_or_default()
    }
    fn panel_divider(
        &self,
        divider: Divider,
        sizes: PanelSizes,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let group = match divider {
            Divider::Left => "left-panel-divider",
            Divider::Right => "right-panel-divider",
        };
        let active = self.panel_drag.is_some_and(|drag| drag.divider == divider);
        div()
            .id(group)
            .group(group)
            .w(px(DIVIDER_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeColumn)
            .child(
                div()
                    .w(px(2.))
                    .h_full()
                    .rounded_full()
                    .bg(rgb(MUTED))
                    .opacity(if active { 0.8 } else { 0. })
                    .group_hover(group, |style| style.opacity(0.6)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, event: &MouseDownEvent, window, cx| {
                    window.focus(&s.focus);
                    s.volume_dragging = false;
                    s.panel_drag = Some(PanelDrag {
                        divider,
                        start_x: event.position.x.into(),
                        sizes,
                    });
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
    }
    fn volume_slider(&self, cx: &Context<Self>) -> Stateful<Div> {
        let bounds = self.volume_bounds.clone();
        let ratio = if self.muted {
            0.
        } else {
            self.volume as f32 / 100.
        };
        div()
            .id("volume-slider")
            .focusable()
            .tab_index(0)
            .when(self.keyboard_focus_visible, |el| {
                el.focus(|style| style.bg(rgb(0x303030)))
            })
            .group("volume-slider")
            .relative()
            .w(px(60.))
            .h(px(24.))
            .flex_shrink_0()
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(10.))
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgb(BORDER)),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(10.))
                    .w(relative(ratio))
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgb(TEXT)),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(ratio))
                    .ml(-px(5.))
                    .top(px(7.))
                    .size(px(10.))
                    .rounded_full()
                    .bg(rgb(TEXT))
                    .when(!self.volume_dragging, |el| {
                        el.invisible()
                            .group_hover("volume-slider", |style| style.visible())
                    }),
            )
            .child(
                caption(
                    format!("{}%", if self.muted { 0 } else { self.volume }),
                    TEXT,
                )
                .absolute()
                .bottom(px(32.))
                .left(relative(ratio))
                .ml(-px(24.))
                .w(px(48.))
                .py_1()
                .text_center()
                .rounded(px(6.))
                .bg(rgb(ELEV))
                .shadow_lg()
                .when(!self.volume_dragging, |el| {
                    el.invisible()
                        .group_hover("volume-slider", |style| style.visible())
                }),
            )
            .child(
                canvas(
                    move |area, _, _| *bounds.borrow_mut() = area,
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, event: &MouseDownEvent, _, cx| {
                    s.volume_dragging = true;
                    s.volume_at(event.position);
                    cx.notify();
                }),
            )
            .on_scroll_wheel(cx.listener(|s, event: &ScrollWheelEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.)).y;
                if delta != px(0.) {
                    s.set_volume(
                        (s.volume as i32 + if delta > px(0.) { 5 } else { -5 }).clamp(0, 100)
                            as u32,
                    );
                }
                cx.stop_propagation();
                cx.notify();
            }))
    }
    fn button(
        &self,
        id: impl Into<ElementId>,
        label: &str,
        glyph: Option<&str>,
        primary: bool,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let bounds = std::rc::Rc::new(std::cell::RefCell::new(Bounds::<Pixels>::default()));
        let paint_bounds = bounds.clone();
        let action = std::rc::Rc::new(
            move |s: &mut Self, w: &mut Window, cx: &mut Context<Self>| {
                action(s, w, cx);
                s.prepare_popup(*bounds.borrow(), w, cx);
            },
        );

        let tooltip: SharedString = if label.is_empty() {
            control_label(glyph.unwrap_or(""), false, self.repeat)
        } else {
            label.to_owned()
        }
        .into();
        row()
            .relative()
            .child(
                canvas(
                    move |area, _, _| *paint_bounds.borrow_mut() = area,
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .id(id)
            .focusable()
            .tab_index(0)
            .when(label.is_empty(), |el| {
                el.tooltip(move |_, cx| cx.new(|_| ControlTooltip(tooltip.clone())).into())
            })
            .when(self.keyboard_focus_visible, |el| {
                el.focus(|style| style.border_color(rgb(if primary { ON_ACCENT } else { TEXT })))
            })
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            }))
            .gap_2()
            .px_4()
            .h(px(36.))
            .flex_shrink_0()
            .rounded_full()
            .border_1()
            .border_color(transparent_black())
            .bg(rgb(if primary { ACCENT } else { ELEV }))
            .text_size(px(14.))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(if primary { ON_ACCENT } else { TEXT }))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(if primary { TEXT } else { HOVER })))
            .when_some(glyph, |el, g| {
                el.child(icon(g, 16., if primary { ON_ACCENT } else { ACCENT }))
            })
            .when(!label.is_empty(), |el| el.child(label.to_owned()))
            .on_click(cx.listener(move |this, _, window, cx| {
                action(this, window, cx);
                cx.notify();
            }))
    }
    fn ib(
        &self,
        id: impl Into<ElementId>,
        glyph: &str,
        active: bool,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let bounds = std::rc::Rc::new(std::cell::RefCell::new(Bounds::<Pixels>::default()));
        let paint_bounds = bounds.clone();
        let action = std::rc::Rc::new(
            move |s: &mut Self, w: &mut Window, cx: &mut Context<Self>| {
                action(s, w, cx);
                s.prepare_popup(*bounds.borrow(), w, cx);
            },
        );

        let tooltip: SharedString = control_label(glyph, active, self.repeat).into();
        row()
            .relative()
            .child(
                canvas(
                    move |area, _, _| *paint_bounds.borrow_mut() = area,
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .id(id)
            .focusable()
            .tab_index(0)
            .tooltip(move |_, cx| cx.new(|_| ControlTooltip(tooltip.clone())).into())
            .when(self.keyboard_focus_visible, |el| {
                el.focus(|style| style.border_color(rgb(TEXT)))
            })
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            }))
            .justify_center()
            .size(px(36.))
            .flex_shrink_0()
            .rounded_full()
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .hover(|s| s.bg(rgb(HOVER)))
            .child(icon(
                if glyph == "heart" && active {
                    "heart-filled"
                } else {
                    glyph
                },
                18.,
                if active && matches!(glyph, "heart" | "shuffle" | "repeat" | "queue" | "lyrics") {
                    ACTIVE
                } else if active {
                    TEXT
                } else {
                    SECONDARY
                },
            ))
            .when(
                active && matches!(glyph, "shuffle" | "repeat" | "queue" | "lyrics"),
                |el| {
                    el.child(
                        div()
                            .absolute()
                            .bottom(px(2.))
                            .left(relative(0.5))
                            .ml(-px(1.5))
                            .size(px(3.))
                            .rounded_full()
                            .bg(rgb(ACTIVE)),
                    )
                },
            )
            .when(glyph == "repeat" && self.repeat == 2, |el| {
                el.child(
                    text("1", 9., ACTIVE)
                        .font_weight(FontWeight::BOLD)
                        .absolute()
                        .top(px(8.))
                        .left(px(15.)),
                )
            })
            .on_click(cx.listener(move |this, _, w, cx| {
                action(this, w, cx);
                cx.notify();
            }))
    }
    fn link(
        &self,
        id: impl Into<ElementId>,
        label: &str,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let action = std::rc::Rc::new(action);

        text(label.to_owned(), 12., ACCENT)
            .id(id)
            .focusable()
            .tab_index(0)
            .when(self.keyboard_focus_visible, |el| {
                el.focus(|style| style.bg(rgb(0x303030)))
            })
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            }))
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(TEXT)))
            .on_click(cx.listener(move |this, _, w, cx| {
                action(this, w, cx);
                cx.notify();
            }))
    }
    fn artist_links(
        &self,
        id: impl Into<ElementId>,
        credits: Vec<ArtistCredit>,
        size: f32,
        color: u32,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let count = credits.len();
        row()
            .id(id)
            .min_w_0()
            .max_w_full()
            .flex_wrap()
            .gap_x_1()
            .max_h(px(size * 1.5))
            .overflow_hidden()
            .children(credits.into_iter().enumerate().map(|(index, credit)| {
                row()
                    .flex_shrink_0()
                    .min_w_0()
                    .max_w_full()
                    .child(
                        text(credit.name.clone(), size, color)
                            .id(("artist-credit", index))
                            .focusable()
                            .tab_index(0)
                            .focus(|style| style.border_color(rgb(TEXT)))
                            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                    cx.stop_propagation();
                                }
                            }))
                            .min_w_0()
                            .max_w_full()
                            .whitespace_normal()
                            .text_ellipsis()
                            .line_clamp(1)
                            .line_height(px(size * 1.5 - 1.))
                            .border_b_1()
                            .border_color(rgba(0))
                            .cursor_pointer()
                            .hover(|style| style.text_color(rgb(TEXT)).border_color(rgb(TEXT)))
                            .on_click(cx.listener(move |s, _, window, cx| {
                                cx.stop_propagation();
                                window.focus(&s.focus);
                                s.open_artist_credit(credit.clone(), cx);
                            })),
                    )
                    .when(index + 1 < count, |el| {
                        el.child(text(",", size, color).line_height(px(size * 1.5)))
                    })
            }))
    }
    fn track_album_link(
        &self,
        id: impl Into<ElementId>,
        track: &Track,
        size: f32,
        color: u32,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let album = self.library.album_id_for_track(track);
        row()
            .id(id)
            .group("player-track-title")
            .w_full()
            .min_w_0()
            .child(
                text(track.title.clone(), size, color)
                    .flex_1()
                    .min_w_0()
                    .max_w_full()
                    .whitespace_normal()
                    .text_ellipsis()
                    .line_clamp(1)
                    .line_height(px(19.))
                    .border_b_1()
                    .border_color(rgba(0))
                    .when(album.is_some(), |el| {
                        el.group_hover("player-track-title", |style| {
                            style.border_color(rgb(TEXT)).text_color(rgb(TEXT))
                        })
                    }),
            )
            .when_some(album, |el, album| {
                el.cursor_pointer()
                    .on_click(cx.listener(move |s, _, window, cx| {
                        cx.stop_propagation();
                        window.focus(&s.focus);
                        s.navigate(Page::Album(album.clone()), cx);
                    }))
            })
    }
    fn artwork(&self, art: &str, title: &str, edge: f32) -> AnyElement {
        self.artwork_with_radius(art, title, edge, if edge < 80. { 4. } else { ART_RADIUS })
    }
    fn artwork_with_radius(&self, art: &str, title: &str, edge: f32, radius: f32) -> AnyElement {
        let fallback = col()
            .size(px(edge))
            .flex_shrink_0()
            .justify_between()
            .p(px((edge / 10.).clamp(4., 16.)))
            .bg(rgb(0x282828))
            .rounded(px(radius))
            .overflow_hidden()
            .child(caption(
                if self.fallback {
                    title
                        .chars()
                        .filter(|c| c.is_alphanumeric())
                        .take(3)
                        .collect::<String>()
                        .to_uppercase()
                } else {
                    String::new()
                },
                ACCENT,
            ))
            .when(edge > 80., |el| {
                el.child(heading(title.to_owned(), (edge / 8.).clamp(12., 24.)))
            })
            .child(row().gap_1().children(
                (0..7).map(|i| div().h(px(2. + i as f32 * 2.)).w(px(3.)).bg(rgb(ACCENT))),
            ));
        if art.is_empty() {
            return fallback.into_any_element();
        }
        if self.server.is_none() && crate::Embedded::get(&format!("art/{art}")).is_none() {
            return fallback.into_any_element();
        }
        let source = if self.server.is_none() {
            Some(ImageSource::from(format!("art/{art}")))
        } else {
            self.covers
                .borrow()
                .get(art)
                .map(|i| ImageSource::from(i.clone()))
        };
        let covers = self.covers.clone();
        let visible_id = art.to_owned();
        let content = if let Some(source) = source {
            img(source)
                .size(px(edge))
                .flex_shrink_0()
                .object_fit(ObjectFit::Cover)
                .rounded(px(radius))
                .into_any_element()
        } else {
            let requests = self.artwork_requests.clone();
            let id = art.to_owned();
            div()
                .relative()
                .size(px(edge))
                .flex_shrink_0()
                .child(if self.artwork_requests.borrow().has_failed(art) {
                    fallback.into_any_element()
                } else {
                    col()
                        .size(px(edge))
                        .rounded(px(radius))
                        .bg(rgb(ELEV))
                        .items_center()
                        .justify_center()
                        .child(icon("album", (edge / 3.).clamp(12., 48.), MUTED))
                        .when(edge > 80., |el| {
                            el.child(caption("Loading cover…", SECONDARY))
                        })
                        .into_any_element()
                })
                .child(
                    canvas(
                        move |bounds, window, _| {
                            if bounds.intersects(&window.content_mask().bounds) {
                                requests.borrow_mut().request(&id);
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .into_any_element()
        };
        div()
            .relative()
            .size(px(edge))
            .flex_shrink_0()
            .child(content)
            .child(
                canvas(
                    move |bounds, window, _| {
                        if bounds.intersects(&window.content_mask().bounds) {
                            covers.borrow_mut().mark_visible(&visible_id);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .into_any_element()
    }
    fn track_artwork(&self, track: &Track, edge: f32) -> AnyElement {
        self.artwork(self.library.track_cover(track), &track.album, edge)
    }
    fn favorites_artwork(&self, edge: f32) -> Div {
        row()
            .size(px(edge))
            .flex_shrink_0()
            .justify_center()
            .rounded(px(if edge < 80. { 6. } else { 8. }))
            .bg(linear_gradient(
                135.,
                linear_color_stop(rgb(0x747474), 0.),
                linear_color_stop(rgb(0x282828), 1.),
            ))
            .child(icon("heart-filled", edge * 0.4, TEXT))
    }
    fn playlist_artwork(&self, playlist: &Playlist, edge: f32) -> AnyElement {
        if !playlist.cover_art.is_empty() {
            return self.artwork(&playlist.cover_art, &playlist.name, edge);
        }
        let covers = self.library.playlist_covers(playlist);
        if covers.len() <= 1 {
            return self.artwork(
                covers.first().map(|(art, _)| art.as_str()).unwrap_or(""),
                &playlist.name,
                edge,
            );
        }
        col()
            .size(px(edge))
            .flex_shrink_0()
            .rounded(px(8.))
            .overflow_hidden()
            .children((0..2).map(|r| {
                row().children((0..2).map(|c| {
                    let (art, title) = &covers[(r * 2 + c) % covers.len()];
                    self.artwork_with_radius(art, title, edge / 2., 0.)
                }))
            }))
            .into_any_element()
    }
    fn sidebar(&self, width: f32, cx: &Context<Self>) -> Div {
        if self.compact_sidebar {
            return col()
                .w(px(width))
                .h_full()
                .items_center()
                .p_2()
                .gap_3()
                .rounded(px(PANEL_RADIUS))
                .bg(rgb(PANEL))
                .child(self.ib("expand-sidebar", "list", true, cx, |s, _, _| {
                    s.compact_sidebar = false
                }))
                .child(self.ib(
                    "compact-home",
                    "home",
                    self.page == Page::Home,
                    cx,
                    |s, _, cx| s.navigate(Page::Home, cx),
                ))
                .child(self.ib(
                    "compact-albums",
                    "album",
                    self.page == Page::Albums,
                    cx,
                    |s, _, cx| s.navigate(Page::Albums, cx),
                ))
                .child(self.ib(
                    "compact-playlists",
                    "playlist",
                    self.page == Page::Playlists,
                    cx,
                    |s, _, cx| s.navigate(Page::Playlists, cx),
                ))
                .child(self.ib(
                    "compact-artists",
                    "artists",
                    self.page == Page::Artists,
                    cx,
                    |s, _, cx| {
                        s.artist_detail = false;
                        s.navigate(Page::Artists, cx);
                    },
                ))
                .child(self.ib(
                    "compact-favorites",
                    "heart",
                    self.page == Page::Favorites,
                    cx,
                    |s, _, cx| s.navigate(Page::Favorites, cx),
                ));
        }

        let show_playlists =
            self.library_filter.is_none() || self.library_filter == Some(LibraryFilter::Playlists);
        let show_albums =
            self.library_filter.is_none() || self.library_filter == Some(LibraryFilter::Albums);
        let mut entries = Vec::new();
        if show_playlists {
            entries.push(SidebarItem::Favorites);
            entries.extend((0..self.library.playlists.len()).map(SidebarItem::Playlist));
        }
        if show_albums {
            entries.extend((0..self.library.albums.len()).map(SidebarItem::Album));
        }
        if self.library_filter == Some(LibraryFilter::Artists) {
            entries.extend((0..self.library.artists.len()).map(SidebarItem::Artist));
        }
        let view = cx.entity();
        col()
            .w(px(width))
            .min_w_0()
            .h_full()
            .flex_shrink_0()
            .rounded(px(PANEL_RADIUS))
            .bg(rgb(PANEL))
            .p_4()
            .gap_4()
            .child(
                row()
                    .justify_between()
                    .child(
                        heading("Your Library", 17.)
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .text_ellipsis()
                            .line_clamp(1),
                    )
                    .child(self.ib("collapse-sidebar", "list", false, cx, |s, _, _| {
                        s.compact_sidebar = true
                    }))
                    .child(self.ib(
                        "library-expand",
                        "album",
                        self.page == Page::Albums,
                        cx,
                        |s, _, cx| s.navigate(Page::Albums, cx),
                    )),
            )
            .child(
                row()
                    .gap_1()
                    .flex_wrap()
                    .when(self.library_filter.is_some(), |el| {
                        el.child(
                            self.ib("library-clear-filter", "close", false, cx, |s, _, _| {
                                s.library_filter = None;
                            })
                            .rounded_full()
                            .bg(rgb(ELEV)),
                        )
                    })
                    .children(
                        [
                            ("nav-playlists", "Playlists", LibraryFilter::Playlists),
                            ("nav-artists", "Artists", LibraryFilter::Artists),
                            ("nav-albums", "Albums", LibraryFilter::Albums),
                        ]
                        .into_iter()
                        .filter(|(_, _, filter)| {
                            self.library_filter.is_none() || self.library_filter == Some(*filter)
                        })
                        .map(|(id, label, filter)| {
                            self.button(
                                id,
                                label,
                                None,
                                self.library_filter == Some(filter),
                                cx,
                                move |s, _, _| {
                                    s.library_filter =
                                        (s.library_filter != Some(filter)).then_some(filter);
                                },
                            )
                            .h(px(32.))
                            .px_2()
                        }),
                    ),
            )
            .child(
                row()
                    .justify_between()
                    .child(text("Your collection", 12., SECONDARY))
                    .child(
                        row()
                            .gap_1()
                            .child(self.ib(
                                "nav-discover",
                                "compass",
                                self.page == Page::Discover,
                                cx,
                                |s, _, cx| s.navigate(Page::Discover, cx),
                            ))
                            .child(self.ib(
                                "library-search",
                                "search",
                                self.page == Page::Search,
                                cx,
                                |s, w, cx| {
                                    s.navigate(Page::Search, cx);
                                    w.focus(&s.search.focus_handle(cx));
                                },
                            )),
                    ),
            )
            .child(
                self.virtual_list(
                    (
                        "library-virtual",
                        self.library_filter.map_or(0, |f| f as usize + 1),
                    ),
                    entries.len(),
                    cx,
                    move |range, _, app| {
                        view.update(app, |this, cx| {
                            range
                                .map(|i| this.sidebar_entry(entries[i], cx))
                                .collect::<Vec<_>>()
                        })
                    },
                )
                .flex_1()
                .min_h_0()
                .w_full(),
            )
    }
    fn sidebar_entry(&self, entry: SidebarItem, cx: &Context<Self>) -> AnyElement {
        let (title, subtitle, art, page, artist) = match entry {
            SidebarItem::Favorites => (
                "Favorite Songs".to_owned(),
                counted(self.favorites.len(), "song"),
                self.favorites_artwork(44.).into_any_element(),
                Some(Page::Favorites),
                None,
            ),
            SidebarItem::Playlist(i) => {
                let Some(p) = self.library.playlists.get(i) else {
                    return div().into_any_element();
                };
                (
                    p.name.clone(),
                    format!("Playlist · {}", counted(p.song_count as usize, "song")),
                    self.playlist_artwork(p, 44.),
                    Some(Page::Playlist(p.id.clone())),
                    None,
                )
            }
            SidebarItem::Album(i) => {
                let Some(a) = self.library.albums.get(i) else {
                    return div().into_any_element();
                };
                (
                    a.name.clone(),
                    format!("Album · {}", a.artist),
                    self.artwork(&a.cover_art, &a.name, 44.),
                    Some(Page::Album(a.id.clone())),
                    None,
                )
            }
            SidebarItem::Artist(i) => {
                let Some(a) = self.library.artists.get(i) else {
                    return div().into_any_element();
                };
                (
                    a.name.clone(),
                    format!("Artist · {}", counted(a.album_count as usize, "album")),
                    self.artwork(&a.cover_art, &a.name, 44.),
                    None,
                    Some(ArtistCredit {
                        id: a.id.clone(),
                        name: a.name.clone(),
                    }),
                )
            }
        };
        let selected = page.as_ref().is_some_and(|page| page == &self.page)
            || artist.as_ref().is_some_and(|artist| {
                self.page == Page::Artists
                    && self.artist_detail
                    && if artist.id.is_empty() {
                        artist.name == self.selected_artist
                    } else {
                        artist.id == self.selected_artist_id
                    }
            });
        let subtitle_view = if let SidebarItem::Album(i) = entry {
            self.library
                .albums
                .get(i)
                .map(|a| {
                    self.artist_links(
                        ("sidebar-credits", i),
                        self.library.album_artist_credits(a),
                        12.,
                        SECONDARY,
                        cx,
                    )
                    .into_any_element()
                })
                .unwrap_or_else(|| caption(subtitle.clone(), SECONDARY).into_any_element())
        } else {
            caption(subtitle, SECONDARY)
                .w_full()
                .min_w_0()
                .whitespace_normal()
                .text_ellipsis()
                .line_clamp(1)
                .into_any_element()
        };
        let drop_playlist = match &page {
            Some(Page::Playlist(id)) => {
                self.library.playlists.iter().find(|p| &p.id == id).cloned()
            }
            _ => None,
        };

        row()
            .id(("collection-row", entry.index()))
            .w_full()
            .min_w_0()
            .when_some(drop_playlist, |el, p| {
                el.on_drop(cx.listener(move |s, d: &TrackDrag, w, cx| {
                    if !s.playlist_writable(&p) {
                        s.message("This playlist is read-only", true);
                        return;
                    }
                    s.open_playlist_dialog(PlaylistDialog::Add(d.tracks.clone()), w, cx);
                    s.add_to_playlist(p.clone());
                    cx.notify();
                }))
            })
            .h(px(64.))
            .p_2()
            .gap_3()
            .rounded(px(CARD_RADIUS))
            .when(selected, |el| el.bg(rgb(ELEV)))
            .focusable()
            .tab_index(0)
            .focus(|style| style.bg(rgb(ELEV)))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(HOVER)))
            .child(art)
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        text(title, 14., TEXT)
                            .when(selected, |el| el.font_weight(FontWeight::BOLD))
                            .w_full()
                            .min_w_0()
                            .whitespace_normal()
                            .text_ellipsis()
                            .line_clamp(1),
                    )
                    .child(subtitle_view),
            )
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(move |s, _, _, cx| {
                if let Some(p) = &page {
                    s.navigate(p.clone(), cx);
                } else if let Some(a) = &artist {
                    s.open_artist_credit(a.clone(), cx);
                }
            }))
            .into_any_element()
    }
    fn window_controls(&self, window: &Window) -> Div {
        row().h_full().flex_shrink_0().children(
            [
                ("window-minimize", "minimize", WindowControlArea::Min),
                (
                    "window-maximize",
                    if window.is_maximized() {
                        "restore"
                    } else {
                        "maximize"
                    },
                    WindowControlArea::Max,
                ),
                ("window-close", "close", WindowControlArea::Close),
            ]
            .into_iter()
            .map(|(id, glyph, area)| {
                row()
                    .id(id)
                    .w(px(46.))
                    .h_full()
                    .justify_center()
                    .window_control_area(area)
                    .hover(move |s| {
                        s.bg(rgb(if area == WindowControlArea::Close {
                            0xc42b1c
                        } else {
                            ELEV
                        }))
                    })
                    .child(icon(glyph, 16., TEXT))
            }),
        )
    }
    fn toolbar(&self, width: f32, window: &Window, cx: &Context<Self>) -> Div {
        row()
            .h(px(64.))
            .min_h(px(64.))
            .flex_shrink_0()
            .when(!cfg!(target_os = "windows"), |el| el.pr_4())
            .gap_3()
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pl_4()
                    .gap_3()
                    .child(self.ib(
                        "global-settings",
                        "settings",
                        self.page == Page::Settings,
                        cx,
                        |s, _, cx| s.toggle_page(Page::Settings, cx),
                    ))
                    .child(self.ib("global-back", "back", false, cx, |s, _, cx| s.back(cx)))
                    .child(self.ib("global-forward", "forward", false, cx, |s, _, cx| {
                        s.forward(cx)
                    }))
                    .child(titlebar_drag_region("toolbar-drag-left")),
            )
            .child(
                row()
                    .gap_3()
                    .flex_shrink_0()
                    .child(
                        self.ib(
                            "global-home",
                            "home",
                            self.page == Page::Home,
                            cx,
                            |s, _, cx| s.navigate(Page::Home, cx),
                        )
                        .size(px(44.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgb(PANEL)),
                    )
                    .child(
                        row()
                            .w(px((width - 640.).clamp(280., 540.)))
                            .flex_shrink_0()
                            .gap_3()
                            .px_4()
                            .h(px(44.))
                            .bg(rgb(ELEV))
                            .rounded_full()
                            .border_1()
                            .border_color(transparent_black())
                            .when(self.search.focus_handle(cx).is_focused(window), |el| {
                                el.border_color(rgb(TEXT))
                            })
                            .id("global-search-field")
                            .cursor_text()
                            .hover(|style| style.bg(rgb(HOVER)))
                            .on_click(cx.listener(|s, _, w, cx| {
                                w.focus(&s.search.focus_handle(cx));
                            }))
                            .child(icon("search", 21., SECONDARY))
                            .child(div().flex_1().min_w_0().child(self.search.clone()))
                            .when(self.search.read(cx).content.is_empty(), |el| {
                                el.child(badge("/", SECONDARY))
                            })
                            .when(!self.search.read(cx).content.is_empty(), |el| {
                                el.child(self.ib("clear-search", "close", false, cx, |s, w, cx| {
                                    s.search.update(cx, |i, cx| i.set("", cx));
                                    w.focus(&s.search.focus_handle(cx));
                                }))
                            }),
                    ),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .justify_end()
                    .gap_3()
                    .child(titlebar_drag_region("toolbar-drag-right"))
                    .child(
                        row()
                            .id("current-library")
                            .min_w_0()
                            .gap_2()
                            .px_3()
                            .h(px(34.))
                            .rounded_full()
                            .bg(rgb(PANEL))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(ELEV)))
                            .child(icon("server", 15., GREEN))
                            .child(
                                text(
                                    self.server
                                        .as_ref()
                                        .map(|s| s.name())
                                        .unwrap_or("Demo library".into()),
                                    12.,
                                    SECONDARY,
                                )
                                .min_w_0()
                                .whitespace_normal()
                                .text_ellipsis()
                                .line_clamp(1),
                            )
                            .child(icon("down", 12., MUTED))
                            .on_click(cx.listener(|s, _, w, cx| {
                                w.focus(&s.focus);
                                s.library_menu_open = !s.library_menu_open;
                                cx.notify();
                            })),
                    )
                    .when(cfg!(target_os = "windows"), |el| {
                        el.child(self.window_controls(window))
                    }),
            )
    }
    fn library_menu(&self, cx: &Context<Self>) -> Stateful<Div> {
        let (server, user) = self.server.as_ref().map_or(
            ("Offline demo".to_owned(), "No user signed in".to_owned()),
            |server| {
                (
                    server.name(),
                    server
                        .username()
                        .unwrap_or("API key session · username unavailable")
                        .to_owned(),
                )
            },
        );
        panel()
            .id("current-library-menu")
            .absolute()
            .top(px(68.))
            .right(px(16.))
            .w(px(340.))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                row()
                    .justify_between()
                    .child(heading("Current library", 18.))
                    .child(
                        self.ib("close-library-menu", "close", false, cx, |s, _, _| {
                            s.library_menu_open = false
                        }),
                    ),
            )
            .child(
                col().gap_1().child(caption("Server", MUTED)).child(
                    text(server.to_owned(), 14., TEXT)
                        .whitespace_normal()
                        .text_ellipsis()
                        .line_clamp(1),
                ),
            )
            .child(
                col().gap_1().child(caption("User", MUTED)).child(
                    text(user.to_owned(), 14., TEXT)
                        .whitespace_normal()
                        .text_ellipsis()
                        .line_clamp(1),
                ),
            )
            .child(rule())
            .child(self.button(
                "library-change-server",
                "Change server",
                Some("server"),
                true,
                cx,
                |s, _, cx| s.navigate(Page::Connect, cx),
            ))
    }
    fn album_card(
        &self,
        album: &Album,
        edge: f32,
        cx: &Context<Self>,
        index: usize,
    ) -> Stateful<Div> {
        let id = album.id.clone();
        let active = self.queue.now().is_some_and(|t| t.album_id == album.id);
        col()
            .id(("album-card", index))
            .w(px(edge))
            .min_w_0()
            .flex_shrink_0()
            .p_2()
            .gap_2()
            .focusable()
            .tab_index(0)
            .when(self.keyboard_focus_visible, |el| {
                el.focus(|style| style.bg(rgb(HOVER)))
            })
            .cursor_pointer()
            .rounded(px(CARD_RADIUS))
            .hover(|s| s.bg(rgb(ELEV)))
            .child(
                div()
                    .relative()
                    .child(self.artwork(&album.cover_art, &album.name, (edge - 16.).max(32.)))
                    .when(active, |el| {
                        el.child(
                            div()
                                .absolute()
                                .bottom_2()
                                .left_2()
                                .child(badge("▶ IN QUEUE", ACCENT)),
                        )
                    }),
            )
            .child(
                text(album.name.clone(), 14., if active { ACCENT } else { TEXT })
                    .font_weight(FontWeight::BOLD)
                    .whitespace_normal()
                    .text_ellipsis()
                    .line_clamp(2),
            )
            .child(
                row()
                    .gap_1()
                    .min_w_0()
                    .child(
                        self.artist_links(
                            ("album-card-artists", index),
                            self.library.album_artist_credits(album),
                            13.,
                            SECONDARY,
                            cx,
                        )
                        .flex_1(),
                    )
                    .when(album.year > 0, |el| {
                        el.child(caption(format!("· {}", album.year), SECONDARY).flex_shrink_0())
                    }),
            )
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(move |s, _, window, cx| {
                window.focus(&s.focus);
                s.navigate(Page::Album(id.clone()), cx);
            }))
    }
    fn album_grid(&self, albums: &[Album], columns: usize, edge: f32, cx: &Context<Self>) -> Div {
        let albums = std::sync::Arc::new(albums.to_vec());
        let columns = columns.max(1);
        let count = albums.len().div_ceil(columns);
        let view = cx.entity();
        col().child(
            self.virtual_list("album-grid", count, cx, move |range, _, app| {
                view.update(app, |this, cx| {
                    range
                        .map(|r| {
                            row().items_start().gap_4().pb_5().children(
                                albums[r * columns..((r + 1) * columns).min(albums.len())]
                                    .iter()
                                    .enumerate()
                                    .map(|(c, a)| this.album_card(a, edge, cx, r * columns + c)),
                            )
                        })
                        .collect::<Vec<_>>()
                })
            })
            .h(px((count as f32 * (edge + 84.)).clamp(0., 620.)))
            .w_full(),
        )
    }
    fn home_pill(
        &self,
        id: &'static str,
        label: &str,
        active: bool,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.button(id, label, None, active, cx, action)
            .px_3()
            .h(px(32.))
            .text_size(px(13.))
    }
    fn home_shelf(&self, id: &'static str, albums: &[&Album], cx: &Context<Self>) -> Stateful<Div> {
        row()
            .id(id)
            .w_full()
            .min_w_0()
            .items_start()
            .gap_2()
            .pb_2()
            .overflow_x_scroll()
            .map(scroll_axis_only)
            .children(
                albums
                    .iter()
                    .take(12)
                    .enumerate()
                    .map(|(i, album)| self.album_card(album, 188., cx, i)),
            )
    }
    fn continue_listening(&self, track: &Track, width: f32, cx: &Context<Self>) -> Div {
        let narrow = width < 640.;
        col()
            .gap_3()
            .child(heading("Continue listening", 24.))
            .child(
                row()
                    .when(narrow, |el| el.flex_col().items_start())
                    .gap_4()
                    .p_4()
                    .rounded(px(CARD_RADIUS))
                    .bg(self.cover_gradient(self.library.track_cover(track)))
                    .child(
                        row()
                            .flex_1()
                            .min_w_0()
                            .gap_4()
                            .child(self.track_artwork(track, 80.))
                            .child(
                                col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        self.track_album_link("resume-album", track, 18., TEXT, cx)
                                            .font_weight(FontWeight::BOLD),
                                    )
                                    .child(self.artist_links(
                                        "resume-artists",
                                        self.library.track_artist_credits(track),
                                        13.,
                                        SECONDARY,
                                        cx,
                                    ))
                                    .child(
                                        caption(
                                            format!(
                                                "{} into {}",
                                                duration(self.progress as u32),
                                                track.album
                                            ),
                                            SECONDARY,
                                        )
                                        .line_clamp(1),
                                    ),
                            ),
                    )
                    .child(
                        self.button(
                            "resume-session",
                            if self.playing { "Open queue" } else { "Resume" },
                            Some(if self.playing { "queue" } else { "play" }),
                            true,
                            cx,
                            |s, _, cx| {
                                if s.playing {
                                    s.navigate(Page::Playing, cx);
                                } else {
                                    s.start_current_at(s.progress, true);
                                }
                            },
                        )
                        .h(px(40.)),
                    ),
            )
    }
    fn home(&self, width: f32, cx: &Context<Self>) -> Div {
        let albums = &self.library.albums;
        let pinned: Vec<_> = albums
            .iter()
            .filter(|a| self.saved_collections.contains(&format!("album:{}", a.id)))
            .collect();
        let recent: Vec<_> = albums
            .iter()
            .filter(|a| !pinned.iter().any(|p| p.id == a.id))
            .take(6)
            .collect();
        let mut rediscover: Vec<_> = albums
            .iter()
            .filter(|a| {
                !pinned.iter().any(|p| p.id == a.id) && !recent.iter().any(|p| p.id == a.id)
            })
            .collect();
        if !rediscover.is_empty() {
            let offset = self.reroll % rediscover.len();
            rediscover.rotate_left(offset);
        }
        let pinned_playlists: Vec<_> = self
            .library
            .playlists
            .iter()
            .filter(|p| {
                self.saved_collections
                    .contains(&format!("playlist:{}", p.id))
            })
            .collect();
        col().min_w_0().gap_6()
            .child(row().gap_2().flex_wrap()
                .child(self.home_pill("home-all","All",true,cx,|s,_,cx|s.navigate(Page::Home,cx)))
                .child(self.home_pill("home-albums","Albums",false,cx,|s,_,cx|s.navigate(Page::Albums,cx)))
                .child(self.home_pill("home-playlists","Playlists",false,cx,|s,_,cx|s.navigate(Page::Playlists,cx)))
                .child(self.home_pill("home-favorites","Favorites",false,cx,|s,_,cx|s.navigate(Page::Favorites,cx))))
            .when_some(self.queue.now(), |el, track| el.child(self.continue_listening(track, width, cx)))
            .when(!pinned.is_empty() || !pinned_playlists.is_empty(), |el| el.child(col().gap_3().child(heading("Pinned",24.))
                .when(!pinned.is_empty(), |el|el.child(self.home_shelf("home-pinned",&pinned,cx)))
                .child(row().gap_2().flex_wrap().children(pinned_playlists.into_iter().enumerate().map(|(i,p)|{
                    let id=p.id.clone();self.button(("home-pinned-playlist",i),&p.name,Some("playlist"),false,cx,move|s,_,cx|s.navigate(Page::Playlist(id.clone()),cx))
                })))))
            .when(!self.recently_played.is_empty(), |el| el.child(col().gap_3().child(heading("Recently played on this computer",24.)).child(self.detail_track_table(&self.recently_played,true,width,None,cx))))
            .when(!recent.is_empty(), |el|el.child(col().gap_3().child(heading("Recently added",24.)).child(self.home_shelf("home-recents-scroll",&recent,cx))))
            .when(self.show_rediscovery && !rediscover.is_empty(), |el|el.child(col().gap_3()
                .child(row().justify_between().child(heading("Rediscover your library",24.)).child(self.link("home-rotate","Refresh",cx,|s,_,_|s.reroll=s.reroll.wrapping_add(1))))
                .child(caption("Albums from your library outside the pinned and recently added shelves.",SECONDARY))
                .child(self.home_shelf("home-picks-scroll",&rediscover,cx))))
            .when(albums.is_empty(),|el|el.child(self.empty("Your library is ready to explore","Browse playlists, search your server, or refresh the library.","album"))
                .child(self.button("home-refresh-empty","Refresh library",Some("refresh"),false,cx,|s,_,cx|s.refresh(cx))))
            .child(self.link("home-customize","Customize Home and layout",cx,|s,_,cx|{s.settings_section=2;s.navigate(Page::Settings,cx);} ))
    }
    fn albums(&self, width: f32, discover: bool, cx: &Context<Self>) -> Div {
        let filter = self.filter.read(cx).content.to_lowercase();
        let mut albums: Vec<_> = self
            .library
            .albums
            .iter()
            .filter(|a| {
                format!("{} {} {}", a.name, a.artist, a.genre)
                    .to_lowercase()
                    .contains(&filter)
            })
            .cloned()
            .collect();
        match self.sort {
            1 => albums.sort_by(|a, b| a.name.cmp(&b.name)),
            2 => albums.sort_by(|a, b| a.artist.cmp(&b.artist)),
            3 => albums.sort_by_key(|a| std::cmp::Reverse(a.year)),
            _ => {}
        }
        if discover && !albums.is_empty() {
            let n = self.reroll % albums.len();
            albums.rotate_left(n);
        }
        let columns = ((width - 48.) / 170.).floor().max(2.) as usize;
        let edge = ((width - 48. - 16. * (columns - 1) as f32) / columns as f32).max(100.);
        col()
            .gap_6()
            .child(
                row()
                    .justify_between()
                    .child(
                        row()
                            .gap_3()
                            .child(heading(if discover { "Discover" } else { "Library" }, 30.))
                            .child(badge(format!("{} releases", albums.len()), GREEN)),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(self.button(
                                "sort",
                                ["Recently added", "Title A–Z", "Artist A–Z", "Release year"]
                                    [self.sort as usize],
                                Some("down"),
                                false,
                                cx,
                                |s, _, _| s.choice_menu = Some(Choice::AlbumSort),
                            ))
                            .child(self.ib("grid", "grid", !self.list_view, cx, |s, _, _| {
                                s.list_view = false
                            }))
                            .child(self.ib("list", "list", self.list_view, cx, |s, _, _| {
                                s.list_view = true
                            })),
                    ),
            )
            .child(
                row()
                    .gap_2()
                    .child(self.button("library-albums", "Albums", None, true, cx, |_, _, _| {}))
                    .child(self.button(
                        "library-artists",
                        "Artists",
                        None,
                        false,
                        cx,
                        |s, _, cx| s.navigate(Page::Artists, cx),
                    ))
                    .child(self.button(
                        "library-playlists",
                        "Playlists",
                        None,
                        false,
                        cx,
                        |s, _, cx| {
                            s.navigate(Page::Playlists, cx);
                        },
                    ))
                    .child(
                        self.button("library-songs", "Songs", None, false, cx, |s, _, cx| {
                            s.navigate(Page::Songs, cx);
                        }),
                    ),
            )
            .child(
                row()
                    .gap_3()
                    .child(div().w(px(270.)).child(field(&self.filter, cx)))
                    .when(discover, |el| {
                        el.child(self.button(
                            "discover-reroll",
                            "Rediscover",
                            Some("refresh"),
                            false,
                            cx,
                            |s, _, _| s.reroll += 3,
                        ))
                    }),
            )
            .when(albums.is_empty(), |el| {
                el.child(self.empty(
                    "No albums found",
                    "Try another title, artist, or genre.",
                    "search",
                ))
            })
            .child(if self.list_view {
                col()
                    .gap_1()
                    .children(albums.iter().enumerate().map(|(i, a)| {
                        let id = a.id.clone();
                        row()
                            .id(("release-list", i))
                            .p_3()
                            .gap_4()
                            .bg(rgb(PANEL))
                            .rounded(px(12.))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(ELEV)))
                            .child(self.artwork(&a.cover_art, &a.name, 48.))
                            .child(text(a.name.clone(), 14., TEXT).flex_1())
                            .child(
                                self.artist_links(
                                    ("album-list-artists", i),
                                    self.library.album_artist_credits(a),
                                    13.,
                                    SECONDARY,
                                    cx,
                                )
                                .w(px(180.)),
                            )
                            .child(caption(a.year.to_string(), MUTED))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.navigate(Page::Album(id.clone()), cx)
                            }))
                    }))
            } else {
                self.album_grid(&albums, columns, edge, cx)
            })
    }
    fn empty(&self, title: &str, description: &str, glyph: &str) -> Div {
        col()
            .w_full()
            .items_center()
            .justify_center()
            .p_8()
            .gap_3()
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(PANEL))
            .child(icon(glyph, 30., MUTED))
            .child(heading(title.to_owned(), 18.))
            .child(text(description.to_owned(), 13., SECONDARY))
    }
    fn table(&self, tracks: &[Track], show_album: bool, cx: &Context<Self>) -> Div {
        let snapshot = std::sync::Arc::new(tracks.to_vec());
        let view = cx.entity();
        let current_index = if tracks.iter().map(|t| &t.id).eq(self
            .queue
            .tracks
            .iter()
            .map(|t| &t.id))
        {
            self.queue.current
        } else {
            self.queue
                .now()
                .and_then(|now| tracks.iter().position(|t| t.id == now.id))
        };
        let height = (tracks.len() as f32 * if self.compact { 44. } else { 56. }).clamp(0., 560.);
        col()
            .w_full()
            .overflow_hidden()
            .child(
                row()
                    .h(px(36.))
                    .px_3()
                    .gap_3()
                    .bg(rgb(PANEL))
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(caption("#", MUTED).w(px(28.)))
                    .child(text("Title", 12., MUTED).flex_1())
                    .when(show_album, |el| {
                        el.child(text("Artist", 12., MUTED).w(px(130.)))
                            .child(text("Album", 12., MUTED).w(px(160.)))
                    })
                    .child(caption("Duration", MUTED).w(px(66.)))
                    .child(text("Actions", 12., MUTED).w(px(72.))),
            )
            .child(
                self.virtual_list("track-table", snapshot.len(), cx, move |range, _, app| {
                    view.update(app, |this, cx| {
                        range
                            .map(|i| {
                                let t = &snapshot[i];
                                let current = current_index == Some(i);
                                let rows = snapshot.clone();
                                let favorite_id = t.id.clone();
                                let queue_track = t.clone();
                                let menu_track = t.clone();
                                let key_rows = snapshot.clone();
                                row()
                                    .id(("track", i))
                                    .focusable()
                                    .tab_index(0)
                                    .when(this.keyboard_focus_visible, |el| {
                                        el.focus(|style| style.bg(rgb(0x303030)))
                                    })
                                    .on_drag(
                                        TrackDrag {
                                            tracks: if this
                                                .selected_tracks
                                                .iter()
                                                .any(|s| s.id == t.id)
                                            {
                                                this.selected_tracks.clone()
                                            } else {
                                                vec![t.clone()]
                                            },
                                        },
                                        |d, _, _, cx| cx.new(|_| d.clone()),
                                    )
                                    .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                                            if e.keystroke.modifiers.control
                                                || e.keystroke.modifiers.shift
                                            {
                                                s.select_tracks(
                                                    &key_rows,
                                                    i,
                                                    e.keystroke.modifiers.shift,
                                                );
                                            }
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    }))
                                    .w_full()
                                    .h(px(if this.compact { 44. } else { 56. }))
                                    .px_3()
                                    .gap_3()
                                    .bg(rgb(if this.selected_tracks.iter().any(|s| s.id == t.id) {
                                        BORDER
                                    } else if current {
                                        0x282828
                                    } else {
                                        PANEL
                                    }))
                                    .border_b_1()
                                    .border_color(rgb(0x222222))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(ELEV)))
                                    .child(
                                        caption(
                                            if current {
                                                "▶".into()
                                            } else {
                                                format!("{:02}", i + 1)
                                            },
                                            if current { ACCENT } else { MUTED },
                                        )
                                        .w(px(28.)),
                                    )
                                    .child(
                                        col()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(
                                                text(
                                                    t.title.clone(),
                                                    13.,
                                                    if current { ACCENT } else { TEXT },
                                                )
                                                .whitespace_normal()
                                                .text_ellipsis()
                                                .line_clamp(1),
                                            )
                                            .when(current, |el| {
                                                el.child(caption(
                                                    if this.playing {
                                                        "PLAYING"
                                                    } else {
                                                        "IN QUEUE"
                                                    },
                                                    ACCENT,
                                                ))
                                            }),
                                    )
                                    .when(show_album, |el| {
                                        el.child(
                                            this.artist_links(
                                                ("table-artists", i),
                                                this.library.track_artist_credits(t),
                                                12.,
                                                SECONDARY,
                                                cx,
                                            )
                                            .w(px(130.)),
                                        )
                                        .child(
                                            text(t.album.clone(), 12., MUTED)
                                                .w(px(160.))
                                                .whitespace_normal()
                                                .text_ellipsis()
                                                .line_clamp(1),
                                        )
                                    })
                                    .child(
                                        caption(
                                            duration(t.duration),
                                            if current { ACCENT } else { SECONDARY },
                                        )
                                        .w(px(66.)),
                                    )
                                    .child(
                                        row()
                                            .w(px(72.))
                                            .child(this.ib(
                                                ("star", i),
                                                "heart",
                                                this.favorites.contains(&t.id),
                                                cx,
                                                move |s, _, cx| {
                                                    s.favorite(favorite_id.clone());
                                                    cx.stop_propagation();
                                                },
                                            ))
                                            .child(this.ib(
                                                ("track-menu", i),
                                                if show_album { "plus" } else { "more" },
                                                false,
                                                cx,
                                                move |s, _, cx| {
                                                    if show_album {
                                                        s.enqueue(vec![queue_track.clone()], false);
                                                        s.message("Track added to queue", false);
                                                    } else {
                                                        s.context_track = Some(menu_track.clone());
                                                        s.context_track_row = None;
                                                    }
                                                    cx.stop_propagation();
                                                },
                                            )),
                                    )
                                    .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                                        if e.modifiers().control || e.modifiers().shift {
                                            s.select_tracks(&rows, i, e.modifiers().shift);
                                            cx.notify();
                                            return;
                                        }
                                        w.focus(&s.focus);
                                        s.play_tracks((*rows).clone(), i);
                                        cx.notify();
                                    }))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .h(px(height))
                .w_full(),
            )
    }
    fn detail_action(
        &self,
        id: &'static str,
        glyph: &str,
        active: bool,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.ib(id, glyph, active, cx, action).size(px(40.))
    }
    fn collection_play_button(
        &self,
        id: &'static str,
        tracks: Vec<Track>,
        edge: f32,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let empty = tracks.is_empty();
        let active = self.playing && !tracks.is_empty() && self.collection_matches(&tracks);
        row()
            .id(id)
            .focusable()
            .tab_index(0)
            .when(self.keyboard_focus_visible, |el| {
                el.focus(|style| style.border_color(rgb(ON_ACCENT)))
            })
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            }))
            .size(px(edge))
            .flex_shrink_0()
            .rounded_full()
            .border_2()
            .border_color(transparent_black())
            .justify_center()
            .bg(rgb(ACCENT))
            .cursor_pointer()
            .when(empty, |el| el.opacity(0.45).cursor_default())
            .tooltip(move |_, cx| {
                cx.new(|_| {
                    ControlTooltip(
                        if empty {
                            "No songs available. Add songs to this playlist to play it."
                        } else {
                            "Play / pause collection"
                        }
                        .into(),
                    )
                })
                .into()
            })
            .hover(|s| s.bg(rgb(0xffffff)))
            .child(icon(
                if active { "pause" } else { "play" },
                edge * 0.44,
                0x161616,
            ))
            .on_click(cx.listener(move |s, _, w, cx| {
                w.focus(&s.focus);
                s.toggle_collection_play(tracks.clone());
                cx.notify();
            }))
    }
    fn detail_sticky(&self, cx: &Context<Self>) -> Div {
        let (title, tracks) = match &self.page {
            Page::Album(id) => self
                .library
                .albums
                .iter()
                .find(|album| &album.id == id)
                .map(|album| (album.name.clone(), album.tracks.clone())),
            Page::Playlist(id) => self
                .library
                .playlists
                .iter()
                .find(|playlist| &playlist.id == id)
                .map(|playlist| (playlist.name.clone(), playlist.tracks.clone())),
            Page::Favorites => Some(("Favorite Songs".into(), self.favorite_tracks())),
            _ => None,
        }
        .unwrap_or_default();
        row()
            .h(px(64.))
            .flex_shrink_0()
            .px_6()
            .gap_3()
            .bg(rgb(self.cover_tint(&self.page_art())))
            .child(self.collection_play_button("sticky-detail-play", tracks, 44., cx))
            .child(
                heading(title, 22.)
                    .whitespace_normal()
                    .text_ellipsis()
                    .line_clamp(1)
                    .min_w_0(),
            )
    }
    fn detail_track_table(
        &self,
        tracks: &[Track],
        playlist: bool,
        width: f32,
        source_indices: Option<std::sync::Arc<Vec<usize>>>,
        cx: &Context<Self>,
    ) -> Div {
        let snapshot = std::sync::Arc::new(tracks.to_vec());
        let show_album = playlist && width >= 700.;
        let row_height = if playlist && !show_album {
            72.
        } else if self.compact {
            48.
        } else {
            64.
        };
        let album_width = ((width - 48.) * 0.24).clamp(120., 230.);
        let view = cx.entity();
        let current_index = if tracks.iter().map(|t| &t.id).eq(self
            .queue
            .tracks
            .iter()
            .map(|t| &t.id))
        {
            self.queue.current
        } else {
            self.queue
                .now()
                .and_then(|now| tracks.iter().position(|t| t.id == now.id))
        };
        let height = tracks.len() as f32 * row_height;
        col()
            .w_full()
            .min_w_0()
            .child(
                row()
                    .h(px(40.))
                    .px_3()
                    .gap_3()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(caption("#", SECONDARY).w(px(24.)).flex_shrink_0())
                    .child(text("Title", 12., SECONDARY).flex_1().min_w_0())
                    .when(show_album, |el| {
                        el.child(
                            text("Album", 12., SECONDARY)
                                .w(px(album_width))
                                .flex_shrink_0(),
                        )
                    })
                    .child(
                        div()
                            .w(px(52.))
                            .flex_shrink_0()
                            .child(icon("clock", 16., SECONDARY)),
                    )
                    .child(div().w(px(72.)).flex_shrink_0()),
            )
            .child(
                self.page_track_rows(snapshot.len(), row_height, cx, move |range, _, app| {
                    view.update(app, |this, cx| {
                        range
                            .map(|index| {
                                let track = &snapshot[index];
                                let current = current_index == Some(index);
                                let rows = snapshot.clone();
                                let favorite = track.id.clone();
                                let menu = track.clone();
                                let source_index = source_indices
                                    .as_ref()
                                    .and_then(|indices| indices.get(index))
                                    .copied();
                                let key_rows = snapshot.clone();
                                let album_id = track.album_id.clone();
                                row()
                                    .id(("detail-track", index))
                                    .focusable()
                                    .tab_index(0)
                                    .when(this.keyboard_focus_visible, |el| {
                                        el.focus(|style| style.bg(rgb(0x303030)))
                                    })
                                    .bg(rgb(
                                        if this.selected_tracks.iter().any(|s| s.id == track.id) {
                                            BORDER
                                        } else {
                                            PANEL
                                        },
                                    ))
                                    .on_drag(
                                        TrackDrag {
                                            tracks: if this
                                                .selected_tracks
                                                .iter()
                                                .any(|s| s.id == track.id)
                                            {
                                                this.selected_tracks.clone()
                                            } else {
                                                vec![track.clone()]
                                            },
                                        },
                                        |d, _, _, cx| cx.new(|_| d.clone()),
                                    )
                                    .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                                            if e.keystroke.modifiers.control
                                                || e.keystroke.modifiers.shift
                                            {
                                                s.select_tracks(
                                                    &key_rows,
                                                    index,
                                                    e.keystroke.modifiers.shift,
                                                );
                                            } else {
                                                // GPUI's keyup click performs ordinary activation.
                                            }
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    }))
                                    .w_full()
                                    .h(px(row_height))
                                    .px_3()
                                    .gap_3()
                                    .rounded(px(5.))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(ELEV)))
                                    .child(div().w(px(24.)).flex_shrink_0().child(
                                        if current && this.playing {
                                            icon("eq", 18., ACCENT).into_any_element()
                                        } else {
                                            caption(
                                                (index + 1).to_string(),
                                                if current { ACCENT } else { SECONDARY },
                                            )
                                            .into_any_element()
                                        },
                                    ))
                                    .child(
                                        row()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_3()
                                            .when(playlist, |el| {
                                                el.child(this.track_artwork(track, 40.))
                                            })
                                            .child(
                                                col()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap_1()
                                                    .child(
                                                        text(
                                                            track.title.clone(),
                                                            14.,
                                                            if current { ACCENT } else { TEXT },
                                                        )
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .whitespace_normal()
                                                        .text_ellipsis()
                                                        .line_clamp(1),
                                                    )
                                                    .when(!show_album && playlist, |el| {
                                                        el.child(
                                                            caption(track.album.clone(), MUTED)
                                                                .whitespace_normal()
                                                                .text_ellipsis()
                                                                .line_clamp(1),
                                                        )
                                                    })
                                                    .child(this.artist_links(
                                                        ("detail-track-artists", index),
                                                        this.library.track_artist_credits(track),
                                                        12.,
                                                        SECONDARY,
                                                        cx,
                                                    )),
                                            ),
                                    )
                                    .when(show_album, |el| {
                                        el.child(
                                            text(track.album.clone(), 12., SECONDARY)
                                                .id(("detail-track-album", index))
                                                .w(px(album_width))
                                                .flex_shrink_0()
                                                .whitespace_normal()
                                                .text_ellipsis()
                                                .line_clamp(1)
                                                .when(!album_id.is_empty(), |el| {
                                                    el.hover(|s| s.text_color(rgb(TEXT))).on_click(
                                                        cx.listener(move |s, _, _, cx| {
                                                            cx.stop_propagation();
                                                            s.navigate(
                                                                Page::Album(album_id.clone()),
                                                                cx,
                                                            );
                                                        }),
                                                    )
                                                }),
                                        )
                                    })
                                    .child(
                                        caption(duration(track.duration), SECONDARY)
                                            .w(px(52.))
                                            .flex_shrink_0(),
                                    )
                                    .child(
                                        row()
                                            .w(px(72.))
                                            .flex_shrink_0()
                                            .child(this.ib(
                                                ("detail-star", index),
                                                "heart",
                                                this.favorites.contains(&track.id),
                                                cx,
                                                move |s, _, cx| {
                                                    cx.stop_propagation();
                                                    s.favorite(favorite.clone());
                                                },
                                            ))
                                            .child(this.ib(
                                                ("detail-menu", index),
                                                "more",
                                                false,
                                                cx,
                                                move |s, _, cx| {
                                                    cx.stop_propagation();
                                                    s.context_track = Some(menu.clone());
                                                    s.context_track_row = source_index;
                                                },
                                            )),
                                    )
                                    .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                                        if e.modifiers().control || e.modifiers().shift {
                                            s.select_tracks(&rows, index, e.modifiers().shift);
                                            cx.notify();
                                            return;
                                        }
                                        w.focus(&s.focus);
                                        s.play_tracks((*rows).clone(), index);
                                        cx.notify();
                                    }))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .h(px(height))
                .w_full(),
            )
    }
    fn featured_artist_shelf(&self, tracks: &[Track], cx: &Context<Self>) -> Div {
        let artists = self.library.featured_artists(tracks);
        col().gap_3().child(heading("Featured artists", 24.)).child(
            row()
                .id("featured-artists-scroll")
                .min_w_0()
                .w_full()
                .overflow_x_scroll()
                .map(scroll_axis_only)
                .gap_2()
                .pb_2()
                .children(artists.iter().take(12).enumerate().map(|(index, artist)| {
                    let name = artist.name.clone();
                    let artist_credit = ArtistCredit {
                        id: artist.id.clone(),
                        name: name.clone(),
                    };
                    col()
                        .id(("featured-artist", index))
                        .w(px(172.))
                        .flex_shrink_0()
                        .p_2()
                        .gap_2()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(ELEV)))
                        .child(div().size(px(156.)).rounded_full().overflow_hidden().child(
                            if artist.cover_art.is_empty() {
                                row()
                                    .size(px(156.))
                                    .rounded_full()
                                    .bg(rgb(ELEV))
                                    .justify_center()
                                    .child(icon("artists", 56., SECONDARY))
                                    .into_any_element()
                            } else {
                                self.artwork_with_radius(&artist.cover_art, &artist.name, 156., 78.)
                            },
                        ))
                        .child(
                            text(artist.name.clone(), 14., TEXT)
                                .font_weight(FontWeight::SEMIBOLD)
                                .whitespace_normal()
                                .text_ellipsis()
                                .line_clamp(1),
                        )
                        .child(caption("Artist", SECONDARY))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.open_artist_credit(artist_credit.clone(), cx)
                        }))
                })),
        )
    }
    fn playlist_shelf(&self, exclude: &str, cx: &Context<Self>) -> Div {
        col().gap_3().child(heading("More playlists", 24.)).child(
            row()
                .id("related-playlists-scroll")
                .min_w_0()
                .w_full()
                .overflow_x_scroll()
                .map(scroll_axis_only)
                .gap_2()
                .pb_2()
                .children(
                    self.library
                        .playlists
                        .iter()
                        .filter(|playlist| playlist.id != exclude)
                        .take(12)
                        .enumerate()
                        .map(|(index, playlist)| {
                            let id = playlist.id.clone();
                            col()
                                .id(("related-playlist", index))
                                .w(px(188.))
                                .flex_shrink_0()
                                .p_2()
                                .gap_2()
                                .rounded(px(8.))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(ELEV)))
                                .child(self.playlist_artwork(playlist, 172.))
                                .child(
                                    text(playlist.name.clone(), 14., TEXT)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .line_clamp(2),
                                )
                                .child(caption(format!("{} songs", playlist.song_count), SECONDARY))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.navigate(Page::Playlist(id.clone()), cx)
                                }))
                        }),
                ),
        )
    }
    fn detail(&self, id: &str, playlist: bool, width: f32, cx: &Context<Self>) -> Div {
        let (title, artist, artist_id, year, art, tracks, description, count, total) = if playlist {
            if let Some(p) = self.library.playlists.iter().find(|p| p.id == id) {
                (
                    p.name.clone(),
                    if p.owner.is_empty() {
                        "Your playlist".into()
                    } else {
                        p.owner.clone()
                    },
                    String::new(),
                    0,
                    p.cover_art.clone(),
                    p.tracks.clone(),
                    p.comment.clone(),
                    p.song_count,
                    p.duration,
                )
            } else {
                return col().child(self.empty(
                    "Playlist unavailable",
                    "Choose a playlist from your library.",
                    "playlist",
                ));
            }
        } else if let Some(a) = self.library.albums.iter().find(|a| a.id == id) {
            (
                a.name.clone(),
                a.artist.clone(),
                a.artist_id.clone(),
                a.year,
                a.cover_art.clone(),
                a.tracks.clone(),
                String::new(),
                a.song_count,
                a.duration,
            )
        } else {
            return col()
                .gap_3()
                .child(
                    caption(
                        self.load_errors
                            .get(&format!("album:{id}"))
                            .cloned()
                            .unwrap_or_else(|| "Loading album from your server…".into()),
                        ACCENT,
                    )
                    .p_6(),
                )
                .child(self.button(
                    "retry-missing-album",
                    "Retry",
                    Some("refresh"),
                    false,
                    cx,
                    |s, _, cx| s.retry_page(cx),
                ));
        };
        let edge = if width >= 850. { 232. } else { 176. };
        let font_size = if title.chars().count() > 36 {
            36.
        } else if width >= 950. {
            64.
        } else {
            44.
        };
        let play = tracks.clone();
        let queued = tracks.clone();
        let collection_key = format!("{}:{id}", if playlist { "playlist" } else { "album" });
        let saved = self.saved_collections.contains(&collection_key);
        let header_credits = self
            .library
            .albums
            .iter()
            .find(|album| album.id == id)
            .map(|album| self.library.album_artist_credits(album))
            .unwrap_or_default();
        let gradient_art = self.page_art();
        let query = self.detail_filter.read(cx).content.to_lowercase();
        let filtered_rows = collection_rows(&tracks, &query, self.detail_sort);
        let source_indices = playlist.then(|| {
            std::sync::Arc::new(
                filtered_rows
                    .iter()
                    .map(|(index, _)| *index)
                    .collect::<Vec<_>>(),
            )
        });
        let filtered: Vec<_> = filtered_rows.into_iter().map(|(_, track)| track).collect();
        let album_refs: Vec<_> = self
            .library
            .albums
            .iter()
            .filter(|album| tracks.iter().any(|track| track.album_id == album.id))
            .collect();
        let more_by: Vec<_> = self
            .library
            .artist_albums(&artist, &artist_id)
            .into_iter()
            .filter(|album| album.id != id)
            .collect();
        let more_albums: Vec<_> = self
            .library
            .albums
            .iter()
            .filter(|album| album.id != id && !more_by.iter().any(|other| other.id == album.id))
            .take(12)
            .collect();
        col().min_w_0()
            .child(row().items_end().gap_6().p_6().pt_10()
                .bg(self.cover_header_gradient(&gradient_art))
                .child(if playlist {
                    self.playlist_artwork(self.library.playlists.iter().find(|p| p.id == id).unwrap(), edge)
                } else { self.artwork(&art, &title, edge) })
                .child(col().flex_1().min_w_0().gap_3()
                    .child(caption(if playlist { "Playlist" } else { "Album" }, TEXT))
                    .child(heading(title, font_size).line_height(relative(1.1)).whitespace_normal().text_ellipsis().line_clamp(1))
                    .when(!description.is_empty(), |el| el.child(text(description, 13., SECONDARY).line_clamp(3)))
                    .child(row().gap_2().flex_wrap()
                        .child(if playlist { text(artist.clone(), 12., TEXT).font_weight(FontWeight::SEMIBOLD).into_any_element() }
                            else { self.artist_links("detail-artist", header_credits, 12., TEXT, cx).into_any_element() })
                        .child(caption(format!("{}{} · {}", if year > 0 { format!("{year} · ") } else { String::new() },
                            counted(if tracks.is_empty() { count as usize } else { tracks.len() }, "song"),
                            collection_duration(if tracks.is_empty() { total } else { tracks.iter().map(|track| track.duration).sum() })), SECONDARY)))))
            .child(col().relative().p_6().pt_5().gap_6().bg(rgb(PANEL))
                .child(div().absolute().top_0().left_0().w_full().h(px(180.)).bg(self.cover_gradient(&gradient_art)))
                .child(row().gap_4().flex_wrap()
                    .child(self.collection_play_button("play-detail", play, 56., cx))
                    .child(self.detail_action("detail-shuffle", "shuffle", self.shuffle, cx, move |s, _, _| {
                        s.toggle_shuffle();
                    }).size(px(40.)))
                    .child(self.detail_action("detail-save", if saved { "circle-check" } else { "circle-plus" }, saved, cx, move |s, _, _| {
                        if !s.saved_collections.remove(&collection_key) { s.saved_collections.insert(collection_key.clone()); }
                    }).size(px(40.)))
                    .child(self.detail_action("detail-enqueue", "queue", false, cx, move |s, _, _| {
                        if !queued.is_empty() { s.enqueue(queued.clone(), false); s.message("Added to queue", false); }
                    }).size(px(40.)))
                    .child(self.detail_action("detail-more", "more", self.detail_menu_open, cx, |s, _, _| s.detail_menu_open = !s.detail_menu_open).size(px(40.)))
                    .when(playlist && self.playlist_write_pending, |el| el.child(caption("Saving changes…", SECONDARY)))
                    .child(div().flex_1())
                    .when(self.detail_search_open, |el| el.child(field(&self.detail_filter, cx).w(px(160.))))
                    .child(self.ib("detail-find", "search", self.detail_search_open, cx, |s, w, cx| {
                        s.detail_search_open = !s.detail_search_open;
                        if s.detail_search_open { w.focus(&s.detail_filter.focus_handle(cx)); }
                        else { s.detail_filter.update(cx, |input, cx| input.set("", cx)); }
                    }))
                    .child(self.button("detail-sort", ["Custom order", "Title", "Artist", "Duration"][self.detail_sort as usize], Some("list"), false, cx,
                        |s, _, _| s.choice_menu = Some(Choice::TrackSort))))
                .when(self.loading_resources.contains(&format!("{}:{id}", if playlist { "playlist" } else { "album" })) && tracks.is_empty(), |el| el.child(col().gap_0()
                    .child(caption("Loading songs…",SECONDARY).h(px(40.)))
                    .children((0..count.clamp(1,10)).map(|_|row().h(px(if self.compact {48.}else{64.})).gap_3().items_center()
                        .child(div().size(px(28.)).rounded(px(4.)).bg(rgb(ELEV)))
                        .child(div().w(relative(0.65)).h(px(12.)).rounded(px(4.)).bg(rgb(ELEV)))))))
                .when_some(self.load_errors.get(&format!("{}:{id}", if playlist { "playlist" } else { "album" })), |el, error| el.child(caption(error.clone(), ORANGE)).child(self.button("retry-collection", "Retry loading", Some("refresh"), false, cx, |s, _, cx| s.retry_page(cx))))
                .when(playlist && tracks.is_empty() && !self.loading_resources.contains(&format!("playlist:{id}")) && !self.load_errors.contains_key(&format!("playlist:{id}")), |el| el.child(self.empty("This playlist has no songs", "Open a song's More actions menu and choose Add to playlist to get started.", "playlist")))
                .when(!tracks.is_empty(), |el| el.child(self.detail_track_table(&filtered, playlist, width, source_indices.clone(), cx)))
                .when(!tracks.is_empty() && filtered.is_empty(), |el| el.child(caption("No songs match your search.", SECONDARY)))
                .when(playlist && !tracks.is_empty(), |el| el.child(self.featured_artist_shelf(&tracks, cx)))
                .when(playlist && !album_refs.is_empty(), |el| el.child(col().gap_3().child(heading("Albums in this playlist", 24.))
                    .child(self.home_shelf("playlist-albums-scroll", &album_refs, cx))))
                .when(!playlist, |el| el.child(col().gap_3()
                    .child(heading(format!("More by {artist}"), 24.))
                    .when(!more_by.is_empty(), |el| el.child(self.home_shelf("more-by-artist-scroll", &more_by, cx)))
                    .when(more_by.is_empty(), |el| el.child(text("No other releases by this artist are available in your library.", 13., SECONDARY)))))
                .when(!playlist && !more_albums.is_empty(), |el| el.child(col().gap_3().child(heading("More albums", 24.))
                    .child(self.home_shelf("more-albums-scroll", &more_albums, cx))))
                .when(self.library.playlists.iter().any(|p| !playlist || p.id != id), |el| el.child(self.playlist_shelf(if playlist { id } else { "" }, cx))))
    }
    fn artist_index(&self, cx: &Context<Self>) -> Div {
        let view = cx.entity();
        let count = self.library.artists.len();
        col().child(
            self.virtual_list("artist-index", count, cx, move |range, _, app| {
                view.update(app, |this, cx| {
                    range
                        .map(|i| this.sidebar_entry(SidebarItem::Artist(i), cx))
                        .collect::<Vec<_>>()
                })
            })
            .h(px((count as f32 * 64.).min(560.)))
            .w_full(),
        )
    }
    fn artists(&self, width: f32, cx: &Context<Self>) -> Div {
        if !self.artist_detail {
            return col()
                .gap_4()
                .child(heading("Artists", 26.))
                .child(self.artist_index(cx));
        }
        let artist_id = self.selected_artist_id.as_str();
        let releases: Vec<_> = self
            .library
            .artist_albums(&self.selected_artist, artist_id)
            .into_iter()
            .cloned()
            .collect();
        let tracks: Vec<_> = releases
            .iter()
            .flat_map(|a| a.tracks.clone())
            .take(8)
            .collect();

        let artist_columns = (((width - 48.) / 160.).floor() as usize).clamp(1, 3);
        let artist_edge = ((width - 48. - 16. * (artist_columns - 1) as f32)
            / artist_columns as f32)
            .clamp(96., 210.);
        let share_artist = self.selected_artist.clone();
        let artist_art = self
            .library
            .artists
            .iter()
            .find(|a| a.id == artist_id)
            .map(|a| a.cover_art.as_str())
            .unwrap_or("");
        row().items_start().gap_6().child(
            col()
                .flex_1()
                .min_w_0()
                .gap_6()
                .child(
                    panel().bg(self.cover_gradient(artist_art)).child(
                        row()
                            .gap_5()
                            .child(
                                if self.selected_artist == "Burial" && self.server.is_none() {
                                    self.artwork("artist_burial.jpg", "Burial", 100.)
                                } else {
                                    self.artwork(artist_art, &self.selected_artist, 100.)
                                },
                            )
                            .child(
                                col()
                                    .gap_2()
                                    .child(caption("ARTIST · YOUR COLLECTION", PINK))
                                    .child(heading(self.selected_artist.clone(), 30.))
                                    .child(text(
                                        format!(
                                            "{} in your library",
                                            counted(releases.len(), "album")
                                        ),
                                        13.,
                                        SECONDARY,
                                    )),
                            ),
                    ),
                )
                .child(
                    row()
                        .gap_2()
                        .child(self.button(
                            "play-artist",
                            "Play artist",
                            Some("play"),
                            true,
                            cx,
                            |s, _, _| s.play_artist(false),
                        ))
                        .child(self.button(
                            "shuffle-artist",
                            "Shuffle artist",
                            Some("shuffle"),
                            false,
                            cx,
                            |s, _, _| s.play_artist(true),
                        )),
                )
                .child(
                    self.link("share-artist", "Share artist", cx, move |s, _, cx| {
                        s.share(&share_artist, None, cx)
                    }),
                )
                .child(
                    self.link("browse-all-artists", "All artists", cx, |s, _, _| {
                        s.artist_detail = false
                    }),
                )
                .child(heading("Albums in library", 18.))
                .child(self.album_grid(&releases, artist_columns, artist_edge, cx))
                .when(!tracks.is_empty(), |el| {
                    el.child(heading("Songs in your library", 18.))
                            .child(caption("A selection from albums you have opened. Play artist loads the available discography.",SECONDARY))
                        .child(self.table(&tracks, false, cx))
                }),
        )
    }
    fn search_page(&self, width: f32, cx: &Context<Self>) -> Div {
        let query = self.search.read(cx).content.to_string();
        let local = if query.trim().is_empty() {
            SearchResults::default()
        } else {
            self.library.search_categories(&query)
        };
        let mut results = if self.server.is_none() {
            local.clone()
        } else if self.search_results_query == query {
            self.search_results.clone()
        } else {
            local.clone()
        };
        results.playlists = local.playlists;
        let searching =
            self.server.is_some() && !query.trim().is_empty() && self.search_results_query != query;
        let selected = self.search_category;
        let categories = [
            (SearchCategory::All, "All", 0),
            (SearchCategory::Songs, "Songs", results.tracks.len()),
            (SearchCategory::Albums, "Albums", results.albums.len()),
            (SearchCategory::Artists, "Artists", results.artists.len()),
            (
                SearchCategory::Playlists,
                "Playlists",
                results.playlists.len(),
            ),
        ];
        let all = selected == SearchCategory::All;
        let available = (width - 48.).max(160.);
        let columns = (available / 184.).floor().max(1.);
        let edge = if all {
            156.
        } else {
            ((available - (columns - 1.) * 16.) / columns - 16.).clamp(96., 188.)
        };
        let songs = std::sync::Arc::new(results.tracks.clone());
        col()
            .gap_6()
            .child(heading(
                if query.trim().is_empty() {
                    "Search your library".into()
                } else {
                    format!("Search results for “{query}”")
                },
                24.,
            ))
            .child(
                row()
                    .gap_2()
                    .flex_wrap()
                    .children(categories.into_iter().map(|(category, label, _)| {
                        self.button(
                            SharedString::from(format!("search-category-{label}")),
                            label,
                            None,
                            selected == category,
                            cx,
                            move |s, _, _| s.search_category = category,
                        )
                    })),
            )
            .when(
                query.trim().is_empty() && !self.recent_searches.is_empty(),
                |el| {
                    el.child(
                        col()
                            .gap_2()
                            .child(heading("Recent searches", 18.))
                            .children(self.recent_searches.iter().enumerate().map(|(i, query)| {
                                let query = query.clone();
                                self.button(
                                    ("recent-search", i),
                                    &query.clone(),
                                    Some("search"),
                                    false,
                                    cx,
                                    move |s, _, cx| {
                                        s.search.update(cx, |input, cx| input.set(&query, cx))
                                    },
                                )
                            }))
                            .child(self.link(
                                "forget-search-history",
                                "Clear search history",
                                cx,
                                |s, _, _| s.recent_searches.clear(),
                            )),
                    )
                },
            )
            .when(
                !query.trim().is_empty() && results.is_empty() && !searching,
                |el| {
                    el.child(self.button(
                        "search-recover",
                        "Clear search and try another name",
                        Some("close"),
                        false,
                        cx,
                        |s, w, cx| {
                            s.search.update(cx, |i, cx| i.set("", cx));
                            w.focus(&s.search.focus_handle(cx));
                        },
                    ))
                },
            )
            .when(all && !query.trim().is_empty(), |el| {
                let q = query.trim().to_lowercase();
                if let Some((index, t)) = songs.iter().enumerate().min_by_key(|(_, t)| {
                    let title = t.title.to_lowercase();
                    if title == q {
                        0
                    } else if title.starts_with(&q) {
                        1
                    } else {
                        2
                    }
                }) {
                    let songs = songs.clone();
                    el.child(
                        col().gap_2().child(heading("Best song match", 18.)).child(
                            self.button(
                                "search-best",
                                &format!(
                                    "{} · {} · {} · {}",
                                    t.title,
                                    t.artist,
                                    t.album,
                                    duration(t.duration)
                                ),
                                Some("play"),
                                false,
                                cx,
                                move |s, _, _| s.play_tracks((*songs).clone(), index),
                            )
                            .max_w_full(),
                        ),
                    )
                } else {
                    el
                }
            })
            .when(searching, |el| {
                el.child(caption("Searching your server…", SECONDARY))
            })
            .when(results.is_empty() && !searching, |el| {
                el.child(self.empty(
                    if query.trim().is_empty() {
                        "Find your next favorite"
                    } else {
                        "No search results"
                    },
                    "Search for songs, albums, artists, or playlists.",
                    "search",
                ))
            })
            .children(
                categories
                    .into_iter()
                    .filter(|(category, _, count)| {
                        *category != SearchCategory::All
                            && *count > 0
                            && (all || *category == selected)
                    })
                    .map(|(category, label, count)| {
                        let cards: Vec<AnyElement> = match category {
                            SearchCategory::Songs => vec![
                                self.detail_track_table(
                                    &songs
                                        .iter()
                                        .take(if all { 8 } else { usize::MAX })
                                        .cloned()
                                        .collect::<Vec<_>>(),
                                    true,
                                    width,
                                    None,
                                    cx,
                                )
                                .into_any_element(),
                            ],
                            SearchCategory::Albums => results
                                .albums
                                .iter()
                                .take(if all { 8 } else { usize::MAX })
                                .enumerate()
                                .map(|(index, album)| {
                                    div()
                                        .p_2()
                                        .flex_shrink_0()
                                        .child(self.album_card(album, edge, cx, index))
                                        .into_any_element()
                                })
                                .collect(),
                            SearchCategory::Artists => results
                                .artists
                                .iter()
                                .take(if all { 8 } else { usize::MAX })
                                .enumerate()
                                .map(|(index, artist)| {
                                    let name = artist.name.clone();
                                    let artist_credit = ArtistCredit {
                                        id: artist.id.clone(),
                                        name: name.clone(),
                                    };
                                    let cover = if artist.cover_art.is_empty() {
                                        self.library
                                            .artist_albums(&artist.name, &artist.id)
                                            .first()
                                            .map(|album| album.cover_art.as_str())
                                            .unwrap_or("")
                                    } else {
                                        &artist.cover_art
                                    };
                                    col()
                                        .id(("search-artist", index))
                                        .w(px(edge + 16.))
                                        .flex_shrink_0()
                                        .p_2()
                                        .gap_2()
                                        .rounded(px(8.))
                                        .cursor_pointer()
                                        .hover(|style| style.bg(rgb(ELEV)))
                                        .child(self.artwork(cover, &artist.name, edge))
                                        .child(
                                            text(artist.name.clone(), 14., TEXT)
                                                .whitespace_normal()
                                                .text_ellipsis()
                                                .line_clamp(1),
                                        )
                                        .child(caption("Artist", SECONDARY))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.open_artist_credit(artist_credit.clone(), cx)
                                        }))
                                        .into_any_element()
                                })
                                .collect(),
                            SearchCategory::Playlists => results
                                .playlists
                                .iter()
                                .take(if all { 8 } else { usize::MAX })
                                .enumerate()
                                .map(|(index, playlist)| {
                                    let id = playlist.id.clone();
                                    col()
                                        .id(("search-playlist", index))
                                        .w(px(edge + 16.))
                                        .flex_shrink_0()
                                        .p_2()
                                        .gap_2()
                                        .rounded(px(8.))
                                        .cursor_pointer()
                                        .hover(|style| style.bg(rgb(ELEV)))
                                        .child(self.playlist_artwork(playlist, edge))
                                        .child(
                                            text(playlist.name.clone(), 14., TEXT)
                                                .whitespace_normal()
                                                .text_ellipsis()
                                                .line_clamp(1),
                                        )
                                        .child(
                                            caption(
                                                if playlist.owner.is_empty() {
                                                    "Playlist".into()
                                                } else {
                                                    format!("Playlist · {}", playlist.owner)
                                                },
                                                SECONDARY,
                                            )
                                            .whitespace_normal()
                                            .text_ellipsis()
                                            .line_clamp(1),
                                        )
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.navigate(Page::Playlist(id.clone()), cx)
                                        }))
                                        .into_any_element()
                                })
                                .collect(),
                            SearchCategory::All => vec![],
                        };
                        col()
                            .gap_3()
                            .child(
                                row()
                                    .justify_between()
                                    .child(heading(
                                        format!(
                                            "{label} · {count}{}",
                                            if self.server.is_some()
                                                && category != SearchCategory::Playlists
                                            {
                                                " loaded"
                                            } else {
                                                ""
                                            }
                                        ),
                                        22.,
                                    ))
                                    .when(all, |el| {
                                        el.child(self.link(
                                            SharedString::from(format!("search-show-{label}")),
                                            "Show all",
                                            cx,
                                            move |s, _, _| s.search_category = category,
                                        ))
                                    }),
                            )
                            .child(
                                row()
                                    .id(SharedString::from(format!("search-shelf-{label}")))
                                    .items_start()
                                    .gap_4()
                                    .w_full()
                                    .min_w_0()
                                    .when(all && category != SearchCategory::Songs, |el| {
                                        el.overflow_x_scroll().map(scroll_axis_only)
                                    })
                                    .when(!all && category != SearchCategory::Songs, |el| {
                                        el.flex_wrap()
                                    })
                                    .children(cards.into_iter().take(if all {
                                        8
                                    } else {
                                        usize::MAX
                                    })),
                            )
                    }),
            )
            .when(
                !all && !results.is_empty()
                    && !categories
                        .iter()
                        .any(|(category, _, count)| *category == selected && *count > 0),
                |el| el.child(caption("No matches in this category.", SECONDARY)),
            )
            .when(self.search_has_more && !self.search_loading, |el| {
                el.child(self.button(
                    "more-search",
                    "Load more results",
                    Some("down"),
                    false,
                    cx,
                    |s, _, cx| s.more_search(cx),
                ))
            })
            .when(self.search_loading, |el| {
                el.child(caption("Loading results…", SECONDARY))
            })
    }
    fn playlists_page(&self, cx: &Context<Self>) -> Div {
        let count = self.library.playlists.len();
        let view = cx.entity();
        col()
            .gap_4()
            .child(heading("Playlists", 26.))
            .child(self.button(
                "create-playlist",
                "Create playlist",
                Some("plus"),
                false,
                cx,
                |s, w, cx| s.open_playlist_dialog(PlaylistDialog::New(vec![]), w, cx),
            ))
            .child(self.button(
                "refresh-playlists",
                "Refresh",
                Some("refresh"),
                false,
                cx,
                |s, _, cx| s.refresh(cx),
            ))
            .when(count == 0, |el| {
                el.child(caption("No playlists on this server.", SECONDARY))
            })
            .child(
                self.virtual_list("playlist-index", count, cx, move |range, _, app| {
                    view.update(app, |this, cx| {
                        range
                            .map(|i| this.sidebar_entry(SidebarItem::Playlist(i), cx))
                            .collect::<Vec<_>>()
                    })
                })
                .h(px((count as f32 * 64.).min(560.)))
                .w_full(),
            )
    }
    fn songs_page(&self, cx: &Context<Self>) -> Div {
        col().gap_4().child(heading("Loaded songs", 26.))
            .child(caption("Songs from opened collections and searches. Global search queries your entire server.", SECONDARY))
            .child(self.button("songs-search", "Search server", Some("search"), false, cx, |s, w, cx| { s.navigate(Page::Search, cx); w.focus(&s.search.focus_handle(cx)); }))
            .child(self.table(&self.library.tracks, true, cx))
    }
    fn favorites_page(&self, width: f32, cx: &Context<Self>) -> Div {
        let tracks = self.favorite_tracks();
        let total: u32 = tracks.iter().map(|track| track.duration).sum();
        let edge = if width >= 850. { 232. } else { 176. };
        let owner = self
            .server
            .as_ref()
            .and_then(|server| server.username())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("Your collection");
        let filtered: Vec<_> = collection_rows(
            &tracks,
            &self.detail_filter.read(cx).content,
            self.detail_sort,
        )
        .into_iter()
        .map(|(_, track)| track)
        .collect();
        let queued = tracks.clone();
        col()
            .min_w_0()
            .child(
                row()
                    .items_end()
                    .gap_6()
                    .p_6()
                    .pt_10()
                    .bg(self.cover_header_gradient(""))
                    .child(self.favorites_artwork(edge))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap_3()
                            .child(caption("Playlist", TEXT))
                            .child(
                                heading("Favorite Songs", if width >= 950. { 64. } else { 44. })
                                    .line_height(relative(1.1)),
                            )
                            .child(
                                row()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(
                                        text(owner.to_owned(), 12., TEXT)
                                            .font_weight(FontWeight::SEMIBOLD),
                                    )
                                    .child(caption(
                                        format!(
                                            "· {} · {}",
                                            counted(tracks.len(), "song"),
                                            collection_duration(total)
                                        ),
                                        SECONDARY,
                                    )),
                            ),
                    ),
            )
            .child(
                col()
                    .relative()
                    .p_6()
                    .pt_5()
                    .gap_6()
                    .bg(rgb(PANEL))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .w_full()
                            .h(px(180.))
                            .bg(self.cover_gradient("")),
                    )
                    .child(
                        row()
                            .gap_4()
                            .flex_wrap()
                            .child(self.collection_play_button(
                                "play-favorites",
                                tracks.clone(),
                                56.,
                                cx,
                            ))
                            .child(
                                self.detail_action(
                                    "favorites-shuffle",
                                    "shuffle",
                                    self.shuffle,
                                    cx,
                                    |s, _, _| s.toggle_shuffle(),
                                )
                                .size(px(40.)),
                            )
                            .child(
                                self.detail_action(
                                    "favorites-enqueue",
                                    "queue",
                                    false,
                                    cx,
                                    move |s, _, _| {
                                        if !queued.is_empty() {
                                            s.enqueue(queued.clone(), false);
                                            s.message("Favorite songs added to queue", false);
                                        }
                                    },
                                )
                                .size(px(40.)),
                            )
                            .child(div().flex_1())
                            .when(self.detail_search_open, |el| {
                                el.child(field(&self.detail_filter, cx).w(px(160.)))
                            })
                            .child(self.ib(
                                "favorites-find",
                                "search",
                                self.detail_search_open,
                                cx,
                                |s, window, cx| {
                                    s.detail_search_open = !s.detail_search_open;
                                    if s.detail_search_open {
                                        window.focus(&s.detail_filter.focus_handle(cx));
                                    } else {
                                        s.detail_filter.update(cx, |input, cx| input.set("", cx));
                                    }
                                },
                            ))
                            .child(self.button(
                                "favorites-sort",
                                Choice::TrackSort.labels()[self.detail_sort as usize],
                                Some("list"),
                                false,
                                cx,
                                |s, _, _| s.choice_menu = Some(Choice::TrackSort),
                            )),
                    )
                    .when(tracks.is_empty(), |el| {
                        el.child(self.empty(
                            "Your favorite songs belong here",
                            "Click a heart beside a song to add it to this collection.",
                            "heart",
                        ))
                    })
                    .when(!tracks.is_empty(), |el| {
                        el.child(self.detail_track_table(&filtered, true, width, None, cx))
                    })
                    .when(!tracks.is_empty() && filtered.is_empty(), |el| {
                        el.child(caption("No songs match your search.", SECONDARY))
                    }),
            )
    }
    pub(crate) fn playing_album_artists(&self, track: &Track) -> Vec<ArtistCredit> {
        if !track.album_artists.is_empty() || !track.album_artist.trim().is_empty() {
            return self
                .library
                .artist_credits(&track.album_artist, "", &track.album_artists);
        }
        self.library
            .albums
            .iter()
            .find(|album| album.id == track.album_id)
            .map(|album| self.library.album_artist_credits(album))
            .filter(|artists| !artists.is_empty())
            .unwrap_or_else(|| self.library.track_artist_credits(track))
    }
    fn playing_lyrics(&self) -> Option<Lyrics> {
        let track = self.queue.now()?;
        if self.server.is_none() && track.id == "demo-0-0" {
            return Some(Lyrics {
                synced: true,
                line: [
                    (0, "Salt on the windowsill, dusk on the bay"),
                    (37000, "We kept the upright piano in tune for the rain"),
                    (74000, "Through the glass harbor, the ferry lights fade"),
                    (111000, "Every quiet measure finds its own way"),
                    (148000, "Hold onto the tape loop before it unwinds"),
                    (185000, "Midnight settles softly behind the pines"),
                ]
                .into_iter()
                .map(|(start, value)| LyricsLine {
                    start: Some(start),
                    value: value.into(),
                })
                .collect(),
                ..Lyrics::default()
            });
        }
        // A track switch renders before the next worker tick; never flash old lyrics.
        if !self.lyrics_match_current() {
            return None;
        }
        self.now_playing_lyrics
            .iter()
            .find(|lyrics| lyrics.line.iter().any(|line| !line.value.trim().is_empty()))
            .cloned()
    }
    fn playing_lyrics_card(&self, lyrics: Lyrics, cx: &Context<Self>) -> Div {
        let active = if lyrics.synced {
            lyrics
                .line
                .iter()
                .rposition(|line| {
                    line.start
                        .is_some_and(|start| self.progress * 1000. >= start as f64)
                })
                .unwrap_or(0)
        } else {
            0
        };
        let first = if self.lyrics_expanded { 0 } else { active };
        let count = if self.lyrics_expanded {
            lyrics.line.len()
        } else {
            3
        };
        let synced = lyrics.synced;
        col()
            .flex_shrink_0()
            .p_4()
            .gap_3()
            .rounded(px(12.))
            .bg(rgb(ELEV))
            .child(
                row()
                    .justify_between()
                    .child(heading("Lyrics", 15.))
                    .child(self.link(
                        "playing-lyrics-expand",
                        if self.lyrics_expanded {
                            "Show less"
                        } else {
                            "Show more"
                        },
                        cx,
                        |s, _, _| s.lyrics_expanded = !s.lyrics_expanded,
                    )),
            )
            .children(
                lyrics
                    .line
                    .into_iter()
                    .enumerate()
                    .skip(first)
                    .take(count)
                    .map(|(i, line)| {
                        text(
                            line.value,
                            20.,
                            if i == active || !synced { TEXT } else { MUTED },
                        )
                        .font_weight(FontWeight::BOLD)
                        .id(("playing-lyric", i))
                        .when_some(
                            line.start.filter(|_| synced),
                            |el, start| {
                                el.cursor_pointer()
                                    .hover(|style| style.text_color(rgb(ACCENT)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.seek(start as f64 / 1000.);
                                        cx.notify();
                                    }))
                            },
                        )
                    }),
            )
    }
    fn now_playing_sidebar(&self, width: f32, cx: &Context<Self>) -> Stateful<Div> {
        let current = self.queue.now();
        let mut scroll = col()
            .id("now-playing-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .map(scroll_axis_only)
            .gap_4();
        if let Some(track) = current {
            scroll = scroll
                .child(self.artwork(self.library.track_cover(track), &track.album, width - 32.))
                .child(
                    col()
                        .flex_shrink_0()
                        .gap_2()
                        .child(heading(track.title.clone(), 24.))
                        .child(self.artist_links(
                            "playing-track-artists",
                            self.library.track_artist_credits(track),
                            14.,
                            SECONDARY,
                            cx,
                        )),
                );
            if let Some(lyrics) = self.playing_lyrics() {
                scroll = scroll.child(self.playing_lyrics_card(lyrics, cx));
            }
            for (i, credit) in self.playing_album_artists(track).into_iter().enumerate() {
                let artist = self.library.artists.iter().find(|artist| {
                    if credit.id.is_empty() {
                        artist.name.eq_ignore_ascii_case(&credit.name)
                    } else {
                        artist.id == credit.id
                    }
                });
                let artwork = artist.map(|artist| artist.cover_art.as_str()).unwrap_or("");
                scroll = scroll.child(
                    col()
                        .flex_shrink_0()
                        .rounded(px(12.))
                        .bg(rgb(ELEV))
                        .overflow_hidden()
                        .child(
                            col()
                                .p_4()
                                .gap_3()
                                .child(heading("About the artist", 15.))
                                .child(self.artwork(artwork, &credit.name, width - 64.))
                                .child(self.artist_links(
                                    ("playing-album-artist", i),
                                    vec![credit],
                                    17.,
                                    TEXT,
                                    cx,
                                )),
                        ),
                );
            }
            let performers = self.library.track_artist_credits(track);
            let mut credits = col()
                .flex_shrink_0()
                .p_4()
                .gap_3()
                .rounded(px(12.))
                .bg(rgb(ELEV))
                .child(heading("Credits", 15.))
                .children(performers.into_iter().enumerate().map(|(i, credit)| {
                    col()
                        .gap_1()
                        .child(self.artist_links(
                            ("playing-performer", i),
                            vec![credit],
                            14.,
                            TEXT,
                            cx,
                        ))
                        .child(caption("Performing artist", SECONDARY))
                }));
            for (i, contributor) in track
                .contributors
                .iter()
                .enumerate()
                .filter(|(_, contributor)| !contributor.artist.name.trim().is_empty())
            {
                credits = credits.child(
                    col()
                        .gap_1()
                        .child(self.artist_links(
                            ("playing-contributor", i),
                            vec![contributor.artist.clone()],
                            14.,
                            TEXT,
                            cx,
                        ))
                        .child(caption(
                            if contributor.sub_role.trim().is_empty() {
                                contributor.role.clone()
                            } else {
                                format!("{} · {}", contributor.role, contributor.sub_role)
                            },
                            SECONDARY,
                        )),
                );
            }
            scroll = scroll.child(credits);
        } else {
            scroll = scroll
                .child(self.artwork("", "Muscx", width - 32.))
                .child(heading("Nothing playing", 22.));
        }
        col()
            .id("now-playing-panel")
            .w_full()
            .h_full()
            .min_w_0()
            .p_4()
            .gap_4()
            .bg(rgb(PANEL))
            .child(heading("Now Playing", 16.))
            .child(scroll)
    }
    fn queue_sidebar(&self, cx: &Context<Self>) -> Stateful<Div> {
        let snapshot = std::sync::Arc::new(self.queue.tracks.clone());
        let first = self
            .queue
            .current
            .map_or(0, |index| index + 1)
            .min(snapshot.len());
        let count = snapshot.len() - first;
        let view = cx.entity();
        col()
            .id("queue-panel")
            .size_full()
            .p_4()
            .gap_4()
            .bg(rgb(PANEL))
            .child(
                row()
                    .justify_between()
                    .child(heading("Queue", 16.))
                    .child(self.ib("close-queue", "close", false, cx, |s, _, _| {
                        s.set_queue_open(false)
                    })),
            )
            .child(
                row()
                    .justify_between()
                    .child(heading("Next in queue", 15.))
                    .when(count > 0, |el| {
                        el.child(self.link("clear-upcoming", "Clear", cx, |s, _, _| {
                            s.clear_upcoming();
                        }))
                    }),
            )
            .when(count == 0, |el| {
                el.child(text("No songs next in queue", 13., SECONDARY))
            })
            .when(count > 0, |el| {
                el.child(
                    self.virtual_list("upcoming-queue", count, cx, move |range, _, app| {
                        view.update(app, |this, cx| {
                            range
                                .map(|row_index| {
                                    let index = first + row_index;
                                    let track = &snapshot[index];
                                    row()
                                        .id(("upcoming-track", index))
                                        .on_drag(
                                            QueueDrag {
                                                from: index,
                                                tracks: snapshot.clone(),
                                            },
                                            |drag, _, _, cx| cx.new(|_| drag.clone()),
                                        )
                                        .on_drop(cx.listener(move |s, drag: &QueueDrag, _, cx| {
                                            cx.stop_propagation();
                                            let first =
                                                s.queue.current.map_or(0, |current| current + 1);
                                            if drag.from >= first
                                                && index >= first
                                                && s.queue
                                                    .tracks
                                                    .iter()
                                                    .map(|track| &track.id)
                                                    .eq(drag.tracks.iter().map(|track| &track.id))
                                            {
                                                s.move_queue_entry(drag.from, index);
                                            }
                                            cx.notify();
                                        }))
                                        .w_full()
                                        .h(px(68.))
                                        .gap_2()
                                        .p_2()
                                        .rounded(px(10.))
                                        .cursor_pointer()
                                        .hover(|style| style.bg(rgb(ELEV)))
                                        .child(this.artwork(
                                            this.library.track_cover(track),
                                            &track.album,
                                            40.,
                                        ))
                                        .child(
                                            col()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_1()
                                                .child(
                                                    text(track.title.clone(), 13., TEXT)
                                                        .text_ellipsis()
                                                        .line_clamp(1),
                                                )
                                                .child(
                                                    this.artist_links(
                                                        ("upcoming-artists", index),
                                                        this.library.track_artist_credits(track),
                                                        11.,
                                                        SECONDARY,
                                                        cx,
                                                    )
                                                    .max_h(px(18.))
                                                    .overflow_hidden(),
                                                ),
                                        )
                                        .child(this.ib(
                                            ("remove-upcoming", index),
                                            "close",
                                            false,
                                            cx,
                                            move |s, _, cx| {
                                                cx.stop_propagation();
                                                s.remove_queue(index);
                                            },
                                        ))
                                        .on_click(cx.listener(move |s, _, window, cx| {
                                            window.focus(&s.focus);
                                            s.queue.current = Some(index);
                                            s.start_current();
                                            cx.notify();
                                        }))
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                    .flex_1()
                    .min_h_0()
                    .w_full(),
                )
            })
    }
    fn player_sidebar(&self, width: f32, cx: &Context<Self>) -> Div {
        col()
            .relative()
            .w(px(width))
            .h_full()
            .min_w_0()
            .flex_shrink_0()
            .rounded(px(PANEL_RADIUS))
            .overflow_hidden()
            .child(self.now_playing_sidebar(width, cx))
            .when(self.queue_open, |el| {
                el.child(self.queue_sidebar(cx).absolute().top_0().left_0().occlude())
            })
            .child(card_corner_mask())
    }
    fn footer(&self, cx: &Context<Self>) -> Div {
        let current = self.queue.now();
        let star = current.map(|t| t.id.clone());
        let total = current.map(|t| t.duration).unwrap_or(0);
        let ratio = if total == 0 {
            0.
        } else {
            self.progress / total as f64
        };
        row()
            .h(px(88.))
            .min_h(px(88.))
            .w_full()
            .px_4()
            .gap_5()
            .bg(rgb(BG))
            .child(
                row()
                    .w(px(270.))
                    .flex_shrink_0()
                    .gap_3()
                    .child(self.artwork(
                        current.map(|t| self.library.track_cover(t)).unwrap_or(""),
                        current.map(|t| t.album.as_str()).unwrap_or("Muscx"),
                        48.,
                    ))
                    .child(
                        col()
                            .id("footer-current")
                            .w(px(160.))
                            .min_w_0()
                            .flex_shrink_0()
                            .gap_1()
                            .child(if let Some(track) = current {
                                self.track_album_link("footer-track-title", track, 14., TEXT, cx)
                                    .w(px(160.))
                                    .into_any_element()
                            } else {
                                text("Nothing playing", 14., TEXT)
                                    .whitespace_normal()
                                    .text_ellipsis()
                                    .line_clamp(1)
                                    .into_any_element()
                            })
                            .child(if let Some(track) = current {
                                self.artist_links(
                                    "footer-track-artists",
                                    self.library.track_artist_credits(track),
                                    12.,
                                    SECONDARY,
                                    cx,
                                )
                                .into_any_element()
                            } else {
                                text("Choose something you love", 12., SECONDARY)
                                    .whitespace_normal()
                                    .text_ellipsis()
                                    .line_clamp(1)
                                    .into_any_element()
                            }),
                    )
                    .child(self.ib(
                        "footer-star",
                        "heart",
                        current.is_some_and(|t| self.favorites.contains(&t.id)),
                        cx,
                        move |s, _, _| {
                            if let Some(id) = &star {
                                s.favorite(id.clone());
                            }
                        },
                    )),
            )
            .child(
                col()
                    .flex_1()
                    .items_center()
                    .gap_1()
                    .child(
                        row()
                            .gap_3()
                            .child(self.ib(
                                "shuffle-player",
                                "shuffle",
                                self.shuffle,
                                cx,
                                |s, _, _| s.toggle_shuffle(),
                            ))
                            .child(
                                self.ib("previous-player", "previous", false, cx, |s, _, _| {
                                    s.previous()
                                }),
                            )
                            .child(
                                row()
                                    .id("play-pause")
                                    .size(px(34.))
                                    .justify_center()
                                    .rounded_full()
                                    .bg(rgb(ACCENT))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(0xffffff)))
                                    .child(icon(
                                        if self.playing { "pause" } else { "play" },
                                        20.,
                                        0x161616,
                                    ))
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        w.focus(&s.focus);
                                        s.toggle_play();
                                        cx.notify();
                                    })),
                            )
                            .child(self.ib("next-player", "next", false, cx, |s, _, _| s.next()))
                            .child(self.ib(
                                "repeat-player",
                                "repeat",
                                self.repeat > 0,
                                cx,
                                |s, _, _| s.repeat = (s.repeat + 1) % 3,
                            )),
                    )
                    .child(
                        row()
                            .w_full()
                            .max_w(px(500.))
                            .gap_2()
                            .child(caption(duration(self.progress as u32), SECONDARY).w(px(40.)))
                            .child(
                                row()
                                    .id("seek-slider")
                                    .focusable()
                                    .tab_index(0)
                                    .when(self.keyboard_focus_visible, |el| {
                                        el.focus(|style| style.bg(rgb(0x303030)))
                                    })
                                    .flex_1()
                                    .h(px(24.))
                                    .relative()
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top(px(5.))
                                            .h(px(4.))
                                            .w_full()
                                            .rounded_full()
                                            .bg(rgb(BORDER)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top(px(5.))
                                            .h(px(4.))
                                            .w(relative(ratio.clamp(0., 1.) as f32))
                                            .rounded_full()
                                            .bg(rgb(ACCENT)),
                                    )
                                    .children((0usize..60).map(|i| {
                                        div()
                                            .id(("seek", i))
                                            .flex_1()
                                            .h(px(14.))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.seek(total as f64 * i as f64 / 59.);
                                                cx.notify();
                                            }))
                                    })),
                            )
                            .child(caption(duration(total), MUTED).w(px(40.))),
                    ),
            )
            .child(
                row()
                    .w(px(340.))
                    .justify_end()
                    .gap_2()
                    .child(self.button(
                        "playback-device",
                        "Devices",
                        Some("music"),
                        self.devices_open,
                        cx,
                        |s, _, _| s.devices_open = !s.devices_open,
                    ))
                    .child(self.ib("mute", "volume", false, cx, |s, _, _| {
                        s.muted = !s.muted;
                        if let Some(a) = &s.audio_ref() {
                            let _ = a.command(&["set", "mute", if s.muted { "yes" } else { "no" }]);
                        }
                    }))
                    .child(self.volume_slider(cx))
                    .child(self.ib(
                        "lyrics-player",
                        "lyrics",
                        self.lyrics_expanded && !self.queue_open,
                        cx,
                        |s, _, cx| s.toggle_page(Page::Lyrics, cx),
                    ))
                    .child(
                        self.ib("queue-toggle", "queue", self.queue_open, cx, |s, _, _| {
                            s.set_queue_open(!s.queue_open)
                        })
                        .on_drop(cx.listener(
                            |s, d: &TrackDrag, _, cx| {
                                s.enqueue(d.tracks.clone(), false);
                                s.message("Added to queue", false);
                                cx.notify();
                            },
                        )),
                    ),
            )
    }
    fn settings_row(&self, title: &str, description: &str, control: impl IntoElement) -> Div {
        row()
            .justify_between()
            .gap_4()
            .py_3()
            .border_b_1()
            .border_color(rgb(0x2c2c2c))
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(text(title.to_owned(), 14., TEXT))
                    .child(text(description.to_owned(), 13., SECONDARY)),
            )
            .child(control)
    }
    fn settings(&self, cx: &Context<Self>) -> Div {
        let section = self.settings_section;
        col().max_w(px(920.)).gap_5()
            .child(heading("Settings", 24.))
            .child(row().gap_2().flex_wrap().children(["Playback", "Appearance", "Library", "Connections", "Advanced"].into_iter().enumerate().map(|(i,label)| self.button(("settings-section",i), label, None, section==i, cx, move |s,_,_| s.settings_section=i))))
            .when(section==0, |el| el.child(panel().child(heading("Playback",18.))
                .child(self.settings_row("ReplayGain", "Normalize loudness across albums or songs.", self.button("gain",Choice::Gain.labels()[self.gain as usize],Some("down"),false,cx,|s,_,_|s.choice_menu=Some(Choice::Gain))))
                .child(self.settings_row("Streaming format", "Applies to the next song you start.", self.button("transcode",Choice::Format.labels()[self.transcode as usize],Some("down"),false,cx,|s,_,_|s.choice_menu=Some(Choice::Format))))
                .child(self.settings_row("Volume", "Player volume. Arrow keys adjust by 5%.", row().gap_2().child(self.button("vol-down","−",None,false,cx,|s,_,_|s.set_volume(s.volume.saturating_sub(5)))).child(caption(format!("{}%",self.volume),TEXT)).child(self.button("vol-up","+",None,false,cx,|s,_,_|s.set_volume(s.volume.saturating_add(5))))))
                .child(self.button("stop-clear-queue", "Stop and clear queue", None, false, cx, |s,_,_|s.clear_queue()))
                .child(text("Demo playback is silent. Connect your music server to listen.",12.,SECONDARY))))
            .when(section==1, |el| el.child(panel().child(heading("Appearance",18.))
                .child(self.settings_row("Compact song rows", "Show more songs per screen.", self.switch("compact", self.compact, cx, |s|s.compact= !s.compact)))
                .child(self.settings_row("Artwork initials", "Use initials when no cover is available.",self.switch("fallback",self.fallback,cx,|s|s.fallback= !s.fallback)))
                .child(self.settings_row("Compact sidebar", "Keep more room for browsing.",self.switch("sidebar-compact",self.compact_sidebar,cx,|s|s.compact_sidebar= !s.compact_sidebar)))
                .child(self.settings_row("Reduced motion", "Show notifications without animation.",self.switch("reduced-motion",self.reduced_motion,cx,|s|s.reduced_motion= !s.reduced_motion)))
                .child(self.button("reset-layout","Reset layout",Some("restore"),false,cx,|s,_,_|s.reset_layout()))))
            .when(section==2, |el| el.child(panel().child(heading("Library",18.))
                .child(self.settings_row("Rediscovery shelf", "Rotate through albums outside the Recently added shelf.",self.switch("rediscovery",self.show_rediscovery,cx,|s|s.show_rediscovery= !s.show_rediscovery)))
                .child(self.button("create-playlist-settings","Create playlist",Some("plus"),false,cx,|s,w,cx|s.open_playlist_dialog(PlaylistDialog::New(vec![]),w,cx)))
                .child(self.button("refresh-catalog","Refresh library",Some("refresh"),false,cx,|s,_,cx|s.refresh(cx)))
                .child(self.button("clear-history","Clear search history",None,false,cx,|s,_,_|s.recent_searches.clear()))
                .child(caption("Pin albums with the + button on their page. Pins, history and preferences stay on this computer; playlists and favorites synchronize with your server.",SECONDARY))))
            .when(section==3, |el| el.child(panel().child(heading("Connections",18.))
                .child(text(self.server.as_ref().map(|s|s.name()).unwrap_or_else(||"Demo library".into()),14.,TEXT))
                .child(row().gap_2().flex_wrap().child(self.button("switch-server","Switch server",Some("server"),false,cx,|s,_,cx|s.navigate(Page::Connect,cx)))
                    .child(self.button("sign-out","Sign out",None,false,cx,|s,_,cx|s.sign_out(cx))))
                .when(self.server.is_some(), |el| el.child(row().gap_2().flex_wrap()
                    .child(self.button("save-remote-queue", "Save queue to server", Some("server"), false, cx, |s,_,_|s.save_remote_queue()))
                    .child(self.button("resume-remote-queue", "Resume server queue", Some("refresh"), false, cx, |s,_,_|s.load_remote_queue()))))
                .child(heading("Listen on another Muscx device",18.))
                .child(text("1. Connect both devices to the same music server and account. 2. Configure the same handoff connection on each device in Advanced. 3. Open Devices in the player and choose where to listen.",13.,SECONDARY))
                .child(self.button("setup-handoff","Set up device connection",Some("forward"),false,cx,|s,_,_| {s.settings_section=4;s.advanced_connections=true;}))
                .child(caption(format!("Device connection: {}", self.connect_status),SECONDARY))))
            .when(section==4, |el| el.child(panel().child(heading("Advanced",18.))
                .child(self.button("show-relay","Device connection setup",Some("server"),self.advanced_connections,cx,|s,_,_|s.advanced_connections= !s.advanced_connections))
                .when(self.advanced_connections, |el| el.child(col().gap_3()
                    .child(text("Relay WebSocket URL",13.,TEXT)).child(field(&self.relay_url_input,cx))
                    .child(caption("Use the same trusted relay URL on both devices. Connection details are stored in your OS credential vault.",SECONDARY))
                    .child(row().gap_2().flex_wrap().child(self.button("relay-connect",if self.connect_connected {"Reconnect"} else {"Connect devices"},Some("forward"),false,cx,|s,_,cx|s.connect_relay_from_input(cx)))
                        .child(self.button("relay-disconnect","Disconnect devices",None,false,cx,|s,_,cx|s.disconnect_relay(cx))))
                    .child(caption(self.connect_status.clone(),SECONDARY))))
                .child(self.button("copy-diagnostics","Copy diagnostics",Some("server"),false,cx,|s,_,cx|s.copy_diagnostics(cx)))
                .child(heading("Keyboard shortcuts",18.))
                .children([("Play / pause","Space"),("Search","/"),("Toggle queue","Q / P"),("Favorite / shuffle / repeat","F / S / R"),("Seek 5 seconds","← / →"),("Volume 5%","↑ / ↓"),("Next / previous", "] / ["),("Library pages", "1–6"),("Settings", ","),("Close", "Escape")].into_iter().map(|(label,key)|row().justify_between().child(text(label,13.,SECONDARY)).child(badge(key,TEXT))))))
    }
    fn switch(
        &self,
        id: &'static str,
        on: bool,
        cx: &Context<Self>,
        action: impl Fn(&mut Self) + 'static,
    ) -> Stateful<Div> {
        self.button(
            id,
            if on { "On ●" } else { "○ Off" },
            None,
            on,
            cx,
            move |s, _, _| action(s),
        )
        .min_w(px(72.))
    }
    fn device_picker(&self, cx: &Context<Self>) -> impl IntoElement {
        let active = self.connect_session.active_device_id.as_deref();
        let local = self.connect_session.is_local_active() || !self.connect_connected;
        anchored().position(point(px(900.),px(72.))).snap_to_window_with_margin(px(8.)).child(panel().id("device-picker").w(px(360.)).max_h(px(520.)).overflow_y_scroll().map(scroll_axis_only).occlude().shadow_lg()
            .on_mouse_down_out(cx.listener(|s,_,_,cx|{s.devices_open=false;cx.notify();}))
            .child(row().justify_between().child(heading("Playback device",20.)).child(self.ib("close-devices","close",false,cx,|s,_,_|s.devices_open=false)))
            .child(caption("Select where music will play before transferring.",SECONDARY))
            .child(self.button("device-this-computer",if local {"✓ This computer"} else {"Play on this computer"},Some("music"),local,cx,|s,_,_|{if s.connect_connected && !s.connect_session.is_local_active() {s.start_current_at(s.progress,true);} }))
            .child(caption("This computer uses the default Windows audio output. Change that output in Windows Sound settings.",SECONDARY))
            .child(caption(self.device_playback_status(),TEXT))
            .child(caption(format!("Connection: {}",self.connect_status),SECONDARY))
            .when(self.connect_connected,|el|el.children(self.connect_session.other_devices().into_iter().enumerate().map(|(i,d)|{
                let id=d.device_id.clone(); let label=format!("{}{}",if active==Some(d.device_id.as_str()){"✓ Active on "}else{"Transfer to "},d.name);
                self.button(("device-target",i),&label,Some("forward"),active==Some(d.device_id.as_str()),cx,move|s,_,_| {if s.queue.now().is_none(){s.message("Choose a song before transferring playback",true);}else{s.transfer_to_device(id.clone(),s.playing);}})
            })))
            .when(!self.connect_connected || self.connect_session.other_devices().is_empty(),|el|el.child(caption("Waiting for another Muscx device. Check that it uses the same server account and device connection.",SECONDARY)))
            .child(self.button("device-setup","Connection setup / retry",Some("settings"),false,cx,|s,_,cx|{s.devices_open=false;s.settings_section=3;s.navigate(Page::Settings,cx);})))
    }
    fn connect_screen(&self, cx: &Context<Self>) -> Stateful<Div> {
        col().id("connect-scroll").size_full().overflow_y_scroll().map(scroll_axis_only).items_center().p_8().gap_5()
            .child(col().w(px(500.)).max_w_full().flex_shrink_0().my_auto().gap_5().child(row().justify_between().child(row().gap_3().child(div().size(px(14.)).rounded(px(2.)).bg(rgb(ACCENT))).child(heading("muscx",28.))).child(caption("OpenSubsonic Client",MUTED)))
                .child(panel().p_6().gap_5().child(col().gap_2().child(heading("Connect to server",24.)).child(text("Stream your personal library from Navidrome, Gonic, or any OpenSubsonic-compatible server.",13.,SECONDARY)))
                    .child(col().gap_2().child(text("Name",12.,SECONDARY)).child(field(&self.server_name,cx)))
                    .child(col().gap_2().child(text("Server URL",12.,SECONDARY)).child(field(&self.address,cx)))
                    .child(col().gap_2().child(text("Authentication",12.,SECONDARY)).child(row().gap_2().child(self.button("auth-password","Username & Password",None,!self.api_key,cx,|s,_,_|s.api_key=false)).child(self.button("auth-token","API Key / Token",None,self.api_key,cx,|s,_,_|s.api_key=true))))
                    .when(!self.api_key,|el|el.child(col().gap_2().child(text("Username",12.,SECONDARY)).child(field(&self.username,cx))))
                    .child(col().gap_2().child(text(if self.api_key{"API key"}else{"Password"},12.,SECONDARY)).child(field(&self.password,cx)))
                    .when(self.saved_server.is_some(), |el| el.child(self.button("retry-saved", "Retry saved sign-in", Some("refresh"), false, cx, |s, _, cx| s.retry_saved_server(cx))))
                    .child(row().justify_between().child(self.button("test-connection",if self.busy{"Connecting…"}else{"Test connection"},Some("server"),false,cx,|s,_,cx|s.connect(true,cx))).child(self.button("connect","Connect",Some("forward"),true,cx,|s,_,cx|s.connect(false,cx))))
                    .child(row().gap_2().child(icon("lock",14.,MUTED)).child(text("Sign-in is saved securely for 30 days.",12.,MUTED))))
                .child(row().justify_center().child(self.link("demo","Skip to demo library →",cx,|s,_,cx|s.demo(cx)))))
    }
}

impl Render for Muscx {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.playlist_dialog.is_none()
            && self.context_track.is_none()
            && self.choice_menu.is_none()
            && !self.detail_menu_open
            && !self.menu_prepared
            && let Some(focus) = self.menu_return_focus.take()
        {
            window.focus(&focus);
        }
        let width: f32 = window.viewport_size().width.into();
        let cards_width = (width - 16. - DIVIDER_WIDTH * 2.).max(0.);
        let mut panel_sizes = self.panel_layout.sizes(cards_width, true);
        if self.compact_sidebar {
            panel_sizes.middle += panel_sizes.left - 72.;
            panel_sizes.left = 72.;
        }
        let sidebar_width = panel_sizes.left;
        let content_width = panel_sizes.middle;
        let detail_page = matches!(
            self.page,
            Page::Album(_) | Page::Playlist(_) | Page::Favorites
        );
        let detail_edge = if content_width >= 850. { 232. } else { 176. };
        self.covers.borrow_mut().begin_frame();
        let detail_compact = detail_page && self.detail_scroll.offset().y < -px(detail_edge + 64.);
        let content = match &self.page {
            Page::Home => self.home(content_width, cx),
            Page::Albums => self.albums(content_width, false, cx),
            Page::Playlists => self.playlists_page(cx),
            Page::Songs => self.songs_page(cx),
            Page::Discover => self.albums(content_width, true, cx),
            Page::Album(id) => self.detail(id, false, content_width, cx),
            Page::Playlist(id) => self.detail(id, true, content_width, cx),
            Page::Artists => self.artists(content_width, cx),
            Page::Search => self.search_page(content_width, cx),
            Page::Favorites => self.favorites_page(content_width, cx),
            Page::Playing | Page::Lyrics => self.home(content_width, cx),
            Page::Settings => self.settings(cx),
            Page::Connect => col(),
        };
        col()
            .id("muscx")
            .relative()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .capture_key_down(cx.listener(Self::playback_space_down))
            .capture_key_up(cx.listener(Self::playback_space_up))
            .on_key_down(cx.listener(Self::keyboard))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.keyboard_focus_visible {
                        s.keyboard_focus_visible = false;
                        cx.notify();
                    }
                }),
            )
            .when(self.panel_drag.is_some(), |el| {
                el.cursor(CursorStyle::ResizeColumn)
            })
            .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                if let Some(drag) = s.panel_drag {
                    if event.pressed_button == Some(MouseButton::Left) {
                        s.panel_layout.resize(
                            drag.divider,
                            drag.sizes,
                            f32::from(event.position.x) - drag.start_x,
                        );
                    } else {
                        s.panel_drag = None;
                    }
                    cx.notify();
                } else if s.volume_dragging {
                    if event.pressed_button == Some(MouseButton::Left) {
                        s.volume_at(event.position);
                    } else {
                        s.volume_dragging = false;
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.volume_dragging || s.panel_drag.is_some() {
                        s.volume_dragging = false;
                        s.panel_drag = None;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.volume_dragging || s.panel_drag.is_some() {
                        s.volume_dragging = false;
                        s.panel_drag = None;
                        cx.notify();
                    }
                }),
            )
            .when(self.page == Page::Connect, |el| {
                el.when(cfg!(target_os = "windows"), |el| {
                    el.child(
                        row()
                            .h(px(64.))
                            .flex_shrink_0()
                            .pl_4()
                            .child(heading("Muscx", 18.))
                            .child(titlebar_drag_region("connect-titlebar-drag"))
                            .child(self.window_controls(window)),
                    )
                })
                .child(
                    self.connect_screen(cx)
                        .track_focus(&self.focus)
                        .flex_1()
                        .min_h_0(),
                )
            })
            .when(self.page != Page::Connect, |el| {
                el.child(self.toolbar(width, window, cx))
                    .child(
                        row()
                            // Keep focus handling off the title bar so native caption
                            // events are not consumed by GPUI's automatic focus listener.
                            .id("library-body")
                            .track_focus(&self.focus)
                            .items_start()
                            .flex_1()
                            .min_h_0()
                            .px_2()
                            .child(self.sidebar(sidebar_width, cx))
                            .child(self.panel_divider(Divider::Left, panel_sizes, cx))
                            .child(
                                col()
                                    .relative()
                                    .w(px(content_width))
                                    .flex_shrink_0()
                                    .min_w_0()
                                    .h_full()
                                    .rounded(px(PANEL_RADIUS))
                                    .bg(rgb(PANEL))
                                    .overflow_hidden()
                                    .child(
                                        col()
                                            .id(SharedString::from(self.page.path().to_owned()))
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .map(scroll_axis_only)
                                            .track_scroll(&self.detail_scroll)
                                            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
                                            .when(!detail_page, |el| el.p_6().pb_8())
                                            .when(!self.selected_tracks.is_empty(), |el| {
                                                el.child(self.selection_actions(cx))
                                            })
                                            .child(content),
                                    )
                                    .when(detail_compact, |el| {
                                        el.child(
                                            self.detail_sticky(cx)
                                                .absolute()
                                                .top_0()
                                                .left_0()
                                                .w_full()
                                                .occlude(),
                                        )
                                    })
                                    .child(card_corner_mask()),
                            )
                            .child(self.panel_divider(Divider::Right, panel_sizes, cx))
                            .child(self.player_sidebar(panel_sizes.right, cx)),
                    )
                    .child(self.footer(cx))
            })
            .when(!self.status.is_empty(), |el| {
                let lifetime = std::time::Duration::from_secs(if self.error { 7 } else { 4 });
                el.child(
                    row()
                        .id("update-toast")
                        .absolute()
                        .bottom(px(100.))
                        .left(px((width - 520.) / 2.))
                        .w(px(520.))
                        .px_5()
                        .py_3()
                        .gap_3()
                        .rounded(px(12.))
                        .bg(rgb(0xeeeeee))
                        .shadow_lg()
                        .child(icon(if self.error { "close" } else { "check" }, 18., BG))
                        .child(text(self.status.clone(), 13., BG).flex_1())
                        .child(self.ib("dismiss-status", "close", false, cx, |s, _, _| {
                            s.status.clear()
                        }))
                        .map(|el| {
                            if self.reduced_motion {
                                el.into_any_element()
                            } else {
                                el.with_animation(
                                    ("toast", self.toast_id),
                                    Animation::new(lifetime),
                                    {
                                        let persistent = self.error;
                                        move |el, delta| {
                                            let enter = (delta / 0.06).clamp(0., 1.);
                                            let exit = ((1. - delta) / 0.08).clamp(0., 1.);
                                            let ease = 1. - (1. - enter).powi(3);
                                            el.opacity(if persistent {
                                                1.
                                            } else {
                                                enter.min(exit)
                                            })
                                            .bottom(px(80. + 20. * ease))
                                        }
                                    },
                                )
                                .into_any_element()
                            }
                        }),
                )
            })
            .when(
                self.context_track.is_some() || self.choice_menu.is_some() || self.detail_menu_open,
                |el| el.child(deferred(self.popup(cx)).with_priority(10)),
            )
            .when(self.playlist_dialog.is_some(), |el| {
                el.child(deferred(self.playlist_modal(cx)).with_priority(20))
            })
            .when(self.devices_open, |el| {
                el.child(deferred(self.device_picker(cx)).with_priority(5))
            })
            .when(self.library_menu_open && self.page != Page::Connect, |el| {
                el.child(
                    div()
                        .id("library-menu-backdrop")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|s, _, _, cx| {
                                s.library_menu_open = false;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(self.library_menu(cx)),
                )
            })
    }
}
