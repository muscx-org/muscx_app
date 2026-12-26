//! Plain labels with fresh text runs for every layout measurement.
//!
//! GPUI 0.2.2's TextLayout captures mutable runs and truncates them in place.
//! Taffy can measure the original text again at a different width, at which point
//! those shortened byte lengths can split a Unicode character in DirectWrite.
//! Keep the app's labels and ellipses, but never reuse truncated runs.
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc};

pub struct LabelText(pub SharedString);

#[derive(Default)]
pub struct LabelLayout {
    lines: Vec<WrappedLine>,
    line_height: Pixels,
    align: TextAlign,
}

type LayoutState = Rc<RefCell<LabelLayout>>;

fn label_measure(
    original: SharedString,
    style: TextStyle,
    state: LayoutState,
    window: &Window,
) -> impl FnMut(Size<Option<Pixels>>, Size<AvailableSpace>, &mut Window, &mut App) -> Size<Pixels> + use<>
{
    let font_size = style.font_size.to_pixels(window.rem_size());
    let line_height = style
        .line_height
        .to_pixels(font_size.into(), window.rem_size());
    move |known, available, window, cx| {
        let width = known.width.or(match available.width {
            AvailableSpace::Definite(width) => Some(width),
            _ => None,
        });
        let wrap_width = (style.white_space == WhiteSpace::Normal)
            .then_some(width)
            .flatten();
        // This must be created inside the closure: truncate_line mutates runs.
        let mut runs = vec![style.to_run(original.len())];
        let text = match (&style.text_overflow, width) {
            (Some(TextOverflow::Truncate(suffix)), Some(width)) => {
                let truncate_width = known.width.unwrap_or(width * style.line_clamp.unwrap_or(1));
                cx.text_system()
                    .line_wrapper(style.font(), font_size)
                    .truncate_line(original.clone(), truncate_width, suffix, &mut runs)
            }
            _ => original.clone(),
        };
        let lines: Vec<_> = window
            .text_system()
            .shape_text(text, font_size, &runs, wrap_width, style.line_clamp)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let mut measured: Size<Pixels> = Size::default();
        for line in &lines {
            let size = line.size(line_height);
            measured.width = measured.width.max(size.width).ceil();
            measured.height += size.height;
        }
        *state.borrow_mut() = LabelLayout {
            lines,
            line_height,
            align: style.text_align,
        };
        measured
    }
}

impl IntoElement for LabelText {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for LabelText {
    type RequestLayoutState = LayoutState;
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, LayoutState) {
        let state = LayoutState::default();
        let measure = label_measure(self.0.clone(), window.text_style(), state.clone(), window);
        (
            window.request_measured_layout(Style::default(), measure),
            state,
        )
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutState,
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut LayoutState,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = state.borrow();
        let mut origin = bounds.origin;
        for line in &layout.lines {
            let _ = line.paint_background(
                origin,
                layout.line_height,
                layout.align,
                Some(bounds),
                window,
                cx,
            );
            let _ = line.paint(
                origin,
                layout.line_height,
                layout.align,
                Some(bounds),
                window,
                cx,
            );
            origin.y += line.size(layout.line_height).height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LayoutState, label_measure};
    use gpui::{
        AppContext, Application, AvailableSpace, Context, IntoElement, Render, TextOverflow,
        WhiteSpace, Window, WindowOptions, div, px, size,
    };

    #[test]
    #[ignore = "requires the native Windows GPUI text system"]
    fn repeated_unicode_label_measurements_keep_original_text_runs() {
        Application::new().run(|cx| {
            cx.open_window(WindowOptions::default(), |window, cx| {
                for original in [
                    "a‐bcdefghijklmnopqrstuvwxyz - a long playlist title",
                    "😀東京 தமிழ் हिन्दी café e\u{301} — long artist credits",
                    "First line\nDescription with 漢字 and emoji 🎵",
                ] {
                    let state = LayoutState::default();
                    let mut style = window.text_style();
                    style.white_space = WhiteSpace::Normal;
                    style.text_overflow = Some(TextOverflow::Truncate("…".into()));
                    style.line_clamp = Some(1);
                    let mut measure = label_measure(original.into(), style, state.clone(), window);
                    // Reuse exactly the same measurement closure, as Taffy does.
                    // Narrowing to an ellipsis used to leave a three-byte run
                    // that split the Unicode hyphen during the next wider pass.
                    for width in [1., 4000., 36., 180., 20., 4000.] {
                        let measured = measure(
                            size(None, None),
                            size(
                                AvailableSpace::Definite(px(width)),
                                AvailableSpace::MinContent,
                            ),
                            window,
                            cx,
                        );
                        assert!(measured.height > px(0.));
                        let rendered = state
                            .borrow()
                            .lines
                            .iter()
                            .map(|line| line.text.to_string())
                            .collect::<Vec<_>>()
                            .join("\n");
                        if width == 4000. {
                            assert_eq!(rendered, original);
                        }
                        if width == 1. {
                            assert!(rendered.ends_with('…'));
                        }
                    }
                }
                cx.new(|_| Empty)
            })
            .unwrap();
            cx.quit();
        });
    }

    struct Empty;
    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
}
