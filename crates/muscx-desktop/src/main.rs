#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod accessibility;
mod app;
mod artwork;
mod audio;
mod catalog;
mod connect_client;
mod diagnostics;
mod input;
mod label;
mod layout;
mod library_editor;
mod media_controls;
mod model;
mod page_rows;
mod persistence;
mod playback;
pub use muscx_core::{server, sharing};
mod session;
mod state_store;
mod theme;
mod ui;
mod workers;

use gpui::{prelude::*, *};
use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "assets/"]
#[cfg_attr(not(debug_assertions), exclude = "art/*")]
struct Embedded;
struct Assets;

#[cfg(target_os = "windows")]
fn style_titlebar(window: &Window) -> anyhow::Result<()> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::HWND,
        Graphics::Dwm::{
            DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
        },
    };

    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow::anyhow!("Window handle unavailable: {error}"))?;
    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
        let hwnd = HWND(handle.hwnd.get() as *mut _);
        for (attribute, value) in [
            (DWMWA_USE_IMMERSIVE_DARK_MODE, 1_u32),
            (DWMWA_CAPTION_COLOR, theme::PANEL),
            (DWMWA_TEXT_COLOR, theme::ACCENT),
            (DWMWA_BORDER_COLOR, theme::ELEV),
        ] {
            // The live GPUI window owns this HWND; each attribute accepts a 32-bit value.
            unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    attribute,
                    &value as *const u32 as *const _,
                    std::mem::size_of_val(&value) as u32,
                )?;
            }
        }
    }
    Ok(())
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(Embedded::get(path).map(|f| Cow::Owned(f.data.into_owned())))
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Embedded::iter()
            .filter(|p| p.starts_with(path))
            .map(|p| p.into_owned().into())
            .collect())
    }
}
fn main() {
    if std::env::args().any(|arg| arg == "--version") {
        println!("muscx {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    diagnostics::install();
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        if let Some(font) = Embedded::get("fonts/Nunito.ttf")
            && let Err(e) = cx
                .text_system()
                .add_fonts(vec![Cow::Owned(font.data.into_owned())])
        {
            eprintln!("Font could not be loaded: {e}");
        }
        input::bind_keys(cx);
        // A repeatable initial size also lets automated UI checks exercise the
        // supported minimum without relying on injected native resize gestures.
        let initial_size = std::env::args()
            .find_map(|arg| {
                let value = arg.strip_prefix("--window-size=")?;
                let (width, height) = value.split_once('x')?;
                let width = width.parse::<f32>().ok()?;
                let height = height.parse::<f32>().ok()?;
                (width.is_finite() && height.is_finite())
                    .then(|| size(px(width.clamp(1024., 3840.)), px(height.clamp(680., 2160.))))
            })
            .unwrap_or_else(|| size(px(1440.), px(960.)));
        let bounds = Bounds::centered(None, initial_size, cx);
        let window_handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1024.), px(680.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("muscx — Your personal music library".into()),
                        appears_transparent: cfg!(target_os = "windows"),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    #[cfg(target_os = "windows")]
                    if let Err(error) = style_titlebar(window) {
                        eprintln!("Title bar styling could not be applied: {error}");
                    }
                    let view = cx.new(app::Muscx::new);
                    #[cfg(target_os = "windows")]
                    view.update(cx, |view, _| {
                        view.init_media_controls(window);
                        view.init_accessibility(window);
                    });
                    window.focus(&view.read(cx).focus);
                    view
                },
            )
            .expect("Failed to open muscx window");
        let app_view = window_handle.entity(cx).expect("muscx view unavailable");
        cx.on_window_closed(move |cx| {
            if cx.windows().is_empty() {
                app_view.update(cx, |view, _| view.flush_state());
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
