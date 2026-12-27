//! Identities for asynchronous playback work, independent of the UI/audio backend.
use crate::model::Track;

/// Collection playback randomizes the first song too. A directly selected row
/// stays first, with the other occurrences dispersed behind it.
pub fn playback_order(
    tracks: Vec<Track>,
    selected: Option<usize>,
    shuffle: bool,
    seed: u64,
) -> (Vec<Track>, usize) {
    let start = selected.unwrap_or(0).min(tracks.len().saturating_sub(1));
    if !shuffle || tracks.is_empty() {
        return (tracks, start);
    }
    if selected.is_some() {
        let mut rest = tracks;
        let chosen = rest.remove(start);
        let mut ordered = vec![chosen];
        ordered.extend(muscx_core::shuffle::dispersed_shuffle_tracks(&rest, seed));
        (ordered, 0)
    } else {
        (
            muscx_core::shuffle::dispersed_shuffle_tracks(&tracks, seed),
            0,
        )
    }
}

/// Compare occurrences, including duplicates, so shuffled collections still
/// have a working pause/resume button.
pub fn same_collection(a: &[Track], b: &[Track]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut a: Vec<_> = a.iter().map(|track| track.id.as_str()).collect();
    let mut b: Vec<_> = b.iter().map(|track| track.id.as_str()).collect();
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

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
    fn tracks() -> Vec<Track> {
        (0..24)
            .map(|i| Track {
                id: i.to_string(),
                artist_id: format!("artist-{}", i % 4),
                ..Track::default()
            })
            .collect()
    }
    #[test]
    fn collection_play_uses_the_existing_dispersed_algorithm_and_keeps_order_when_off() {
        let source = tracks();
        let (ordered, start) = playback_order(source.clone(), None, false, 42);
        assert_eq!(start, 0);
        assert!(
            ordered
                .iter()
                .map(|t| &t.id)
                .eq(source.iter().map(|t| &t.id))
        );
        let (ordered, start) = playback_order(source.clone(), None, true, 42);
        let expected = muscx_core::shuffle::dispersed_shuffle_tracks(&source, 42);
        assert_eq!(start, 0);
        assert!(
            ordered
                .iter()
                .map(|t| &t.id)
                .eq(expected.iter().map(|t| &t.id))
        );
        assert!(same_collection(&ordered, &source));
        assert!(
            !ordered
                .iter()
                .map(|t| &t.id)
                .eq(source.iter().map(|t| &t.id))
        );
    }
    #[test]
    fn selecting_a_duplicate_occurrence_keeps_it_first_and_preserves_every_occurrence() {
        let mut source = tracks();
        source[3].id = source[0].id.clone();
        source[3].title = "Selected occurrence".into();
        let (ordered, start) = playback_order(source.clone(), Some(3), true, 42);
        assert_eq!(start, 0);
        assert_eq!(ordered[0].title, "Selected occurrence");
        assert!(same_collection(&ordered, &source));
        let (ordered, start) = playback_order(source.clone(), Some(3), false, 42);
        assert_eq!(start, 3);
        assert_eq!(ordered[3].title, "Selected occurrence");
        let mut different = source.clone();
        different[3].id = "different".into();
        assert!(!same_collection(&different, &source));
        assert!(playback_order(vec![], Some(99), true, 42).0.is_empty());
    }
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
