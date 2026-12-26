//! Versioned, account-scoped local state. No credentials or stream URLs.
use crate::{layout::PanelLayout, model::Queue};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub volume: u32,
    pub muted: bool,
    pub gain: u8,
    pub transcode: u8,
    pub compact: bool,
    pub fallback: bool,
    pub list_view: bool,
    pub sort: u8,
    pub queue_open: bool,
    pub queue_preference: Option<bool>,
    pub compact_sidebar: bool,
    pub reduced_motion: bool,
    pub show_rediscovery: bool,
    pub panels: PanelLayout,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            volume: 75,
            muted: false,
            gain: 0,
            transcode: 0,
            compact: true,
            fallback: true,
            list_view: false,
            sort: 0,
            queue_open: false,
            queue_preference: None,
            compact_sidebar: false,
            reduced_motion: false,
            show_rediscovery: true,
            panels: PanelLayout::default(),
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountState {
    pub favorites: HashSet<String>,
    pub collections: HashSet<String>,
    pub recent_searches: Vec<String>,
    pub recently_played: Vec<crate::model::Track>,
    pub queue: Queue,
    pub progress: f64,
    pub shuffle: bool,
    pub repeat: u8,
    pub server_queue_dirty: bool,
    pub queue_writes_blocked: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedState {
    pub version: u32,
    pub preferences: Preferences,
    pub accounts: HashMap<String, AccountState>,
}
impl Default for SavedState {
    fn default() -> Self {
        Self {
            version: 1,
            preferences: Preferences::default(),
            accounts: HashMap::new(),
        }
    }
}
pub fn account_key(server: &crate::server::Server) -> String {
    use sha2::{Digest, Sha256};
    let session = server.saved_session();
    let identity = server.username().map(str::to_owned).unwrap_or_else(|| {
        session
            .auth
            .iter()
            .find(|(k, _)| k == "apiKey")
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    });
    format!(
        "{:x}",
        Sha256::digest(format!("{}\0{}", server.address(), identity))
    )
}
fn atomic_write(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("State directory unavailable"))?;
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}
type Pending = Arc<Mutex<Option<Vec<u8>>>>;
pub fn state_directory() -> PathBuf {
    std::env::var_os("MUSCX_STATE_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            dirs::data_local_dir()
                .unwrap_or_else(std::env::temp_dir)
                .join("muscx")
        })
}
pub struct StateStore {
    path: PathBuf,
    pending: Pending,
    wake: mpsc::SyncSender<()>,
    serial: Arc<Mutex<()>>,
    pub errors: mpsc::Receiver<String>,
    last: Vec<u8>,
    writable: bool,
}
impl StateStore {
    pub fn open() -> (Self, SavedState, Option<String>) {
        let path = state_directory().join("desktop-state-v1.json");
        Self::at(path)
    }
    pub(crate) fn at(path: PathBuf) -> (Self, SavedState, Option<String>) {
        let loaded = std::fs::read(&path)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| {
                anyhow::ensure!(bytes.len() <= 64 * 1024 * 1024, "Saved state exceeds limit");
                let value: serde_json::Value = serde_json::from_slice(&bytes)?;
                let legacy_panel = value
                    .get("preferences")
                    .filter(|p| p.get("queue_preference").is_none())
                    .and_then(|p| p.get("queue_open"))
                    .and_then(|v| v.as_bool());
                let mut state: SavedState = serde_json::from_value(value)?;
                if let Some(open) = legacy_panel {
                    state.preferences.queue_preference = Some(open);
                }
                anyhow::ensure!(state.version <= 1, "Saved state was written by a newer app");
                Ok(SavedState {
                    version: 1,
                    ..state
                })
            });
        let warning = loaded.as_ref().err().filter(|_| path.exists()).map(|_| "Saved settings could not be loaded. The existing file is retained; check the state directory before saving again.".to_owned());
        let writable = warning.is_none();
        let state = loaded.unwrap_or_default();
        let pending: Pending = Arc::default();
        let serial = Arc::new(Mutex::new(()));
        let (tx, rx) = mpsc::sync_channel(1);
        let (err_tx, errors) = mpsc::channel();
        let worker_pending = pending.clone();
        let worker_serial = serial.clone();
        let worker_path = path.clone();
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                let _lock = worker_serial.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(bytes) = worker_pending
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                    && atomic_write(&worker_path, &bytes).is_err()
                {
                    let _ = err_tx.send("Local settings/queue could not be saved. Check free space and permissions.".into());
                }
            }
        });
        (
            Self {
                path,
                pending,
                wake: tx,
                serial,
                errors,
                last: Vec::new(),
                writable,
            },
            state,
            warning,
        )
    }
    pub fn save(&mut self, state: &SavedState) {
        if !self.writable {
            return;
        }
        if let Ok(bytes) = serde_json::to_vec(state)
            && bytes != self.last
        {
            self.last = bytes.clone();
            *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(bytes);
            let _ = self.wake.try_send(());
        }
    }
    pub fn flush(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.writable,
            "Existing saved state requires recovery; refusing to overwrite it"
        );
        let _lock = self.serial.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(bytes) = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            atomic_write(&self.path, &bytes)?;
        }
        Ok(())
    }
    pub fn retry(&mut self) {
        self.last.clear();
    }
    pub fn blocked(&self) -> bool {
        !self.writable
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_migration_preserves_saved_choices_and_new_accounts_start_adaptive() {
        assert_eq!(Preferences::default().queue_preference, None);
        assert!(!Preferences::default().queue_open);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        for open in [false, true] {
            std::fs::write(
                &path,
                format!(r#"{{"version":1,"preferences":{{"queue_open":{open}}}}}"#),
            )
            .unwrap();
            let (_, state, warning) = StateStore::at(path.clone());
            assert!(warning.is_none());
            assert_eq!(state.preferences.queue_preference, Some(open));
        }
        std::fs::write(
            &path,
            r#"{"version":1,"preferences":{"queue_open":true,"queue_preference":null}}"#,
        )
        .unwrap();
        let (_, state, _) = StateStore::at(path);
        assert_eq!(state.preferences.queue_preference, None);
    }
    #[test]
    fn preferences_and_duplicate_queue_survive_atomic_replacement_and_empty_clear() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let (mut store, mut state, _) = StateStore::at(path.clone());
        state.preferences.volume = 31;
        let a = state.accounts.entry("a".into()).or_default();
        a.queue
            .enqueue(vec![crate::model::Track::default(); 2], false);
        a.queue.current = Some(1);
        a.progress = 42.;
        a.favorites.insert("song".into());
        store.save(&state);
        store.flush().unwrap();
        let (_, loaded, warning) = StateStore::at(path.clone());
        assert!(warning.is_none());
        assert_eq!(loaded.preferences.volume, 31);
        assert_eq!(loaded.accounts["a"].queue.current, Some(1));
        assert_eq!(loaded.accounts["a"].queue.tracks.len(), 2);
        assert!(!loaded.accounts.contains_key("b"));
        state.accounts.get_mut("a").unwrap().queue = Queue::default();
        store.save(&state);
        store.flush().unwrap();
        let (_, loaded, _) = StateStore::at(path);
        assert!(loaded.accounts["a"].queue.tracks.is_empty());
    }
    #[test]
    fn newer_or_corrupt_state_is_retained_and_older_state_migrates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        for original in [b"{\"version\":2}".as_slice(), b"corrupt"] {
            std::fs::write(&path, original).unwrap();
            let (mut store, state, warning) = StateStore::at(path.clone());
            assert!(warning.is_some());
            store.save(&state);
            assert!(store.flush().is_err());
            assert_eq!(std::fs::read(&path).unwrap(), original);
        }
        std::fs::write(&path, b"{\"version\":0,\"preferences\":{\"volume\":42}}").unwrap();
        let (_, state, warning) = StateStore::at(path);
        assert!(warning.is_none());
        assert_eq!(state.version, 1);
        assert_eq!(state.preferences.volume, 42);
    }
}
