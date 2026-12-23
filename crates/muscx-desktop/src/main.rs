#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod artwork;
mod audio;
mod connect_client;
mod input;
mod layout;
mod model;
mod persistence;
pub use muscx_core::{server, sharing};
mod session;
mod ui;

use gpui::{prelude::*, *};
use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "assets/"]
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
            (DWMWA_CAPTION_COLOR, 0x00161616),
            (DWMWA_TEXT_COLOR, 0x00eeeeee),
            (DWMWA_BORDER_COLOR, 0x00222222),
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
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        if let Some(font) = Embedded::get("fonts/Nunito.ttf")
            && let Err(e) = cx
                .text_system()
                .add_fonts(vec![Cow::Owned(font.data.into_owned())])
        {
            eprintln!("Font could not be loaded: {e}");
        }
        input::bind_keys(cx);
        let bounds = Bounds::centered(None, size(px(1440.), px(960.)), cx);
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
                    window.focus(&view.read(cx).focus);
                    view
                },
            )
            .expect("Failed to open muscx window");
        let app_view = window_handle.entity(cx).expect("muscx view unavailable");
        cx.on_window_closed(move |cx| {
            if cx.windows().is_empty() {
                if let Some(snapshot) = app_view.read(cx).remote_queue_snapshot() {
                    let writer = app_view.read(cx).queue_writer.clone();
                    let generation = writer.reserve();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let index_based = snapshot
                            .index_based
                            .unwrap_or_else(|| snapshot.server.supports_index_based_queue());
                        let _ = writer.run(generation, || {
                            snapshot.server.save_play_queue(
                                &snapshot.track_ids,
                                snapshot.current,
                                snapshot.position_ms,
                                index_based,
                            )
                        });
                        let _ = tx.send(());
                    });
                    // Wait briefly so closing the app persists the queue without hanging offline.
                    let _ = rx.recv_timeout(std::time::Duration::from_secs(3));
                }
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
