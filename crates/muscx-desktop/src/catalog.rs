//! Ordered, bounded catalog resolution shared by artist playback and handoff.
use crate::{model::Track, server::Server};
use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

fn parallel<T: Sync, R: Send>(
    items: &[T],
    fetch: impl Fn(&T) -> anyhow::Result<R> + Sync,
) -> anyhow::Result<Vec<R>> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new((0..items.len()).map(|_| None).collect::<Vec<_>>());
    std::thread::scope(|scope| {
        for _ in 0..4.min(items.len()) {
            let fetch = &fetch;
            let next = &next;
            let results = &results;
            scope.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    let result = fetch(&items[i]);
                    results.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(result);
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap_or_else(|e| e.into_inner())
        .into_iter()
        .map(|r| r.expect("worker completed"))
        .collect()
}
fn active(epoch: &AtomicU64, expected: u64, deadline: Instant) -> anyhow::Result<Duration> {
    anyhow::ensure!(
        epoch.load(Ordering::Acquire) == expected,
        "Request cancelled"
    );
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| *d > Duration::from_millis(50))
        .ok_or_else(|| anyhow::anyhow!("Preparation deadline expired"))
}
pub fn transfer_tracks(
    server: &Server,
    ids: &[String],
    mut known: HashMap<String, Track>,
    epoch: &AtomicU64,
    expected: u64,
) -> anyhow::Result<Vec<Track>> {
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut missing: Vec<_> = ids
        .iter()
        .filter(|id| !known.contains_key(*id))
        .cloned()
        .collect();
    missing.sort();
    missing.dedup();
    let fetched = parallel(&missing, |id| {
        server
            .clone()
            .with_timeout(active(epoch, expected, deadline)?)?
            .song(id)
    })?;
    for track in fetched {
        known.insert(track.id.clone(), track);
    }
    ids.iter()
        .map(|id| {
            known
                .get(id)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("Track is missing from the server"))
        })
        .collect()
}
pub fn artist_tracks(
    server: &Server,
    artist: &str,
    epoch: &AtomicU64,
    expected: u64,
) -> anyhow::Result<Vec<Track>> {
    let deadline = Instant::now() + Duration::from_secs(90);
    active(epoch, expected, deadline)?;
    let artist = server
        .clone()
        .with_timeout(Duration::from_secs(20))?
        .artist(artist)?;
    let albums = parallel(&artist.albums, |a| {
        server
            .clone()
            .with_timeout(active(epoch, expected, deadline)?.min(Duration::from_secs(20)))?
            .album(&a.id)
    })?;
    Ok(albums.into_iter().flat_map(|a| a.tracks).collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_parallel_results_preserve_order_even_when_completion_order_changes() {
        let values = parallel(&[3, 1, 2], |n| {
            std::thread::sleep(Duration::from_millis(*n));
            Ok(n * 10)
        })
        .unwrap();
        assert_eq!(values, vec![30, 10, 20]);
    }
}
