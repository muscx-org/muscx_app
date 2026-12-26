use anyhow::{Result, bail};
use libloading::Library;
use std::{
    ffi::{CString, c_char, c_int, c_void},
    path::PathBuf,
};

type Create = unsafe extern "C" fn() -> *mut c_void;
type Initialize = unsafe extern "C" fn(*mut c_void) -> c_int;
type Command = unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int;
type SetOption = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type GetProperty = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int;
type Destroy = unsafe extern "C" fn(*mut c_void);
type WaitEvent = unsafe extern "C" fn(*mut c_void, f64) -> *const MpvEvent;
type Free = unsafe extern "C" fn(*mut c_void);
#[derive(Default)]
pub struct AudioEvents {
    pub file_loaded: bool,
    pub failures: Vec<(i64, String)>,
    pub completed: Vec<i64>,
}
#[repr(C)]
struct MpvEvent {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *const c_void,
}
#[repr(C)]
struct EndFile {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
}

/// Owns the client handle and keeps the DLL loaded until the handle is destroyed.
pub struct Audio {
    handle: *mut c_void,
    command: Command,
    get: GetProperty,
    destroy: Destroy,
    wait: WaitEvent,
    free: Free,
    _library: Library,
}

impl Audio {
    pub fn load() -> Result<Self> {
        let mut paths: Vec<PathBuf> = Vec::new();
        if let Some(path) = std::env::var_os("MUSCX_LIBMPV") {
            let path = PathBuf::from(path);
            if !path.is_absolute() {
                bail!("MUSCX_LIBMPV must be an absolute path");
            }
            // An explicit runtime selection must not silently fall back to a
            // different DLL from PATH when validation/initialization fails.
            return unsafe { Self::open(path, false) }.map_err(|_| anyhow::anyhow!("The selected MUSCX_LIBMPV runtime could not be initialized with verified TLS. Check its version and dependent DLLs."));
        }
        let names: &[&str] = if cfg!(target_os = "windows") {
            &["libmpv-2.dll", "mpv-2.dll"]
        } else if cfg!(target_os = "macos") {
            &["libmpv.2.dylib"]
        } else {
            &["libmpv.so.2"]
        };
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            for name in names {
                paths.push(dir.join(name));
            }
        }
        if cfg!(target_os = "windows") {
            if let Some(path) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path).filter(|p| p.is_absolute()) {
                    for name in names {
                        paths.push(dir.join(name));
                    }
                }
            }
        } else {
            paths.extend(names.iter().map(PathBuf::from));
        }
        for path in paths {
            // SAFETY: only the public libmpv C ABI is resolved; the library is held for the full handle lifetime.
            let loaded = unsafe { Self::open(path, false) };
            if loaded.is_ok() {
                return loaded;
            }
        }
        bail!(
            "Audio engine unavailable. Install libmpv 2 or set MUSCX_LIBMPV to its absolute path. Demo controls remain available."
        )
    }
    unsafe fn open(path: PathBuf, silent: bool) -> Result<Self> {
        unsafe {
            #[cfg(windows)]
            let library: Library =
                libloading::os::windows::Library::load_with_flags(&path, 0x100 | 0x1000)?.into();
            #[cfg(not(windows))]
            let library = Library::new(path)?;
            let create: Create = *library.get(b"mpv_create\0")?;
            let initialize: Initialize = *library.get(b"mpv_initialize\0")?;
            let option: SetOption = *library.get(b"mpv_set_option_string\0")?;
            let command: Command = *library.get(b"mpv_command\0")?;
            let get: GetProperty = *library.get(b"mpv_get_property\0")?;
            let destroy: Destroy = *library.get(b"mpv_terminate_destroy\0")?;
            let wait: WaitEvent = *library.get(b"mpv_wait_event\0")?;
            let free: Free = *library.get(b"mpv_free\0")?;
            let handle = create();
            if handle.is_null() {
                bail!("Could not create audio engine");
            }
            option(handle, c"vo".as_ptr(), c"null".as_ptr());
            option(handle, c"vid".as_ptr(), c"no".as_ptr());
            option(handle, c"terminal".as_ptr(), c"no".as_ptr());
            option(handle, c"idle".as_ptr(), c"yes".as_ptr());
            option(handle, c"config".as_ptr(), c"no".as_ptr());
            // Playback has a separate TLS stack from reqwest. Never inherit a
            // build-dependent insecure default from an external libmpv.
            if option(handle, c"tls-verify".as_ptr(), c"yes".as_ptr()) < 0
                || option(handle, c"network-timeout".as_ptr(), c"20".as_ptr()) < 0
            {
                destroy(handle);
                bail!("Audio runtime cannot enforce verified TLS and network deadlines");
            }
            if silent {
                option(handle, c"ao".as_ptr(), c"null".as_ptr());
            }
            if initialize(handle) < 0 {
                destroy(handle);
                bail!("Could not initialize audio engine");
            }
            let mut verified = 0i32;
            if get(
                handle,
                c"options/tls-verify".as_ptr(),
                3,
                (&mut verified as *mut i32).cast(),
            ) < 0
                || verified == 0
            {
                destroy(handle);
                bail!("Audio runtime did not enable TLS certificate verification");
            }
            Ok(Self {
                handle,
                command,
                get,
                destroy,
                wait,
                free,
                _library: library,
            })
        }
    }
    pub fn command(&self, args: &[&str]) -> Result<()> {
        let strings = args
            .iter()
            .map(|s| CString::new(*s))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let pointers: Vec<_> = strings
            .iter()
            .map(|s| s.as_ptr())
            .chain(std::iter::once(std::ptr::null()))
            .collect();
        // SAFETY: all arguments are NUL terminated and live for the duration of this synchronous call.
        if unsafe { (self.command)(self.handle, pointers.as_ptr()) } < 0 {
            bail!("Audio command failed");
        }
        Ok(())
    }
    pub fn position(&self) -> Option<f64> {
        self.number(c"time-pos")
    }
    pub fn duration(&self) -> Option<f64> {
        self.number(c"duration")
            .filter(|n| n.is_finite() && *n > 0.)
    }
    pub fn version(&self) -> Option<String> {
        let mut value: *mut c_char = std::ptr::null_mut();
        let result = unsafe {
            (self.get)(
                self.handle,
                c"mpv-version".as_ptr(),
                1,
                (&mut value as *mut *mut c_char).cast(),
            )
        };
        if result < 0 || value.is_null() {
            return None;
        }
        let version = unsafe {
            std::ffi::CStr::from_ptr(value)
                .to_string_lossy()
                .into_owned()
        };
        unsafe {
            (self.free)(value.cast());
        }
        Some(version)
    }
    pub fn entry_id(&self) -> Option<i64> {
        let mut value = 0i64;
        let status = unsafe {
            (self.get)(
                self.handle,
                c"playlist/0/id".as_ptr(),
                4,
                (&mut value as *mut i64).cast(),
            )
        };
        (status >= 0).then_some(value)
    }
    fn number(&self, property: &std::ffi::CStr) -> Option<f64> {
        let mut n = 0f64;
        let status = unsafe {
            (self.get)(
                self.handle,
                property.as_ptr(),
                5,
                (&mut n as *mut f64).cast(),
            )
        };
        (status >= 0 && n.is_finite()).then_some(n)
    }
    #[cfg(test)]
    pub fn playback_error(&self) -> Option<String> {
        self.poll_events()
            .failures
            .into_iter()
            .next()
            .map(|(_, error)| error)
    }
    pub fn path_matches(&self, expected: &str) -> bool {
        let mut value: *mut c_char = std::ptr::null_mut();
        // MPV_FORMAT_STRING allocates a string released using mpv_free.
        let status = unsafe {
            (self.get)(
                self.handle,
                c"path".as_ptr(),
                1,
                (&mut value as *mut *mut c_char).cast(),
            )
        };
        if status < 0 || value.is_null() {
            return false;
        }
        let matches = unsafe { std::ffi::CStr::from_ptr(value).to_bytes() == expected.as_bytes() };
        unsafe {
            (self.free)(value.cast());
        }
        matches
    }
    pub fn poll_events(&self) -> AudioEvents {
        let mut events = AudioEvents::default();
        for _ in 0..64 {
            // SAFETY: the event and payload remain valid until the next mpv_wait_event call.
            let event = unsafe { &*(self.wait)(self.handle, 0.) };
            if event.id == 0 {
                break;
            }
            if event.id == 8 {
                events.file_loaded = true;
            }
            if event.id == 7 && !event.data.is_null() {
                let end = unsafe { &*event.data.cast::<EndFile>() };
                if end.reason == 0 {
                    events.completed.push(end.playlist_entry_id);
                }
                if end.reason == 4 {
                    events.failures.push((end.playlist_entry_id, format!(
                        "Stream could not be played (audio error {}). Check the file and server connection, or skip this track.",
                        end.error
                    )));
                }
            }
        }
        events
    }
    #[cfg(test)]
    pub fn eof(&self) -> bool {
        let mut n = 0i32;
        let status = unsafe {
            (self.get)(
                self.handle,
                c"eof-reached".as_ptr(),
                3,
                (&mut n as *mut i32).cast(),
            )
        };
        status >= 0 && n != 0
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        unsafe {
            (self.destroy)(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires MUSCX_TEST_LIBMPV and a local self-signed HTTPS fixture"]
    fn libmpv_rejects_untrusted_tls() {
        let path =
            PathBuf::from(std::env::var_os("MUSCX_TEST_LIBMPV").expect("set MUSCX_TEST_LIBMPV"));
        let url =
            std::env::var("MUSCX_TEST_INVALID_TLS_URL").expect("set MUSCX_TEST_INVALID_TLS_URL");
        assert!(url.starts_with("https://127.0.0.1:"));
        let audio = unsafe { Audio::open(path, true) }.unwrap();
        audio.command(&["set", "pause", "yes"]).unwrap();
        audio.command(&["loadfile", &url, "replace"]).unwrap();
        let mut failed = false;
        for _ in 0..100 {
            let events = audio.poll_events();
            assert!(!events.file_loaded);
            if !events.failures.is_empty() {
                failed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(
            failed,
            "Untrusted HTTPS stream must fail before file-loaded"
        );
    }
    #[test]
    #[ignore = "requires MUSCX_TEST_LIBMPV pointing to libmpv 2"]
    fn libmpv_plays_pauses_and_seeks() {
        let path =
            PathBuf::from(std::env::var_os("MUSCX_TEST_LIBMPV").expect("set MUSCX_TEST_LIBMPV"));
        let audio = unsafe { Audio::open(path, true) }.unwrap();
        let file = std::env::temp_dir().join(format!("muscx-audio-{}.wav", std::process::id()));
        let count = 44100u32 * 3;
        let bytes = count * 2;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + bytes).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(44100u32.to_le_bytes());
        wav.extend(88200u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(bytes.to_le_bytes());
        wav.resize(44 + bytes as usize, 0);
        std::fs::write(&file, wav).unwrap();
        audio.command(&["set", "pause", "yes"]).unwrap();
        audio
            .command(&["loadfile", file.to_str().unwrap(), "replace"])
            .unwrap();
        let mut loaded = false;
        for _ in 0..100 {
            let events = audio.poll_events();
            assert!(events.failures.is_empty());
            loaded |= events.file_loaded;
            if loaded && audio.position().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(audio.position().is_some());
        assert!(loaded, "file-loaded readiness event was not received");
        assert!(audio.path_matches(file.to_str().unwrap()));
        assert!(audio.playback_error().is_none());
        audio.command(&["set", "pause", "yes"]).unwrap();
        audio.command(&["set", "volume", "40"]).unwrap();
        audio.command(&["seek", "2.0", "absolute+exact"]).unwrap();
        for _ in 0..100 {
            if audio.position().is_some_and(|p| (1.7..2.3).contains(&p)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(
            (1.7..2.3).contains(&audio.position().unwrap()),
            "seek position: {:?}",
            audio.position()
        );
        // Regression: normal completion must remain observable after the file
        // unloads, independent of server duration and the transient EOF property.
        let mut previous_entry = None;
        for _ in 0..3 {
            audio.command(&["set", "pause", "yes"]).unwrap();
            audio
                .command(&["loadfile", file.to_str().unwrap(), "replace"])
                .unwrap();
            let entry = audio.entry_id().expect("playlist occurrence ID");
            assert_ne!(previous_entry, Some(entry));
            previous_entry = Some(entry);
            let mut loaded = false;
            for _ in 0..100 {
                let events = audio.poll_events();
                assert!(events.failures.is_empty());
                loaded |= events.file_loaded;
                if loaded && audio.position().is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(loaded);
            audio.command(&["seek", "2.5", "absolute+exact"]).unwrap();
            audio.command(&["set", "pause", "no"]).unwrap();
            let mut guard = crate::playback::PlaybackGuard::default();
            guard.bind_entry(Some(entry));
            let mut advanced = false;
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                let events = audio.poll_events();
                assert!(events.failures.is_empty());
                for finished in events.completed {
                    if guard.complete(finished) {
                        assert!(!advanced);
                        advanced = true;
                    }
                }
                if advanced {
                    break;
                }
            }
            assert!(advanced, "normal EOF was lost after unload");
            assert!(
                !guard.complete(entry),
                "duplicate completion advanced twice"
            );
            assert!(
                !audio.eof(),
                "test requires completion after transient EOF clears"
            );
        }
        audio.command(&["stop"]).unwrap();
        drop(audio);
        std::fs::remove_file(file).unwrap();
    }
}
