pub use muscx_core::artwork::{ArtworkRequests, ImageFormat, cover_color, image_format};

use std::collections::{HashMap, HashSet};

struct CachedCover<T> {
    image: T,
    cost: usize,
    used: u64,
}

/// Bounded LRU with frame-visible pins. Account changes still clear all images.
pub struct CoverCache<T> {
    entries: HashMap<String, CachedCover<T>>,
    visible: HashSet<String>,
    clock: u64,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl<T> Default for CoverCache<T> {
    fn default() -> Self {
        Self::new(192, 128 * 1024 * 1024)
    }
}

impl<T> CoverCache<T> {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            visible: HashSet::new(),
            clock: 0,
            bytes: 0,
            max_entries,
            max_bytes,
        }
    }
    pub fn begin_frame(&mut self) {
        self.visible.clear();
    }
    pub fn mark_visible(&mut self, id: &str) {
        self.visible.insert(id.to_owned());
        self.clock = self.clock.saturating_add(1);
        if let Some(entry) = self.entries.get_mut(id) {
            entry.used = self.clock;
        }
    }
    pub fn get(&self, id: &str) -> Option<&T> {
        self.entries.get(id).map(|entry| &entry.image)
    }
    pub fn insert(&mut self, id: String, image: T, cost: usize) {
        self.clock = self.clock.saturating_add(1);
        if let Some(old) = self.entries.insert(
            id,
            CachedCover {
                image,
                cost,
                used: self.clock,
            },
        ) {
            self.bytes -= old.cost;
        }
        self.bytes += cost;
        self.prune();
    }
    pub fn prune(&mut self) {
        while self.entries.len() > self.max_entries || self.bytes > self.max_bytes {
            let oldest = self
                .entries
                .iter()
                .filter(|(id, _)| !self.visible.contains(*id))
                .min_by_key(|(_, entry)| entry.used)
                .map(|(id, _)| id.clone());
            let Some(id) = oldest else {
                break;
            };
            self.bytes -= self.entries.remove(&id).unwrap().cost;
        }
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.visible.clear();
        self.bytes = 0;
    }
}

pub fn gpui_image_format(bytes: &[u8]) -> Option<gpui::ImageFormat> {
    image_format(bytes).map(|format| match format {
        ImageFormat::Png => gpui::ImageFormat::Png,
        ImageFormat::Jpeg => gpui::ImageFormat::Jpeg,
        ImageFormat::Webp => gpui::ImageFormat::Webp,
        ImageFormat::Gif => gpui::ImageFormat::Gif,
        ImageFormat::Bmp => gpui::ImageFormat::Bmp,
        ImageFormat::Tiff => gpui::ImageFormat::Tiff,
    })
}

#[cfg(test)]
mod cache_tests {
    use super::CoverCache;
    #[test]
    fn visible_sidebar_and_player_covers_survive_scrolling_cache_pressure() {
        let mut cache = CoverCache::new(3, 30);
        cache.insert("sidebar".into(), 1, 10);
        cache.insert("player".into(), 2, 10);
        cache.mark_visible("sidebar");
        cache.mark_visible("player");
        for n in 0..100 {
            cache.insert(format!("shelf-{n}"), n, 10);
        }
        assert_eq!(cache.get("sidebar"), Some(&1));
        assert_eq!(cache.get("player"), Some(&2));
        assert_eq!(cache.entries.len(), 3);
        assert_eq!(cache.bytes, 30);
    }
    #[test]
    fn lru_replacement_and_byte_limits_do_not_keep_stale_duplicate_entries() {
        let mut cache = CoverCache::new(3, 25);
        cache.insert("a".into(), 1, 10);
        cache.insert("b".into(), 2, 10);
        cache.mark_visible("a");
        cache.begin_frame();
        cache.insert("c".into(), 3, 10);
        assert!(cache.get("b").is_none());
        cache.insert("a".into(), 4, 5);
        assert_eq!(cache.get("a"), Some(&4));
        assert_eq!(cache.bytes, 15);
        cache.clear();
        assert_eq!(cache.bytes, 0);
        assert!(cache.entries.is_empty());
    }
    #[test]
    fn visible_working_set_is_protected_then_budget_is_restored_after_it_leaves_view() {
        let mut cache = CoverCache::new(1, 10);
        cache.mark_visible("a");
        cache.mark_visible("b");
        cache.insert("a".into(), 1, 10);
        cache.insert("b".into(), 2, 10);
        assert_eq!(cache.entries.len(), 2);
        cache.begin_frame();
        cache.mark_visible("b");
        cache.prune();
        assert!(cache.get("a").is_none());
        assert_eq!(cache.get("b"), Some(&2));
    }
}
