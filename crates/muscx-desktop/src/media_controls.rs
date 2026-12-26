//! Windows system now-playing controls; events are applied on the GPUI thread.
#[cfg(target_os = "windows")]
mod platform {
    use std::sync::mpsc;
    use windows::{
        Foundation::TypedEventHandler,
        Media::{
            MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
            SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
        },
        Win32::{Foundation::HWND, System::WinRT::ISystemMediaTransportControlsInterop},
        core::{HSTRING, factory},
    };
    pub struct MediaControls {
        controls: SystemMediaTransportControls,
        token: i64,
        events: mpsc::Receiver<SystemMediaTransportControlsButton>,
        last: Option<(String, String, bool, bool)>,
    }
    impl MediaControls {
        pub fn new(window: &gpui::Window) -> anyhow::Result<Self> {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let raw = HasWindowHandle::window_handle(window)
                .map_err(|_| anyhow::anyhow!("Windows handle unavailable"))?;
            let RawWindowHandle::Win32(handle) = raw.as_raw() else {
                anyhow::bail!("Windows handle unavailable");
            };
            let interop =
                factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
            let controls: SystemMediaTransportControls =
                unsafe { interop.GetForWindow(HWND(handle.hwnd.get() as *mut _))? };
            controls.SetIsPlayEnabled(true)?;
            controls.SetIsPauseEnabled(true)?;
            controls.SetIsNextEnabled(true)?;
            controls.SetIsPreviousEnabled(true)?;
            controls.SetIsStopEnabled(true)?;
            let (tx, events) = mpsc::sync_channel(32);
            let token = controls.ButtonPressed(&TypedEventHandler::<
                SystemMediaTransportControls,
                SystemMediaTransportControlsButtonPressedEventArgs,
            >::new(move |_, args| {
                if let Some(args) = args.as_ref() {
                    let _ = tx.try_send(args.Button()?);
                }
                Ok(())
            }))?;
            Ok(Self {
                controls,
                token,
                events,
                last: None,
            })
        }
        pub fn drain(&self) -> Vec<crate::model::MediaAction> {
            use crate::model::MediaAction as A;
            self.events
                .try_iter()
                .filter_map(|button| match button {
                    SystemMediaTransportControlsButton::Play => Some(A::Play),
                    SystemMediaTransportControlsButton::Pause => Some(A::Pause),
                    SystemMediaTransportControlsButton::Stop => Some(A::Stop),
                    SystemMediaTransportControlsButton::Next => Some(A::Next),
                    SystemMediaTransportControlsButton::Previous => Some(A::Previous),
                    _ => None,
                })
                .collect()
        }
        pub fn update(
            &mut self,
            title: &str,
            artist: &str,
            playing: bool,
            enabled: bool,
        ) -> anyhow::Result<()> {
            let value = (title.to_owned(), artist.to_owned(), playing, enabled);
            if self.last.as_ref() == Some(&value) {
                return Ok(());
            }
            self.controls.SetIsEnabled(enabled)?;
            self.controls.SetPlaybackStatus(if !enabled {
                MediaPlaybackStatus::Closed
            } else if playing {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            })?;
            let display = self.controls.DisplayUpdater()?;
            display.SetType(MediaPlaybackType::Music)?;
            let music = display.MusicProperties()?;
            music.SetTitle(&HSTRING::from(title))?;
            music.SetArtist(&HSTRING::from(artist))?;
            display.Update()?;
            self.last = Some(value);
            Ok(())
        }
    }
    impl Drop for MediaControls {
        fn drop(&mut self) {
            let _ = self.controls.RemoveButtonPressed(self.token);
            let _ = self.controls.SetIsEnabled(false);
        }
    }
}
#[cfg(target_os = "windows")]
pub use platform::MediaControls;
