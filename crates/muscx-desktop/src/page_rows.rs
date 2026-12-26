//! Virtual rows that use the surrounding page's scroll position, with no inner
//! scroll viewport. The full height keeps later sections after the final song.
use gpui::{prelude::*, *};
use std::ops::Range;

pub fn visible_rows(count: usize, row_height: f32, top: f32, bottom: f32) -> Range<usize> {
    if bottom <= 0. || top >= count as f32 * row_height || bottom <= top || count == 0 {
        return 0..0;
    }
    let start = ((top.max(0.) / row_height).floor() as usize).saturating_sub(3);
    let end = ((bottom.max(0.) / row_height).ceil() as usize)
        .saturating_add(3)
        .min(count);
    start.min(end)..end
}

type RenderRows = dyn Fn(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement>;

pub struct PageRows {
    pub count: usize,
    pub row_height: f32,
    pub render: Box<RenderRows>,
}

impl IntoElement for PageRows {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for PageRows {
    type RequestLayoutState = ();
    type PrepaintState = Vec<AnyElement>;
    fn id(&self) -> Option<ElementId> {
        Some("page-track-rows".into())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = px(self.count as f32 * self.row_height).into();
        style.flex_shrink = 0.;
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let mask = window.content_mask().bounds;
        let range = visible_rows(
            self.count,
            self.row_height,
            (mask.top() - bounds.top()).into(),
            (mask.bottom() - bounds.top()).into(),
        );
        let start = range.start;
        let mut rows = (self.render)(range, window, cx);
        for (index, row) in rows.iter_mut().enumerate() {
            row.layout_as_root(
                size(
                    AvailableSpace::Definite(bounds.size.width),
                    AvailableSpace::Definite(px(self.row_height)),
                ),
                window,
                cx,
            );
            row.prepaint_at(
                bounds.origin + point(px(0.), px((start + index) as f32 * self.row_height)),
                window,
                cx,
            );
        }
        rows
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        rows: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for row in rows {
            row.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::visible_rows;
    #[test]
    fn page_virtualization_preserves_positions_and_bounds_work_for_large_playlists() {
        assert_eq!(visible_rows(10_000, 48., 4800., 5280.), 97..113);
        assert_eq!(visible_rows(47, 48., -480., 240.), 0..8);
        assert_eq!(visible_rows(47, 48., 2208., 2800.), 43..47);
        assert_eq!(visible_rows(47, 48., 3000., 3500.), 0..0);
        assert_eq!(visible_rows(0, 48., 0., 500.), 0..0);
        assert_eq!(visible_rows(47, 48., -500., -1.), 0..0);
    }
}
