pub const DIVIDER_WIDTH: f32 = 8.;
pub const MIN_LEFT: f32 = 180.;
pub const MIN_MIDDLE: f32 = 480.;
pub const MIN_RIGHT: f32 = 200.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Divider {
    Left,
    Right,
}

#[derive(Clone, Copy)]
pub struct PanelSizes {
    pub left: f32,
    pub middle: f32,
    pub right: f32,
}

impl PanelSizes {
    pub fn total(self) -> f32 {
        self.left + self.middle + self.right
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PanelLayout {
    left_ratio: f32,
    right_ratio: f32,
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            left_ratio: 0.2,
            right_ratio: 0.2,
        }
    }
}

impl PanelLayout {
    pub fn sizes(&self, width: f32, show_right: bool) -> PanelSizes {
        // The app's minimum window width accommodates these minimums. Scale
        // them together for smaller surfaces rather than overflowing the row.
        let minimum = MIN_LEFT + MIN_MIDDLE + if show_right { MIN_RIGHT } else { 0. };
        let scale = (width / minimum).clamp(0., 1.);
        let left_min = MIN_LEFT * scale;
        let middle_min = MIN_MIDDLE * scale;
        let right_min = if show_right { MIN_RIGHT * scale } else { 0. };
        let left = (width * self.left_ratio)
            .clamp(left_min, (width - middle_min - right_min).max(left_min));
        let right = if show_right {
            (width * self.right_ratio).clamp(right_min, (width - left - middle_min).max(right_min))
        } else {
            0.
        };
        PanelSizes {
            left,
            middle: (width - left - right).max(0.),
            right,
        }
    }

    pub fn resize(&mut self, divider: Divider, start: PanelSizes, delta: f32) {
        let total = start.total();
        if total <= 0. {
            return;
        }
        let scale = (total
            / (MIN_LEFT + MIN_MIDDLE + if start.right > 0. { MIN_RIGHT } else { 0. }))
        .min(1.);
        match divider {
            Divider::Left => {
                let max = (total - start.right - MIN_MIDDLE * scale).max(MIN_LEFT * scale);
                self.left_ratio = (start.left + delta).clamp(MIN_LEFT * scale, max) / total;
                if start.right > 0. {
                    self.right_ratio = start.right / total;
                }
            }
            Divider::Right if start.right > 0. => {
                let max = (total - start.left - MIN_MIDDLE * scale).max(MIN_RIGHT * scale);
                self.right_ratio = (start.right - delta).clamp(MIN_RIGHT * scale, max) / total;
                self.left_ratio = start.left / total;
            }
            Divider::Right => {}
        }
    }
}

#[derive(Clone, Copy)]
pub struct PanelDrag {
    pub divider: Divider,
    pub start_x: f32,
    pub sizes: PanelSizes,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 0.01, "{a} != {b}");
    }

    #[test]
    fn dividers_redistribute_adjacent_space_and_keep_the_other_side_fixed() {
        let mut layout = PanelLayout::default();
        let start = layout.sizes(1600., true);
        layout.resize(Divider::Left, start, 100.);
        let left = layout.sizes(1600., true);
        close(left.left, start.left + 100.);
        close(left.middle, start.middle - 100.);
        close(left.right, start.right);
        layout.resize(Divider::Right, left, -80.);
        let right = layout.sizes(1600., true);
        close(right.right, left.right + 80.);
        close(right.middle, left.middle - 80.);
        close(right.left, left.left);
    }

    #[test]
    fn layout_keeps_all_space_and_minimums_at_extreme_drags_and_window_sizes() {
        for width in [992., 1408., 1888.] {
            for divider in [Divider::Left, Divider::Right] {
                for delta in [-10000., -200., 200., 10000.] {
                    let mut layout = PanelLayout::default();
                    layout.resize(divider, layout.sizes(width, true), delta);
                    let sizes = layout.sizes(width, true);
                    close(sizes.total(), width);
                    assert!(sizes.left >= MIN_LEFT - 0.01);
                    assert!(sizes.middle >= MIN_MIDDLE - 0.01);
                    assert!(sizes.right >= MIN_RIGHT - 0.01);
                    for resized in [992., 1408., 1888.] {
                        close(layout.sizes(resized, true).total(), resized);
                    }
                }
            }
        }
    }

    #[test]
    fn closing_the_right_panel_gives_its_space_to_the_middle_and_preserves_restore_size() {
        let mut layout = PanelLayout::default();
        let start = layout.sizes(1600., true);
        layout.resize(Divider::Right, start, -120.);
        let before = layout.sizes(1600., true);
        let hidden = layout.sizes(1600., false);
        close(hidden.left, before.left);
        close(hidden.middle, before.middle + before.right);
        close(hidden.right, 0.);
        close(layout.sizes(1600., true).right, before.right);
        layout.resize(Divider::Left, hidden, 100.);
        close(layout.sizes(1600., false).total(), 1600.);
        assert!(layout.sizes(1600., true).right >= MIN_RIGHT);
    }
}
