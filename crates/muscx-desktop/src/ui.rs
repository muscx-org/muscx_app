use crate::{
    app::{LibraryFilter, Muscx},
    input::TextInput,
    layout::{DIVIDER_WIDTH, Divider, PanelDrag, PanelSizes},
    model::*,
};
use gpui::{prelude::*, *};

const BG: u32 = 0x000000;
const PANEL: u32 = 0x161616;
const ELEV: u32 = 0x222222;
const BORDER: u32 = 0x333333;
const TEXT: u32 = 0xf2f2f2;
const SECONDARY: u32 = 0xbdbdbd;
const MUTED: u32 = 0x929292;
const ACCENT: u32 = 0xeeeeee;
const GREEN: u32 = 0xd0d0d0;
const PINK: u32 = 0xdddddd;
const ORANGE: u32 = 0xbcbcbc;

fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn panel() -> Div {
    col()
        .p_5()
        .gap_4()
        .rounded(px(16.))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
}
fn text(value: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .whitespace_normal()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(value.into())
}
fn caption(value: impl Into<SharedString>, color: u32) -> Div {
    text(value, 12., color).font_family("Nunito")
}
fn heading(value: impl Into<SharedString>, size: f32) -> Div {
    text(value, size, TEXT)
        .font_family("Nunito")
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
            let radius = 16.;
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

impl Muscx {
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
            .group("volume-slider")
            .relative()
            .w(px(80.))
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
        row()
            .id(id)
            .gap_2()
            .px_3()
            .h(px(36.))
            .flex_shrink_0()
            .rounded_full()
            .border_1()
            .border_color(rgb(if primary { ACCENT } else { BORDER }))
            .bg(rgb(if primary { ACCENT } else { ELEV }))
            .text_size(px(12.))
            .text_color(rgb(if primary { 0x161616 } else { TEXT }))
            .cursor_pointer()
            .hover(|s| {
                s.border_color(rgb(ACCENT))
                    .bg(rgb(if primary { 0xffffff } else { 0x2c2c2c }))
            })
            .when_some(glyph, |el, g| {
                el.child(icon(g, 16., if primary { 0x161616 } else { ACCENT }))
            })
            .when(!label.is_empty(), |el| el.child(label.to_owned()))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus);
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
        row()
            .id(id)
            .justify_center()
            .size(px(30.))
            .rounded(px(12.))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(ELEV)))
            .child(icon(glyph, 18., if active { ACCENT } else { SECONDARY }))
            .on_click(cx.listener(move |this, _, w, cx| {
                w.focus(&this.focus);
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
        text(label.to_owned(), 12., ACCENT)
            .id(id)
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(TEXT)))
            .on_click(cx.listener(move |this, _, w, cx| {
                w.focus(&this.focus);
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
                    .min_w_0()
                    .max_w_full()
                    .flex_shrink_0()
                    .child(
                        text(credit.name.clone(), size, color)
                            .id(("artist-credit", index))
                            .min_w_0()
                            .max_w_full()
                            .truncate()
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
                    .min_w_0()
                    .max_w_full()
                    .truncate()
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
        self.artwork_with_radius(art, title, edge, if edge < 80. { 4. } else { 12. })
    }
    fn artwork_with_radius(&self, art: &str, title: &str, edge: f32, radius: f32) -> AnyElement {
        let fallback = col()
            .size(px(edge))
            .flex_shrink_0()
            .justify_between()
            .p(px((edge / 10.).clamp(4., 16.)))
            .bg(rgb(0x282828))
            .rounded(px(radius))
            .border_1()
            .border_color(rgb(BORDER))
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
        let source = if self.server.is_none() {
            Some(ImageSource::from(format!("art/{art}")))
        } else {
            self.covers.get(art).map(|i| ImageSource::from(i.clone()))
        };
        if let Some(source) = source {
            img(source)
                .size(px(edge))
                .flex_shrink_0()
                .object_fit(ObjectFit::Cover)
                .rounded(px(radius))
                .border_1()
                .border_color(rgb(BORDER))
                .into_any_element()
        } else {
            let requests = self.artwork_requests.clone();
            let id = art.to_owned();
            div()
                .relative()
                .size(px(edge))
                .flex_shrink_0()
                .child(fallback)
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
        }
    }
    fn track_artwork(&self, track: &Track, edge: f32) -> AnyElement {
        self.artwork(self.library.track_cover(track), &track.album, edge)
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
        let show_playlists =
            self.library_filter.is_none() || self.library_filter == Some(LibraryFilter::Playlists);
        let show_albums =
            self.library_filter.is_none() || self.library_filter == Some(LibraryFilter::Albums);
        col()
            .w(px(width))
            .min_w_0()
            .h_full()
            .flex_shrink_0()
            .rounded(px(16.))
            .bg(rgb(PANEL))
            .p_4()
            .gap_4()
            .child(
                row()
                    .justify_between()
                    .child(heading("Your Library", 17.))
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
                col()
                    .id((
                        "library-sidebar-scroll",
                        self.library_filter.map_or(0, |filter| filter as usize + 1),
                    ))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap_2()
                    .when(show_playlists, |el| {
                        el.child(
                            row()
                                .id("library-favorites")
                                .p_2()
                                .gap_3()
                                .rounded(px(12.))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(ELEV)))
                                .child(
                                    row()
                                        .size(px(44.))
                                        .flex_shrink_0()
                                        .rounded(px(10.))
                                        .justify_center()
                                        .bg(rgb(ACCENT))
                                        .child(icon("heart", 20., 0x161616)),
                                )
                                .child(
                                    col()
                                        .min_w_0()
                                        .gap_1()
                                        .child(
                                            text("Favourite Songs", 14., TEXT)
                                                .font_weight(FontWeight::SEMIBOLD),
                                        )
                                        .child(text(
                                            format!(
                                                "{}{} {}",
                                                if self.library_filter.is_none() {
                                                    "Playlist · "
                                                } else {
                                                    ""
                                                },
                                                self.favorites.len(),
                                                if self.favorites.len() == 1 {
                                                    "song"
                                                } else {
                                                    "songs"
                                                }
                                            ),
                                            12.,
                                            SECONDARY,
                                        )),
                                )
                                .on_click(cx.listener(|s, _, w, cx| {
                                    w.focus(&s.focus);
                                    s.navigate(Page::Favorites, cx);
                                })),
                        )
                    })
                    .children(
                        self.library
                            .playlists
                            .iter()
                            .filter(|_| show_playlists)
                            .enumerate()
                            .map(|(i, p)| {
                                let id = p.id.clone();
                                row()
                                    .id(("library-playlist", i))
                                    .p_2()
                                    .gap_3()
                                    .rounded(px(12.))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(ELEV)))
                                    .child(self.playlist_artwork(p, 44.))
                                    .child(
                                        col()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(text(p.name.clone(), 14., ACCENT).truncate())
                                            .child(text(
                                                format!(
                                                    "{} songs · {}",
                                                    p.song_count,
                                                    duration(p.duration)
                                                ),
                                                12.,
                                                SECONDARY,
                                            )),
                                    )
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        w.focus(&s.focus);
                                        s.navigate(Page::Playlist(id.clone()), cx);
                                    }))
                            }),
                    )
                    .children(
                        self.library
                            .albums
                            .iter()
                            .filter(|_| show_albums)
                            .take(if self.library_filter.is_some() {
                                usize::MAX
                            } else {
                                10
                            })
                            .enumerate()
                            .map(|(i, a)| {
                                let id = a.id.clone();
                                row()
                                    .id(("library-album", i))
                                    .p_2()
                                    .gap_3()
                                    .rounded(px(12.))
                                    .cursor_pointer()
                                    .bg(rgb(if self.page == Page::Album(a.id.clone()) {
                                        ELEV
                                    } else {
                                        PANEL
                                    }))
                                    .hover(|s| s.bg(rgb(ELEV)))
                                    .child(self.artwork(&a.cover_art, &a.name, 44.))
                                    .child(
                                        col()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(text(a.name.clone(), 14., TEXT).truncate())
                                            .child(
                                                row()
                                                    .gap_1()
                                                    .min_w_0()
                                                    .when(self.library_filter.is_none(), |el| {
                                                        el.child(
                                                            caption("Album ·", SECONDARY)
                                                                .flex_shrink_0(),
                                                        )
                                                    })
                                                    .child(
                                                        self.artist_links(
                                                            ("sidebar-album-artists", i),
                                                            self.library.album_artist_credits(a),
                                                            12.,
                                                            SECONDARY,
                                                            cx,
                                                        )
                                                        .flex_1(),
                                                    ),
                                            ),
                                    )
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        w.focus(&s.focus);
                                        s.navigate(Page::Album(id.clone()), cx);
                                    }))
                            }),
                    )
                    .children(
                        self.library
                            .artists
                            .iter()
                            .filter(|_| self.library_filter == Some(LibraryFilter::Artists))
                            .enumerate()
                            .map(|(i, artist)| {
                                let name = artist.name.clone();
                                let artist_credit = ArtistCredit {
                                    id: artist.id.clone(),
                                    name: name.clone(),
                                };
                                row()
                                    .id(("library-artist", i))
                                    .p_2()
                                    .gap_3()
                                    .rounded(px(12.))
                                    .cursor_pointer()
                                    .bg(rgb(
                                        if self.page == Page::Artists
                                            && (if self.selected_artist_id.is_empty() {
                                                self.selected_artist == name
                                            } else {
                                                self.selected_artist_id == artist.id
                                            })
                                        {
                                            ELEV
                                        } else {
                                            PANEL
                                        },
                                    ))
                                    .hover(|s| s.bg(rgb(ELEV)))
                                    .child(
                                        div().rounded_full().overflow_hidden().child(self.artwork(
                                            &artist.cover_art,
                                            &artist.name,
                                            44.,
                                        )),
                                    )
                                    .child(
                                        col()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(text(artist.name.clone(), 14., TEXT).truncate())
                                            .child(text(
                                                format!("{} albums", artist.album_count),
                                                12.,
                                                SECONDARY,
                                            )),
                                    )
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        w.focus(&s.focus);
                                        s.open_artist_credit(artist_credit.clone(), cx);
                                    }))
                            }),
                    )
                    .when(
                        self.library_filter == Some(LibraryFilter::Artists)
                            && self.library.artists.is_empty()
                            || self.library_filter == Some(LibraryFilter::Albums)
                                && self.library.albums.is_empty(),
                        |el| el.child(text("No items in this category yet.", 13., SECONDARY).p_2()),
                    ),
            )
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
                        "more",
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
                            .bg(rgb(PANEL))
                            .rounded_full()
                            .child(icon("search", 21., SECONDARY))
                            .child(div().flex_1().min_w_0().child(self.search.clone()))
                            .child(badge("/", SECONDARY)),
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
                            .border_1()
                            .border_color(rgb(if self.library_menu_open {
                                ACCENT
                            } else {
                                PANEL
                            }))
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
                                .truncate(),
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
                col()
                    .gap_1()
                    .child(caption("Server", MUTED))
                    .child(text(server.to_owned(), 14., TEXT).truncate()),
            )
            .child(
                col()
                    .gap_1()
                    .child(caption("User", MUTED))
                    .child(text(user.to_owned(), 14., TEXT).truncate()),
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
            .gap_2()
            .cursor_pointer()
            .rounded(px(12.))
            .hover(|s| s.bg(rgb(PANEL)))
            .child(
                div()
                    .relative()
                    .child(self.artwork(&album.cover_art, &album.name, edge))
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate(),
            )
            .child(
                row()
                    .gap_1()
                    .min_w_0()
                    .child(
                        self.artist_links(
                            ("album-card-artists", index),
                            self.library.album_artist_credits(album),
                            12.,
                            SECONDARY,
                            cx,
                        )
                        .flex_1(),
                    )
                    .when(album.year > 0, |el| {
                        el.child(caption(format!("· {}", album.year), SECONDARY).flex_shrink_0())
                    }),
            )
            .on_click(cx.listener(move |s, _, _, cx| s.navigate(Page::Album(id.clone()), cx)))
    }
    fn album_grid(&self, albums: &[Album], columns: usize, edge: f32, cx: &Context<Self>) -> Div {
        col()
            .gap_5()
            .children(albums.chunks(columns.max(1)).enumerate().map(|(r, chunk)| {
                row().items_start().gap_4().children(
                    chunk
                        .iter()
                        .enumerate()
                        .map(|(c, a)| self.album_card(a, edge, cx, r * columns + c)),
                )
            }))
    }
    fn home_pill(
        &self,
        id: &'static str,
        label: &str,
        active: bool,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let background = if active { TEXT } else { 0x303030 };
        row()
            .id(id)
            .gap_2()
            .px_3()
            .flex_shrink_0()
            .rounded_full()
            .border_1()
            .cursor_pointer()
            .h(px(32.))
            .bg(rgb(background))
            .border_color(rgb(background))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(if active { BG } else { TEXT }))
            .hover(move |s| {
                let color = if active { 0xffffff } else { 0x3d3d3d };
                s.bg(rgb(color)).border_color(rgb(color))
            })
            .child(label.to_owned())
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus);
                action(this, window, cx);
                cx.notify();
            }))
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
            .children(albums.iter().take(12).enumerate().map(|(i, album)| {
                let album_id = album.id.clone();
                col()
                    .id(("home-shelf-album", i))
                    .w(px(188.))
                    .flex_shrink_0()
                    .p_2()
                    .gap_2()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(ELEV)))
                    .child(self.artwork(&album.cover_art, &album.name, 172.))
                    .child(
                        text(album.name.clone(), 14., TEXT)
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_clamp(2),
                    )
                    .child(
                        self.artist_links(
                            ("shelf-artists", i),
                            self.library.album_artist_credits(album),
                            13.,
                            SECONDARY,
                            cx,
                        )
                        .max_h(px(39.)),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        w.focus(&s.focus);
                        s.navigate(Page::Album(album_id.clone()), cx);
                    }))
            }))
    }
    fn home(&self, width: f32, cx: &Context<Self>) -> Div {
        let albums = &self.library.albums;
        let mut picks: Vec<_> = albums.iter().collect();
        if !picks.is_empty() {
            let offset = (1 + self.reroll) % picks.len();
            picks.rotate_left(offset);
        }
        let recents: Vec<_> = albums.iter().take(12).collect();
        let quick: Vec<_> = albums.iter().take(4).collect();
        let columns = if width >= 720. { 4 } else { 2 };
        col()
            .min_w_0()
            .gap_8()
            .child(
                col()
                    .gap_4()
                    .child(
                        row()
                            .gap_2()
                            .flex_wrap()
                            .child(self.home_pill("home-all", "All", true, cx, |s, _, cx| {
                                s.navigate(Page::Home, cx)
                            }))
                            .child(self.home_pill(
                                "home-albums",
                                "Albums",
                                false,
                                cx,
                                |s, _, cx| s.navigate(Page::Albums, cx),
                            ))
                            .child(self.home_pill(
                                "home-playlists",
                                "Playlists",
                                false,
                                cx,
                                |s, _, cx| {
                                    if let Some(p) = s.library.playlists.first() {
                                        s.navigate(Page::Playlist(p.id.clone()), cx);
                                    }
                                },
                            ))
                            .child(self.home_pill(
                                "home-favorites",
                                "Favourites",
                                false,
                                cx,
                                |s, _, cx| s.navigate(Page::Favorites, cx),
                            )),
                    )
                    .child(
                        col()
                            .gap_2()
                            .children(quick.chunks(columns).enumerate().map(|(r, chunk)| {
                                row().gap_2().children(chunk.iter().enumerate().map(
                                    |(c, album)| {
                                        let id = album.id.clone();
                                        row()
                                            .id(("quick-album", r * columns + c))
                                            .flex_1()
                                            .min_w_0()
                                            .h(px(48.))
                                            .gap_2()
                                            .pr_2()
                                            .rounded(px(4.))
                                            .overflow_hidden()
                                            .bg(rgb(0x303030))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgb(0x3d3d3d)))
                                            .child(self.artwork(&album.cover_art, &album.name, 48.))
                                            .child(
                                                text(album.name.clone(), 13., TEXT)
                                                    .font_weight(FontWeight::BOLD)
                                                    .min_w_0()
                                                    .truncate(),
                                            )
                                            .on_click(cx.listener(move |s, _, w, cx| {
                                                w.focus(&s.focus);
                                                s.navigate(Page::Album(id.clone()), cx);
                                            }))
                                    },
                                ))
                            })),
                    ),
            )
            .child(
                col()
                    .gap_4()
                    .child(
                        row()
                            .justify_between()
                            .child(heading("Picked for you", 22.))
                            .child(
                                self.link("home-refresh", "Refresh", cx, |s, _, _| s.reroll += 1),
                            ),
                    )
                    .child(self.home_shelf("home-picks-scroll", &picks, cx)),
            )
            .child(
                col()
                    .gap_4()
                    .child(
                        col()
                            .gap_1()
                            .child(text("The latest from your collection", 12., SECONDARY))
                            .child(
                                row()
                                    .justify_between()
                                    .child(heading("Recents", 22.))
                                    .child(self.link(
                                        "home-recents",
                                        "Show all",
                                        cx,
                                        |s, _, cx| s.navigate(Page::Albums, cx),
                                    )),
                            ),
                    )
                    .child(self.home_shelf("home-recents-scroll", &recents, cx)),
            )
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
                                |s, _, _| s.sort = (s.sort + 1) % 4,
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
                            if let Some(p) = s.library.playlists.first() {
                                s.navigate(Page::Playlist(p.id.clone()), cx);
                            }
                        },
                    ))
                    .child(
                        self.button("library-songs", "Songs", None, false, cx, |s, _, cx| {
                            s.search.update(cx, |input, cx| input.set("", cx));
                            s.navigate(Page::Search, cx);
                        }),
                    ),
            )
            .child(
                row()
                    .gap_3()
                    .child(div().w(px(300.)).child(field(&self.filter, cx)))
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
        col()
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(BORDER))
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
            .children(tracks.iter().enumerate().map(|(i, t)| {
                let current = self.queue.now().is_some_and(|n| n.id == t.id);
                let rows = tracks.to_vec();
                let favorite_id = t.id.clone();
                let queue_track = t.clone();
                let menu_track = t.clone();
                row()
                    .id(("track", i))
                    .h(px(if self.compact { 44. } else { 56. }))
                    .px_3()
                    .gap_3()
                    .bg(rgb(if current { 0x282828 } else { PANEL }))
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
                                text(t.title.clone(), 13., if current { ACCENT } else { TEXT })
                                    .truncate(),
                            )
                            .when(current, |el| {
                                el.child(caption(
                                    if self.playing { "PLAYING" } else { "IN QUEUE" },
                                    ACCENT,
                                ))
                            }),
                    )
                    .when(show_album, |el| {
                        el.child(
                            self.artist_links(
                                ("table-artists", i),
                                self.library.track_artist_credits(t),
                                12.,
                                SECONDARY,
                                cx,
                            )
                            .w(px(130.)),
                        )
                        .child(text(t.album.clone(), 12., MUTED).w(px(160.)).truncate())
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
                            .child(self.ib(
                                ("star", i),
                                "heart",
                                self.favorites.contains(&t.id),
                                cx,
                                move |s, _, cx| {
                                    s.favorite(favorite_id.clone());
                                    cx.stop_propagation();
                                },
                            ))
                            .child(self.ib(
                                ("track-menu", i),
                                if show_album { "plus" } else { "more" },
                                false,
                                cx,
                                move |s, _, cx| {
                                    if show_album {
                                        s.queue.tracks.push(queue_track.clone());
                                        s.message("Track added to queue", false);
                                    } else {
                                        s.context_track = Some(menu_track.clone());
                                    }
                                    cx.stop_propagation();
                                },
                            )),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        w.focus(&s.focus);
                        s.play_tracks(rows.clone(), i);
                        cx.notify();
                    }))
            }))
    }
    fn detail_action(
        &self,
        id: &'static str,
        glyph: &str,
        active: bool,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        row()
            .id(id)
            .size(px(40.))
            .flex_shrink_0()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(ELEV)))
            .child(icon(glyph, 28., if active { ACCENT } else { SECONDARY }))
            .on_click(cx.listener(move |s, _, window, cx| {
                window.focus(&s.focus);
                action(s, window, cx);
                cx.notify();
            }))
    }
    fn collection_play_button(
        &self,
        id: &'static str,
        tracks: Vec<Track>,
        edge: f32,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let active = self.playing
            && !tracks.is_empty()
            && self
                .queue
                .tracks
                .iter()
                .map(|track| &track.id)
                .eq(tracks.iter().map(|track| &track.id));
        row()
            .id(id)
            .size(px(edge))
            .flex_shrink_0()
            .rounded_full()
            .justify_center()
            .bg(rgb(ACCENT))
            .cursor_pointer()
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
            .child(heading(title, 22.).truncate().min_w_0())
    }
    fn detail_track_table(
        &self,
        tracks: &[Track],
        playlist: bool,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        let show_album = playlist && width >= 700.;
        let album_width = ((width - 48.) * 0.24).clamp(120., 230.);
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
                    .child(div().w(px(64.)).flex_shrink_0()),
            )
            .children(tracks.iter().enumerate().map(|(index, track)| {
                let current = self.queue.now().is_some_and(|now| now.id == track.id);
                let rows = tracks.to_vec();
                let favorite = track.id.clone();
                let menu = track.clone();
                let album_id = track.album_id.clone();
                let item = row()
                    .id(("detail-track", index))
                    .h(px(64.))
                    .px_3()
                    .gap_3()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(ELEV)))
                    .child(
                        div()
                            .w(px(24.))
                            .flex_shrink_0()
                            .child(if current && self.playing {
                                icon("eq", 18., ACCENT).into_any_element()
                            } else {
                                caption(
                                    (index + 1).to_string(),
                                    if current { ACCENT } else { SECONDARY },
                                )
                                .into_any_element()
                            }),
                    )
                    .child(
                        row()
                            .flex_1()
                            .min_w_0()
                            .gap_3()
                            .when(playlist, |el| el.child(self.track_artwork(track, 40.)))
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
                                        .truncate(),
                                    )
                                    .child(self.artist_links(
                                        ("detail-track-artists", index),
                                        self.library.track_artist_credits(track),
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
                                .truncate()
                                .when(!album_id.is_empty(), |el| {
                                    el.hover(|s| s.text_color(rgb(TEXT))).on_click(cx.listener(
                                        move |s, _, _, cx| {
                                            cx.stop_propagation();
                                            s.navigate(Page::Album(album_id.clone()), cx);
                                        },
                                    ))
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
                            .w(px(64.))
                            .flex_shrink_0()
                            .child(self.ib(
                                ("detail-star", index),
                                "heart",
                                self.favorites.contains(&track.id),
                                cx,
                                move |s, _, cx| {
                                    cx.stop_propagation();
                                    s.favorite(favorite.clone());
                                },
                            ))
                            .child(self.ib(
                                ("detail-menu", index),
                                "more",
                                false,
                                cx,
                                move |s, _, cx| {
                                    cx.stop_propagation();
                                    s.context_track = Some(menu.clone());
                                    s.context_track_row = Some(index);
                                },
                            )),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        w.focus(&s.focus);
                        s.play_tracks(rows.clone(), index);
                        cx.notify();
                    }));
                col().child(item).when(
                    self.context_track_row == Some(index)
                        && self
                            .context_track
                            .as_ref()
                            .is_some_and(|menu| menu.id == track.id),
                    |el| el.child(self.track_menu(track.clone(), cx)),
                )
            }))
    }
    fn featured_artist_shelf(&self, tracks: &[Track], cx: &Context<Self>) -> Div {
        let artists = self.library.featured_artists(tracks);
        col().gap_3().child(heading("Featured artists", 22.)).child(
            row()
                .id("featured-artists-scroll")
                .min_w_0()
                .w_full()
                .overflow_x_scroll()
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
                                .truncate(),
                        )
                        .child(caption("Artist", SECONDARY))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.open_artist_credit(artist_credit.clone(), cx)
                        }))
                })),
        )
    }
    fn playlist_shelf(&self, exclude: &str, cx: &Context<Self>) -> Div {
        col().gap_3().child(heading("More playlists", 22.)).child(
            row()
                .id("related-playlists-scroll")
                .min_w_0()
                .w_full()
                .overflow_x_scroll()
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
            return col().child(caption("Loading album from your server…", ACCENT).p_6());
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
        let more_queued = tracks.clone();
        let collection_key = format!("{}:{id}", if playlist { "playlist" } else { "album" });
        let saved = self.saved_collections.contains(&collection_key);
        let artist_more = artist.clone();
        let share_artist = artist.clone();
        let share_album = title.clone();
        let share_album_artist = artist.clone();
        let header_credits = self
            .library
            .albums
            .iter()
            .find(|album| album.id == id)
            .map(|album| self.library.album_artist_credits(album))
            .unwrap_or_default();
        let gradient_art = self.page_art();
        let mut filtered = tracks.clone();
        let query = self.detail_filter.read(cx).content.to_lowercase();
        filtered.retain(|track| {
            format!("{} {} {}", track.title, track.artist, track.album)
                .to_lowercase()
                .contains(&query)
        });
        match self.detail_sort {
            1 => filtered.sort_by_cached_key(|track| track.title.to_lowercase()),
            2 => filtered.sort_by_cached_key(|track| track.artist.to_lowercase()),
            3 => filtered.sort_by_key(|track| track.duration),
            _ => {}
        }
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
                    .child(heading(title, font_size).line_height(relative(1.1)).line_clamp(3))
                    .when(!description.is_empty(), |el| el.child(text(description, 13., SECONDARY).line_clamp(3)))
                    .child(row().gap_2().flex_wrap()
                        .child(if playlist { text(artist.clone(), 12., TEXT).font_weight(FontWeight::SEMIBOLD).into_any_element() }
                            else { self.artist_links("detail-artist", header_credits, 12., TEXT, cx).into_any_element() })
                        .child(caption(format!("{}{} songs · {}", if year > 0 { format!(" · {year} · ") } else { " · ".into() },
                            if tracks.is_empty() { count as usize } else { tracks.len() },
                            duration(if tracks.is_empty() { total } else { tracks.iter().map(|track| track.duration).sum() })), SECONDARY)))))
            .child(col().relative().p_6().pt_5().gap_6().bg(rgb(PANEL))
                .child(div().absolute().top_0().left_0().w_full().h(px(180.)).bg(self.cover_gradient(&gradient_art)))
                .child(row().gap_4().flex_wrap()
                    .child(self.collection_play_button("play-detail", play, 56., cx))
                    .child(self.detail_action("detail-shuffle", "shuffle", self.shuffle, cx, |s, _, _| s.shuffle = !s.shuffle).size(px(40.)))
                    .child(self.detail_action("detail-save", if saved { "circle-check" } else { "circle-plus" }, saved, cx, move |s, _, _| {
                        if !s.saved_collections.remove(&collection_key) { s.saved_collections.insert(collection_key.clone()); }
                    }).size(px(40.)))
                    .child(self.detail_action("detail-enqueue", "queue", false, cx, move |s, _, _| {
                        if !queued.is_empty() { s.queue.tracks.extend(queued.clone()); s.message("Added to queue", false); }
                    }).size(px(40.)))
                    .child(self.detail_action("detail-more", "more", self.detail_menu_open, cx, |s, _, _| s.detail_menu_open = !s.detail_menu_open).size(px(40.)))
                    .child(div().flex_1())
                    .when(self.detail_search_open, |el| el.child(field(&self.detail_filter, cx).w(px(160.))))
                    .child(self.ib("detail-find", "search", self.detail_search_open, cx, |s, w, cx| {
                        s.detail_search_open = !s.detail_search_open;
                        if s.detail_search_open { w.focus(&s.detail_filter.focus_handle(cx)); }
                        else { s.detail_filter.update(cx, |input, cx| input.set("", cx)); }
                    }))
                    .child(self.button("detail-sort", ["Custom order", "Title", "Artist", "Duration"][self.detail_sort as usize], Some("list"), false, cx,
                        |s, _, _| s.detail_sort = (s.detail_sort + 1) % 4)))
                .when(self.detail_menu_open, |el| el.child(panel().max_w(px(360.)).gap_3()
                    .child(self.link("detail-menu-queue", "Add all to queue", cx, move |s, _, _| {
                        s.queue.tracks.extend(more_queued.clone()); s.detail_menu_open = false; s.message("Added to queue", false);
                    }))
                    .when(!playlist, |el| el.child(self.link("detail-menu-artist", "Go to artist", cx, move |s, _, cx| s.open_artist(artist_more.clone(), cx))))
                    .when(!playlist, |el| el
                        .child(self.link("share-album", "Share album", cx, move |s, _, cx| s.share(&share_album_artist, Some(&share_album), cx)))
                        .child(self.link("share-album-artist", "Share artist", cx, move |s, _, cx| s.share(&share_artist, None, cx))))
                    .child(caption("Saved collections are kept for this session.", SECONDARY))))
                .when(self.busy && tracks.is_empty(), |el| el.child(caption("Loading tracks from your server…", ACCENT)))
                .when(!tracks.is_empty(), |el| el.child(self.detail_track_table(&filtered, playlist, width, cx)))
                .when(!tracks.is_empty() && filtered.is_empty(), |el| el.child(caption("No songs match your search.", SECONDARY)))
                .when(playlist && !tracks.is_empty(), |el| el.child(self.featured_artist_shelf(&tracks, cx)))
                .when(playlist && !album_refs.is_empty(), |el| el.child(col().gap_3().child(heading("Albums in this playlist", 22.))
                    .child(self.home_shelf("playlist-albums-scroll", &album_refs, cx))))
                .when(!playlist, |el| el.child(col().gap_3()
                    .child(heading(format!("More by {artist}"), 22.))
                    .when(!more_by.is_empty(), |el| el.child(self.home_shelf("more-by-artist-scroll", &more_by, cx)))
                    .when(more_by.is_empty(), |el| el.child(text("No other releases by this artist are available in your library.", 13., SECONDARY)))))
                .when(!playlist && !more_albums.is_empty(), |el| el.child(col().gap_3().child(heading("More albums", 22.))
                    .child(self.home_shelf("more-albums-scroll", &more_albums, cx))))
                .when(self.library.playlists.iter().any(|p| !playlist || p.id != id), |el| el.child(self.playlist_shelf(if playlist { id } else { "" }, cx))))
    }
    fn track_menu(&self, track: Track, cx: &Context<Self>) -> Div {
        let next = track.clone();
        let add = track.clone();
        let star = track.id.clone();
        let album = track.album_id.clone();
        let share_artist = track.artist.clone();
        let share_album_artist = track.artist.clone();
        let share_album = track.album.clone();
        panel()
            .max_w(px(440.))
            .child(
                row()
                    .justify_between()
                    .child(text(track.title, 14., TEXT))
                    .child(self.ib("close-track-menu", "close", false, cx, |s, _, _| {
                        s.context_track = None
                    })),
            )
            .child(
                row()
                    .gap_2()
                    .child(self.button(
                        "menu-next",
                        "Play next",
                        Some("next"),
                        false,
                        cx,
                        move |s, _, _| {
                            let i = s
                                .queue
                                .current
                                .map(|i| i + 1)
                                .unwrap_or(0)
                                .min(s.queue.tracks.len());
                            s.queue.tracks.insert(i, next.clone());
                            s.context_track = None;
                        },
                    ))
                    .child(self.button(
                        "menu-queue",
                        "Queue",
                        Some("plus"),
                        false,
                        cx,
                        move |s, _, _| {
                            s.queue.tracks.push(add.clone());
                            s.context_track = None;
                        },
                    ))
                    .child(self.button(
                        "menu-star",
                        "Favorite",
                        Some("heart"),
                        false,
                        cx,
                        move |s, _, _| {
                            s.favorite(star.clone());
                            s.context_track = None;
                        },
                    )),
            )
            .child(
                self.link("menu-album", "Go to album →", cx, move |s, _, cx| {
                    s.navigate(Page::Album(album.clone()), cx)
                }),
            )
            .child(
                self.link("track-share-album", "Share album", cx, move |s, _, cx| {
                    s.share(&share_album_artist, Some(&share_album), cx)
                }),
            )
            .child(
                self.link("track-share-artist", "Share artist", cx, move |s, _, cx| {
                    s.share(&share_artist, None, cx)
                }),
            )
    }

    fn artists(&self, width: f32, cx: &Context<Self>) -> Div {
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
        let play = tracks.clone();
        let shuffle_tracks = tracks.clone();
        let artist_columns = (((width - 48. - 204.) / 160.).floor() as usize).clamp(1, 3);
        let artist_edge = ((width - 48. - 204. - 16. * (artist_columns - 1) as f32)
            / artist_columns as f32)
            .clamp(96., 210.);
        let share_artist = self.selected_artist.clone();
        let artist_art = releases.first().map(|a| a.cover_art.as_str()).unwrap_or("");
        row()
            .items_start()
            .gap_6()
            .child(
                col()
                    .w(px(180.))
                    .when(width < 760., |el| el.hidden())
                    .flex_shrink_0()
                    .gap_3()
                    .child(
                        row()
                            .justify_between()
                            .child(heading("Artists", 24.))
                            .child(caption(self.library.artists.len().to_string(), PINK)),
                    )
                    .child(rule())
                    .children(self.library.artists.iter().map(|a| {
                        let name = a.name.clone();
                        let artist_credit = ArtistCredit {
                            id: a.id.clone(),
                            name: name.clone(),
                        };
                        let selected = if self.selected_artist_id.is_empty() {
                            name == self.selected_artist
                        } else {
                            a.id == self.selected_artist_id
                        };
                        col()
                            .id(SharedString::from(format!("artist-{}", a.id)))
                            .px_3()
                            .py_3()
                            .gap_1()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(rgb(if selected { 0x777777 } else { BG }))
                            .bg(rgb(if selected { 0x282828 } else { BG }))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(ELEV)))
                            .child(text(
                                a.name.clone(),
                                14.,
                                if selected { PINK } else { TEXT },
                            ))
                            .child(caption(format!("{} albums", a.album_count), MUTED))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.open_artist_credit(artist_credit.clone(), cx);
                            }))
                    })),
            )
            .child(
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
                                        self.artwork("", &self.selected_artist, 100.)
                                    },
                                )
                                .child(
                                    col()
                                        .gap_2()
                                        .child(caption("ARTIST · YOUR COLLECTION", PINK))
                                        .child(heading(self.selected_artist.clone(), 30.))
                                        .child(text(
                                            format!(
                                                "{} albums · {} loaded tracks",
                                                releases.len(),
                                                tracks.len()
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
                                "Play loaded tracks",
                                Some("play"),
                                true,
                                cx,
                                move |s, _, _| {
                                    if !play.is_empty() {
                                        s.play_tracks(play.clone(), 0);
                                    } else {
                                        s.message("Open an album to load its tracks first.", false);
                                    }
                                },
                            ))
                            .child(self.button(
                                "shuffle-artist",
                                "Shuffle artist",
                                Some("shuffle"),
                                false,
                                cx,
                                move |s, _, _| {
                                    if !shuffle_tracks.is_empty() {
                                        s.shuffle = true;
                                        s.play_tracks(shuffle_tracks.clone(), 0);
                                    }
                                },
                            )),
                    )
                    .child(
                        self.link("share-artist", "Share artist", cx, move |s, _, cx| {
                            s.share(&share_artist, None, cx)
                        }),
                    )
                    .child(heading("Albums in library", 18.))
                    .child(self.album_grid(&releases, artist_columns, artist_edge, cx))
                    .when(!tracks.is_empty(), |el| {
                        el.child(heading("Popular tracks", 18.))
                            .child(self.table(&tracks, false, cx))
                    }),
            )
    }
    fn search_page(&self, favorites: bool, width: f32, cx: &Context<Self>) -> Div {
        if favorites {
            return self.favorites_page(width, cx);
        }
        let query = self.search.read(cx).content.to_string();
        let local = self.library.search_categories(&query);
        let mut results = if self.server.is_none() {
            local.clone()
        } else if self.search_results_query == query {
            self.search_results.clone()
        } else {
            SearchResults::default()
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
            .when(searching, |el| {
                el.child(caption("Searching your server…", SECONDARY))
            })
            .when(results.is_empty() && !searching, |el| {
                el.child(self.empty(
                    if query.trim().is_empty() {
                        "Find your next favourite"
                    } else {
                        "No search results"
                    },
                    "Search for songs, albums, artists, or playlists.",
                    "search",
                ))
            })
            .when_some(self.context_track.clone(), |el, track| {
                el.child(self.track_menu(track, cx))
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
                            SearchCategory::Songs => results
                                .tracks
                                .iter()
                                .enumerate()
                                .map(|(index, track)| {
                                    let play = songs.clone();
                                    let menu = track.clone();
                                    col()
                                        .id(("search-song", index))
                                        .w(px(edge + 16.))
                                        .flex_shrink_0()
                                        .min_w_0()
                                        .p_2()
                                        .gap_2()
                                        .rounded(px(8.))
                                        .cursor_pointer()
                                        .hover(|style| style.bg(rgb(ELEV)))
                                        .child(self.track_artwork(track, edge))
                                        .child(
                                            row()
                                                .gap_1()
                                                .child(
                                                    text(track.title.clone(), 14., TEXT)
                                                        .flex_1()
                                                        .min_w_0()
                                                        .truncate(),
                                                )
                                                .child(self.ib(
                                                    ("search-song-menu", index),
                                                    "more",
                                                    false,
                                                    cx,
                                                    move |s, _, cx| {
                                                        s.context_track = Some(menu.clone());
                                                        cx.stop_propagation();
                                                    },
                                                )),
                                        )
                                        .child(self.artist_links(
                                            ("search-song-artists", index),
                                            self.library.track_artist_credits(track),
                                            12.,
                                            SECONDARY,
                                            cx,
                                        ))
                                        .on_click(cx.listener(move |s, _, window, cx| {
                                            window.focus(&s.focus);
                                            s.play_tracks((*play).clone(), index);
                                            cx.notify();
                                        }))
                                        .into_any_element()
                                })
                                .collect(),
                            SearchCategory::Albums => results
                                .albums
                                .iter()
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
                                        .child(text(artist.name.clone(), 14., TEXT).truncate())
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
                                        .child(text(playlist.name.clone(), 14., TEXT).truncate())
                                        .child(
                                            caption(
                                                if playlist.owner.is_empty() {
                                                    "Playlist".into()
                                                } else {
                                                    format!("Playlist · {}", playlist.owner)
                                                },
                                                SECONDARY,
                                            )
                                            .truncate(),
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
                                    .child(heading(format!("{label} · {count}"), 22.))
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
                                    .when(all, |el| el.overflow_x_scroll())
                                    .when(!all, |el| el.flex_wrap())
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
    }
    fn favorites_page(&self, width: f32, cx: &Context<Self>) -> Div {
        let tracks = self
            .library
            .tracks
            .iter()
            .chain(self.queue.tracks.iter())
            .filter(|track| self.favorites.contains(&track.id))
            .fold(Vec::<Track>::new(), |mut rows, track| {
                if !rows.iter().any(|old| old.id == track.id) {
                    rows.push(track.clone());
                }
                rows
            });
        col()
            .gap_6()
            .child(heading("Favorites", 24.))
            .child(caption(format!("{} songs", tracks.len()), SECONDARY))
            .when(tracks.is_empty(), |el| {
                el.child(self.empty(
                    "Your favorites belong here",
                    "Click a heart beside any track to save it for this session.",
                    "heart",
                ))
            })
            .when(!tracks.is_empty(), |el| {
                el.child(self.table(&tracks, width >= 700., cx))
            })
    }
    fn queue_rows(&self, expanded: bool, cx: &Context<Self>) -> Div {
        col()
            .gap_1()
            .children(self.queue.tracks.iter().enumerate().map(|(i, t)| {
                let current = self.queue.current == Some(i);
                row()
                    .id((
                        if expanded {
                            "expanded-queue"
                        } else {
                            "queue-row"
                        },
                        i,
                    ))
                    .gap_2()
                    .p_2()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgb(if current { 0x555555 } else { PANEL }))
                    .bg(rgb(if current { 0x282828 } else { PANEL }))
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
                        .w(px(18.)),
                    )
                    .when(expanded || current, |el| {
                        el.child(self.artwork(
                            self.library.track_cover(t),
                            &t.album,
                            if expanded { 40. } else { 34. },
                        ))
                    })
                    .child(
                        col()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(
                                text(t.title.clone(), 13., if current { ACCENT } else { TEXT })
                                    .truncate(),
                            )
                            .child(self.artist_links(
                                ("queue-artists", i),
                                self.library.track_artist_credits(t),
                                11.,
                                MUTED,
                                cx,
                            ))
                            .when(expanded, |el| {
                                el.child(caption(t.album.clone(), MUTED).truncate())
                            }),
                    )
                    .child(caption(
                        duration(t.duration),
                        if current { ACCENT } else { SECONDARY },
                    ))
                    .when(expanded, |el| {
                        el.child(self.ib(
                            ("queue-remove", i),
                            "close",
                            false,
                            cx,
                            move |s, _, cx| {
                                s.remove_queue(i);
                                cx.stop_propagation();
                            },
                        ))
                    })
                    .on_click(cx.listener(move |s, _, w, cx| {
                        w.focus(&s.focus);
                        s.queue.current = Some(i);
                        s.start_current();
                        cx.notify();
                    }))
            }))
    }
    fn queue_sidebar(&self, width: f32, cx: &Context<Self>) -> Div {
        let current = self.queue.now();
        col()
            .w(px(width))
            .min_w_0()
            .h_full()
            .flex_shrink_0()
            .rounded(px(16.))
            .bg(rgb(PANEL))
            .p_4()
            .gap_4()
            .child(
                row()
                    .justify_between()
                    .child(heading("Now playing", 16.))
                    .child(self.ib("close-context", "close", false, cx, |s, _, _| {
                        s.queue_open = false
                    })),
            )
            .child(
                col()
                    .id("context-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap_4()
                    .child(self.artwork(
                        current.map(|t| t.cover_art.as_str()).unwrap_or(""),
                        current.map(|t| t.album.as_str()).unwrap_or("Muscx"),
                        width - 32.,
                    ))
                    .child(
                        col()
                            .gap_2()
                            .child(heading(
                                current
                                    .map(|t| t.title.clone())
                                    .unwrap_or("Nothing playing".into()),
                                24.,
                            ))
                            .child(if let Some(track) = current {
                                self.artist_links(
                                    "context-current-artists",
                                    self.library.track_artist_credits(track),
                                    14.,
                                    SECONDARY,
                                    cx,
                                )
                                .max_h(px(42.))
                                .into_any_element()
                            } else {
                                text("Find your next favourite", 14., SECONDARY).into_any_element()
                            })
                            .child(text(
                                current.map(|t| t.album.clone()).unwrap_or_default(),
                                12.,
                                MUTED,
                            )),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(self.button(
                                "context-queue",
                                "Queue",
                                Some("queue"),
                                false,
                                cx,
                                |s, _, cx| s.navigate(Page::Playing, cx),
                            ))
                            .child(self.button(
                                "context-lyrics",
                                "Lyrics",
                                Some("lyrics"),
                                false,
                                cx,
                                |s, _, cx| s.toggle_page(Page::Lyrics, cx),
                            )),
                    )
                    .child(
                        col()
                            .p_4()
                            .gap_3()
                            .rounded(px(12.))
                            .bg(rgb(ELEV))
                            .child(heading("From your library", 16.))
                            .child(if let Some(track) = current {
                                self.artist_links(
                                    "context-library-artists",
                                    self.library.track_artist_credits(track),
                                    19.,
                                    TEXT,
                                    cx,
                                )
                                .max_h(px(57.))
                                .into_any_element()
                            } else {
                                text("Your music", 19., TEXT).into_any_element()
                            })
                            .child(text(
                                current
                                    .map(|t| {
                                        format!(
                                            "Albums in your collection: {}",
                                            self.library
                                                .albums
                                                .iter()
                                                .filter(|a| a.artist == t.artist)
                                                .count()
                                        )
                                    })
                                    .unwrap_or("Choose an album to start listening.".into()),
                                13.,
                                SECONDARY,
                            )),
                    )
                    .child(
                        row()
                            .justify_between()
                            .child(heading("Your queue", 16.))
                            .child(
                                row()
                                    .gap_3()
                                    .when(self.server.is_some(), |el| {
                                        el.child(self.link(
                                            "context-save-queue",
                                            "Save",
                                            cx,
                                            |s, _, _| s.save_remote_queue(),
                                        ))
                                        .child(self.link(
                                            "context-resume-queue",
                                            "Resume",
                                            cx,
                                            |s, _, _| s.load_remote_queue(),
                                        ))
                                    })
                                    .child(self.link("context-expand", "Open", cx, |s, _, cx| {
                                        s.navigate(Page::Playing, cx)
                                    })),
                            ),
                    )
                    .child(self.queue_rows(false, cx)),
            )
    }
    fn now_playing(&self, _width: f32, cx: &Context<Self>) -> Div {
        col()
            .gap_6()
            .child(heading("Queue", 32.))
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .justify_between()
                    .child(
                        row()
                            .gap_2()
                            .child(self.button("queue-tab", "Queue", None, true, cx, |_, _, _| {}))
                            .child(self.button(
                                "lyrics-tab",
                                "Lyrics",
                                None,
                                false,
                                cx,
                                |s, _, cx| s.toggle_page(Page::Lyrics, cx),
                            )),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .gap_2()
                            .when(self.server.is_some(), |el| {
                                el.child(self.button(
                                    "save-remote-queue",
                                    "Save queue",
                                    Some("server"),
                                    false,
                                    cx,
                                    |s, _, _| s.save_remote_queue(),
                                ))
                                .child(self.button(
                                    "resume-remote-queue",
                                    "Resume queue",
                                    Some("refresh"),
                                    false,
                                    cx,
                                    |s, _, _| s.load_remote_queue(),
                                ))
                            })
                            .child(self.button(
                                "clear-expanded",
                                "Clear queue",
                                None,
                                false,
                                cx,
                                |s, _, _| s.clear_queue(),
                            )),
                    ),
            )
            .child(
                row()
                    .justify_between()
                    .child(heading("Now playing & up next", 18.))
                    .child(text(
                        format!(
                            "{} tracks · {}",
                            self.queue.tracks.len(),
                            duration(self.queue.tracks.iter().map(|t| t.duration).sum())
                        ),
                        12.,
                        SECONDARY,
                    )),
            )
            .child(self.queue_rows(true, cx))
            .when(self.connect_connected, |el| {
                let targets: Vec<_> = self
                    .connect_session
                    .other_devices()
                    .into_iter()
                    .cloned()
                    .collect();
                el.child(
                    col()
                        .gap_3()
                        .p_4()
                        .rounded(px(12.))
                        .bg(rgb(ELEV))
                        .child(heading("Hand off to device", 16.))
                        .when(targets.is_empty(), |box_el| {
                            box_el.child(text(
                                "Connected to relay · waiting for another device.",
                                12.,
                                SECONDARY,
                            ))
                        })
                        .when(!targets.is_empty(), |box_el| {
                            box_el.child(row().flex_wrap().gap_2().children(
                                targets.into_iter().enumerate().map(|(i, device)| {
                                    let target_id = device.device_id.clone();
                                    let label = format!("Play on {}", device.name);
                                    self.button(
                                        ("handoff-device", i),
                                        &label,
                                        Some("server"),
                                        false,
                                        cx,
                                        move |s, _, _| {
                                            s.transfer_to_device(target_id.clone(), true);
                                        },
                                    )
                                }),
                            ))
                        }),
                )
            })
            .when(self.queue.tracks.is_empty(), |el| {
                el.child(self.empty(
                    "Your queue is empty",
                    "Play an album or add a few favourites to keep the music going.",
                    "queue",
                ))
            })
    }
    fn lyrics(&self, cx: &Context<Self>) -> Div {
        let current = self.queue.now();
        let demo = current.is_some_and(|t| self.server.is_none() && t.id == "demo-0-0");
        let lines = [
            (0., "Salt on the windowsill, dusk on the bay"),
            (37., "We kept the upright piano in tune for the rain"),
            (74., "Through the glass harbor, the ferry lights fade"),
            (111., "Every quiet measure finds its own way"),
            (148., "Hold onto the tape loop before it unwinds"),
            (185., "Midnight settles softly behind the pines"),
        ];
        let active = lines
            .iter()
            .rposition(|(start, _)| self.progress >= *start)
            .unwrap_or(0);
        col().gap_6().child(heading("Lyrics",32.))
            .child(row().gap_2().child(self.button("lyrics-queue-tab","Queue",None,false,cx,|s,_,cx|s.navigate(Page::Playing,cx)))
                .child(self.button("lyrics-current-tab","Lyrics",None,true,cx,|_,_,_|{})))
            .child(col().gap_1().child(heading(current.map(|t|t.title.clone()).unwrap_or("Nothing playing".into()),18.))
                .when_some(current, |el, track| el.child(self.artist_links("lyrics-artists", self.library.track_artist_credits(track), 13., SECONDARY, cx))
                .child(caption(current.map(|track| track.album.clone()).unwrap_or_default(), SECONDARY))))
            .when(demo,|el|el.child(text("Demo lyrics · click a line to seek",12.,ACCENT))
                .child(col().gap_6().py_6().children(lines.into_iter().enumerate().map(|(i,(start,line))|{
                    text(line,28.,if i==active{TEXT}else{MUTED}).font_weight(FontWeight::BOLD)
                        .id(("lyric-line",i)).cursor_pointer().hover(|s|s.text_color(rgb(ACCENT)))
                        .on_click(cx.listener(move|s,_,_,cx|{s.seek(start);cx.notify();}))
                }))))
            .when(!demo,|el|el.child(self.empty("Lyrics unavailable","Lyrics are available for Glass Harbor in the demo. Server lyrics are not supported yet.","lyrics")))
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
                    .w(px(300.))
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
                            .w(px(198.))
                            .min_w_0()
                            .flex_shrink_0()
                            .gap_1()
                            .child(if let Some(track) = current {
                                self.track_album_link("footer-track-title", track, 14., TEXT, cx)
                                    .w(px(198.))
                                    .into_any_element()
                            } else {
                                text("Nothing playing", 14., TEXT)
                                    .truncate()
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
                                    .truncate()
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
                                |s, _, _| s.shuffle = !s.shuffle,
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
                                    .flex_1()
                                    .h(px(14.))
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
                    .w(px(235.))
                    .justify_end()
                    .gap_3()
                    .child(self.ib("mute", "volume", !self.muted, cx, |s, _, _| {
                        s.muted = !s.muted;
                        if let Some(a) = &s.audio_ref() {
                            let _ = a.command(&["set", "mute", if s.muted { "yes" } else { "no" }]);
                        }
                    }))
                    .child(self.volume_slider(cx))
                    .child(self.ib(
                        "lyrics-player",
                        "lyrics",
                        self.page == Page::Lyrics,
                        cx,
                        |s, _, cx| s.toggle_page(Page::Lyrics, cx),
                    ))
                    .child(
                        self.ib("queue-toggle", "queue", self.queue_open, cx, |s, _, _| {
                            s.queue_open = !s.queue_open
                        }),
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
        col().max_w(px(920.)).gap_6().child(col().gap_2().child(heading("Settings",24.)).child(text("Server connection, audio output, appearance, and keyboard bindings.",13.,SECONDARY))).child(rule())
            .child(panel().child(row().justify_between().child(heading("Server connection",18.)).child(row().gap_2().child(self.button("switch-server","Switch server",Some("server"),false,cx,|s,_,cx|s.navigate(Page::Connect,cx))).child(self.button("sign-out","Sign out",None,false,cx,|s,_,cx|s.sign_out(cx)))))
                .child(col().p_3().gap_2().bg(rgb(BG)).rounded(px(12.)).border_1().border_color(rgb(BORDER)).child(caption("PRIMARY SERVER",MUTED)).child(caption(self.server.as_ref().map(|s|s.name()).unwrap_or("No server connected".into()),TEXT)).child(caption(if self.server.is_some(){"● Connected · OpenSubsonic"}else{"● Demo mode · connect to stream your music"},if self.server.is_some(){GREEN}else{ORANGE}))))
            .child(panel().child(row().justify_between().child(heading("Cross-device handoff",18.)).child(caption(format!("● {}", self.connect_status), if self.connect_connected { GREEN } else if self.relay_wants_connected { ORANGE } else { MUTED })))
                .child(col().gap_2().child(text("Relay WebSocket URL",12.,SECONDARY)).child(field(&self.relay_url_input,cx)))
                .child(row().gap_2()
                    .child(self.button("relay-connect", if self.connect_connected { "Reconnect" } else { "Connect relay" }, Some("forward"), true, cx, |s, _, cx| s.connect_relay_from_input(cx)))
                    .when(self.connect_connected || self.relay_wants_connected, |el| el.child(self.button("relay-disconnect", "Disconnect", None, false, cx, |s, _, cx| s.disconnect_relay(cx)))))
                .when(self.connect_connected && !self.connect_session.other_devices().is_empty(), |el| {
                    let devices = self.connect_session.other_devices();
                    el.child(col().pt_2().gap_2().child(caption("AVAILABLE DEVICES", MUTED)).children(devices.into_iter().enumerate().map(|(idx, d)| {
                        let id = d.device_id.clone();
                        let playing = self.playing;
                        let label = format!("Play on {} ({:?})", d.name, d.platform);
                        self.button(("settings-handoff", idx), &label, Some("play"), false, cx, move |s, _, _| s.transfer_to_device(id.clone(), playing))
                    })))
                })
                .child(text("Saved securely in the OS credential vault. Automatically reconnects with backoff if dropped.",12.,MUTED)))
            .child(panel().child(heading("Playback & audio",18.))
                .child(self.settings_row("ReplayGain mode","Normalize loudness across albums or individual tracks.",self.button("gain",["Album gain","Track gain","Off"][self.gain as usize],Some("down"),false,cx,|s,_,_|{s.gain=(s.gain+1)%3;s.apply_audio_settings();})))
                .child(self.settings_row("Streaming format","Choose the requested format for the next server stream.",self.button("transcode",["Original (FLAC)","Opus 192 kbps","MP3 320 kbps"][self.transcode as usize],Some("down"),false,cx,|s,_,_|s.transcode=(s.transcode+1)%3)))
                .child(self.settings_row("Volume","Adjust the player output volume.",row().gap_2().child(self.button("vol-down","−",None,false,cx,|s,_,_|s.set_volume(s.volume.saturating_sub(5)))).child(caption(format!("{}%",self.volume),ACCENT)).child(self.button("vol-up","+",None,false,cx,|s,_,_|s.set_volume(s.volume+5)))))
                .child(text("Server playback uses libmpv 2. Demo mode previews player controls without audio.",12.,MUTED)))
            .child(panel().child(heading("Appearance",18.))
                .child(self.settings_row("Compact track table density","Show more tracks per screen.",self.button("compact",if self.compact{"✓ On"}else{"Off"},None,self.compact,cx,|s,_,_|s.compact = !s.compact)))
                .child(self.settings_row("Typographic artwork fallbacks","Render catalog initials when album covers are missing.",self.button("fallback",if self.fallback{"✓ On"}else{"Off"},None,self.fallback,cx,|s,_,_|s.fallback = !s.fallback))))
            .child(panel().child(heading("Keyboard shortcuts",18.)).children([("Play / Pause","Space"),("Focus global search","/"),("Toggle queue panel","Q"),("Favorite current track","F"),("Next / Previous track","] / ["),("Navigate library","1–6"),("Open settings",","),("Leave text field / close menu","Esc")].into_iter().map(|(label,key)|row().justify_between().py_1().child(text(label,13.,SECONDARY)).child(badge(key,ACCENT)))))
            .child(caption("Preferences and favorites are kept for this session.",MUTED))
    }
    fn connect_screen(&self, cx: &Context<Self>) -> Stateful<Div> {
        col().id("connect-scroll").size_full().overflow_y_scroll().items_center().p_8().gap_5()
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
        let width: f32 = window.viewport_size().width.into();
        let show_queue = self.queue_open;
        let cards_width = (width - 16. - DIVIDER_WIDTH * if show_queue { 2. } else { 1. }).max(0.);
        let panel_sizes = self.panel_layout.sizes(cards_width, show_queue);
        let sidebar_width = panel_sizes.left;
        let content_width = panel_sizes.middle;
        let detail_page = matches!(self.page, Page::Album(_) | Page::Playlist(_));
        let detail_edge = if content_width >= 850. { 232. } else { 176. };
        let detail_compact = detail_page && self.detail_scroll.offset().y < -px(detail_edge + 64.);
        let content = match &self.page {
            Page::Home => self.home(content_width, cx),
            Page::Albums => self.albums(content_width, false, cx),
            Page::Discover => self.albums(content_width, true, cx),
            Page::Album(id) => self.detail(id, false, content_width, cx),
            Page::Playlist(id) => self.detail(id, true, content_width, cx),
            Page::Artists => self.artists(content_width, cx),
            Page::Search => self.search_page(false, content_width, cx),
            Page::Favorites => self.search_page(true, content_width, cx),
            Page::Playing => self.now_playing(content_width, cx),
            Page::Lyrics => self.lyrics(cx),
            Page::Settings => self.settings(cx),
            Page::Connect => col(),
        };
        col()
            .id("muscx")
            .relative()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family("Nunito")
            .text_size(px(14.))
            .line_height(px(20.))
            .on_key_down(cx.listener(Self::keyboard))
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
                                    .rounded(px(16.))
                                    .bg(rgb(PANEL))
                                    .overflow_hidden()
                                    .when(detail_compact, |el| el.child(self.detail_sticky(cx)))
                                    .child(
                                        col()
                                            .id(SharedString::from(self.page.path().to_owned()))
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .when(detail_page, |el| {
                                                el.track_scroll(&self.detail_scroll)
                                                    .on_scroll_wheel(
                                                        cx.listener(|_, _, _, cx| cx.notify()),
                                                    )
                                            })
                                            .when(!detail_page, |el| el.p_6().pb_8())
                                            .child(content),
                                    )
                                    .child(card_corner_mask()),
                            )
                            .when(show_queue, |el| {
                                el.child(self.panel_divider(Divider::Right, panel_sizes, cx))
                                    .child(self.queue_sidebar(panel_sizes.right, cx))
                            }),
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
                        .with_animation(
                            ("toast", self.toast_id),
                            Animation::new(lifetime),
                            |el, delta| {
                                let enter = (delta / 0.06).clamp(0., 1.);
                                let exit = ((1. - delta) / 0.08).clamp(0., 1.);
                                let ease = 1. - (1. - enter).powi(3);
                                el.opacity(enter.min(exit)).bottom(px(80. + 20. * ease))
                            },
                        ),
                )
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
