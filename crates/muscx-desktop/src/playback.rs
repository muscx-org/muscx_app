//! Identities for asynchronous playback work, independent of the UI/audio backend.
#[derive(Default)]
pub struct PlaybackGuard {
    generation: u64,
    entry: Option<i64>,
}
impl PlaybackGuard {
    pub fn invalidate(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.entry = None;
        self.generation
    }
    pub fn is_current(&self, generation: u64) -> bool {
        self.generation == generation
    }
    pub fn bind_entry(&mut self, entry: Option<i64>) {
        self.entry = entry;
    }
    pub fn matches_entry(&self, entry: i64) -> bool {
        self.entry == Some(entry)
    }
    pub fn complete(&mut self, entry: i64) -> bool {
        if self.entry == Some(entry) {
            self.entry = None;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacements_invalidate_restores_and_old_completion_is_never_replayed() {
        let mut guard = PlaybackGuard::default();
        let restore = guard.invalidate();
        guard.bind_entry(Some(10));
        guard.invalidate();
        guard.bind_entry(Some(11));
        assert!(!guard.is_current(restore));
        assert!(!guard.complete(10));
        assert!(guard.complete(11));
        assert!(!guard.complete(11));
    }
}
