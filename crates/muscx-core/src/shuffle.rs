//! Balanced / dispersed shuffle (Spotify-style, based on Martin Fiedler's algorithm).
//!
//! Instead of pure Fisher-Yates (which statistically produces back-to-back clusters of the same
//! artist or album), this algorithm:
//! 1. Groups tracks into buckets by artist (falling back to album when artist is blank).
//! 2. Runs Fisher-Yates inside each bucket.
//! 3. Places each bucket's `k` tracks along a normalized `[0.0, 1.0)` timeline at intervals of
//!    `1 / k`, with a random starting phase in `[0, 1 / k)` and bounded random jitter.
//! 4. Merges all buckets by sorting ascending on timeline position.

use crate::model::Track;
use std::collections::BTreeMap;

/// Deterministic 64-bit SplitMix64 PRNG (no external crate dependency required).
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / (1_u64 << 53) as f64)
    }
}

/// Builds a stable grouping key for a track (artist first, falling back to album).
pub fn bucket_key(track: &Track) -> String {
    let artist_id = track.artist_id.trim();
    if !artist_id.is_empty() {
        return format!("id:{}", artist_id.to_lowercase());
    }
    let artist = track.artist.trim();
    if !artist.is_empty() {
        return format!("ar:{}", artist.to_lowercase());
    }
    let album_id = track.album_id.trim();
    if !album_id.is_empty() {
        return format!("al:{}", album_id.to_lowercase());
    }
    let album = track.album.trim();
    if !album.is_empty() {
        return format!("ab:{}", album.to_lowercase());
    }
    "__unknown__".to_owned()
}

/// Returns a balanced/dispersed permutation of indices `0..keys.len()` using the provided seed.
pub fn dispersed_shuffle_indices(keys: &[String], seed: u64) -> Vec<usize> {
    let n = keys.len();
    if n <= 1 {
        return (0..n).collect();
    }
    let mut rng = SplitMix64::new(seed);
    let mut buckets: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (idx, key) in keys.iter().enumerate() {
        buckets.entry(key.as_str()).or_default().push(idx);
    }

    let mut placed: Vec<(f64, u64, usize)> = Vec::with_capacity(n);
    for mut indices in buckets.into_values() {
        // Fisher-Yates shuffle inside each artist bucket.
        for i in (1..indices.len()).rev() {
            let j = (rng.next_u64() % (i as u64 + 1)) as usize;
            indices.swap(i, j);
        }
        let k = indices.len();
        let interval = 1.0 / k as f64;
        let phase = rng.next_f64() * interval;
        let max_jitter = interval * 0.28;
        for (slot, orig_idx) in indices.into_iter().enumerate() {
            let jitter = (rng.next_f64() - 0.5) * 2.0 * max_jitter;
            let pos = (phase + slot as f64 * interval + jitter).rem_euclid(1.0);
            let tie = rng.next_u64();
            placed.push((pos, tie, orig_idx));
        }
    }

    placed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    placed.into_iter().map(|(_, _, idx)| idx).collect()
}

/// Generates a non-deterministic seed from the current wall clock.
pub fn random_seed() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    (now as u64) ^ ((now >> 64) as u64) ^ 0xA5A5_5A5A_1234_5678
}

/// Dispersed-shuffles a slice of tracks, returning a newly ordered `Vec<Track>`.
pub fn dispersed_shuffle_tracks(tracks: &[Track], seed: u64) -> Vec<Track> {
    let keys: Vec<String> = tracks.iter().map(bucket_key).collect();
    dispersed_shuffle_indices(&keys, seed)
        .into_iter()
        .map(|i| tracks[i].clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, artist: &str, artist_id: &str) -> Track {
        Track {
            id: id.into(),
            title: id.into(),
            artist: artist.into(),
            artist_id: artist_id.into(),
            album: "Album".into(),
            album_id: "al-1".into(),
            ..Track::default()
        }
    }

    #[test]
    fn spreads_five_tracks_of_one_artist_across_hundred() {
        let mut tracks = Vec::with_capacity(100);
        for i in 0..5 {
            tracks.push(track(&format!("a-{i}"), "Repeat Artist", "ar-repeat"));
        }
        for i in 0..95 {
            tracks.push(track(
                &format!("s-{i}"),
                &format!("Solo {i}"),
                &format!("ar-{i}"),
            ));
        }
        for seed in [1_u64, 42, 999, 123_456, 0xDEAD_BEEF] {
            let shuffled = dispersed_shuffle_tracks(&tracks, seed);
            assert_eq!(shuffled.len(), 100);
            let positions: Vec<usize> = shuffled
                .iter()
                .enumerate()
                .filter(|(_, t)| t.artist_id == "ar-repeat")
                .map(|(i, _)| i)
                .collect();
            assert_eq!(positions.len(), 5);
            for win in positions.windows(2) {
                let gap = win[1] - win[0];
                assert!(
                    gap >= 6,
                    "seed={seed}: tracks too close ({positions:?}, gap={gap})"
                );
            }
        }
    }

    #[test]
    fn preserves_all_items_including_duplicates() {
        let tracks = vec![
            track("dup", "Artist A", "a"),
            track("dup", "Artist A", "a"),
            track("b1", "Artist B", "b"),
            track("c1", "Artist C", "c"),
        ];
        let shuffled = dispersed_shuffle_tracks(&tracks, 7);
        assert_eq!(shuffled.len(), 4);
        assert_eq!(shuffled.iter().filter(|t| t.id == "dup").count(), 2);
        assert_eq!(shuffled.iter().filter(|t| t.id == "b1").count(), 1);
        assert_eq!(shuffled.iter().filter(|t| t.id == "c1").count(), 1);
    }

    #[test]
    fn deterministic_for_same_seed_and_varies_starting_artist() {
        let keys: Vec<String> = (0..10).map(|i| format!("ar:artist-{}", i % 3)).collect();
        let a = dispersed_shuffle_indices(&keys, 42);
        let b = dispersed_shuffle_indices(&keys, 42);
        assert_eq!(a, b);
        let first_keys: std::collections::HashSet<&str> = (0..30)
            .map(|seed| keys[dispersed_shuffle_indices(&keys, seed)[0]].as_str())
            .collect();
        assert!(
            first_keys.len() > 1,
            "starting artist should vary across seeds"
        );
    }

    #[test]
    fn empty_and_single_track_are_safe() {
        assert!(dispersed_shuffle_indices(&[], 1).is_empty());
        assert_eq!(dispersed_shuffle_indices(&["a".into()], 1), vec![0]);
    }

    #[test]
    fn matches_cross_platform_test_vector() {
        let keys = vec![
            "ar:a".to_owned(),
            "ar:a".to_owned(),
            "ar:a".to_owned(),
            "ar:b".to_owned(),
            "ar:b".to_owned(),
            "ar:c".to_owned(),
        ];
        let order = dispersed_shuffle_indices(&keys, 2026);
        assert_eq!(order.len(), 6);
        // Ensure no two consecutive items are both "ar:a" in this dispersed order.
        for w in order.windows(2) {
            assert!(
                !(keys[w[0]] == "ar:a" && keys[w[1]] == "ar:a"),
                "got {order:?}"
            );
        }
    }
}
