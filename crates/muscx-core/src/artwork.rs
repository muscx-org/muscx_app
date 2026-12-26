use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
    Gif,
    Bmp,
    Tiff,
}

/// Artwork requests are added only when their bounds enter a visible content mask.
#[derive(Default)]
pub struct ArtworkRequests {
    queue: VecDeque<String>,
    pending: HashSet<String>,
    failed: HashMap<String, Instant>,
    active: usize,
}

impl ArtworkRequests {
    pub fn has_failed(&self, id: &str) -> bool {
        self.failed.contains_key(id) && !self.pending.contains(id)
    }
    pub fn request(&mut self, id: &str) {
        self.request_at(id, Instant::now());
    }

    fn request_at(&mut self, id: &str, now: Instant) {
        if id.is_empty()
            || self
                .failed
                .get(id)
                .is_some_and(|last| now.duration_since(*last) < Duration::from_secs(30))
        {
            return;
        }
        if self.pending.insert(id.to_owned()) {
            self.queue.push_back(id.to_owned());
        }
    }

    pub fn begin(&mut self) -> Vec<String> {
        let count = (4 - self.active).min(self.queue.len());
        self.active += count;
        self.queue.drain(..count).collect()
    }

    pub fn finish(&mut self, id: &str, success: bool) {
        self.active = self.active.saturating_sub(1);
        self.pending.remove(id);
        if success {
            self.failed.remove(id);
        } else {
            self.failed.insert(id.to_owned(), Instant::now());
        }
    }
}

pub fn image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(ImageFormat::Webp)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Some(ImageFormat::Tiff)
    } else {
        None
    }
}

/// Decode once with limits and only pass a bounded, non-animated PNG to the UI.
pub fn bounded_cover(bytes: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode()?.thumbnail(512, 512);
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

/// A dominant cover color, darkened for white text. Neutral art stays neutral.
pub fn cover_color(bytes: &[u8]) -> Option<u32> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let pixels = reader.decode().ok()?.thumbnail(48, 48).to_rgba8();
    let mut bins = [[0u64; 4]; 512];
    for pixel in pixels.pixels() {
        let [r, g, b, a] = pixel.0;
        if a < 128 || r.max(g).max(b) < 28 || r.min(g).min(b) > 235 {
            continue;
        }
        let bucket = ((r as usize / 32) << 6) | ((g as usize / 32) << 3) | (b as usize / 32);
        // Give colorful regions a little more weight than grey background areas.
        let weight = 1 + (r.max(g).max(b) - r.min(g).min(b)) as u64 / 48;
        let bin = &mut bins[bucket];
        for (total, channel) in bin[..3].iter_mut().zip([r, g, b]) {
            *total += channel as u64 * weight;
        }
        bin[3] += weight;
    }
    let dominant = bins.iter().max_by_key(|bin| bin[3])?;
    if dominant[3] == 0 {
        return Some(0x282828);
    }
    let channel = |i: usize| (dominant[i] as f64 / dominant[3] as f64 * 0.8).round() as u32;
    Some((channel(0) << 16) | (channel(1) << 8) | channel(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_is_bounded_and_invalid_pixels_never_reach_the_ui() {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(1024, 64, image::Rgba([100, 80, 60, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let bounded = bounded_cover(bytes.get_ref()).unwrap();
        let image = image::load_from_memory(&bounded).unwrap();
        assert_eq!(image.width(), 512);
        assert_eq!(image.height(), 32);
        assert!(bounded_cover(b"\xff\xd8\xff\xe0\x00\x10JFIF").is_err());
        let mut wide = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(5000, 1, image::Rgba([0, 0, 0, 255]))
            .write_to(&mut wide, image::ImageFormat::Png)
            .unwrap();
        assert!(bounded_cover(wide.get_ref()).is_err());
    }

    #[test]
    fn gradients_follow_artwork_and_keep_missing_art_neutral() {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(16, 16, image::Rgba([200, 20, 40, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let color = cover_color(bytes.get_ref()).unwrap();
        assert!((color >> 16) > 4 * ((color >> 8) & 255));
        assert_eq!(cover_color(b"not an image"), None);
        assert!(cover_color(bytes.get_ref()).is_some());
    }

    #[test]
    fn requests_deduplicate_limit_concurrency_and_retry_failures() {
        let mut requests = ArtworkRequests::default();
        for id in ["a", "a", "b", "c", "d", "e", ""] {
            requests.request(id);
        }
        assert_eq!(requests.begin(), ["a", "b", "c", "d"]);
        assert!(requests.begin().is_empty());
        requests.finish("a", false);
        requests.request("a");
        assert_eq!(requests.begin(), ["e"]);
        requests.finish("b", true);
        requests.request_at("a", Instant::now() + Duration::from_secs(31));
        assert_eq!(requests.begin(), ["a"]);
    }

    #[test]
    fn identifies_binary_artwork_and_rejects_api_error_documents() {
        assert_eq!(image_format(b"\xff\xd8\xff\xe0"), Some(ImageFormat::Jpeg));
        assert_eq!(
            image_format(b"RIFF\x10\0\0\0WEBPVP8 "),
            Some(ImageFormat::Webp)
        );
        assert_eq!(image_format(b"\x89PNG\r\n\x1a\n"), Some(ImageFormat::Png));
        assert_eq!(image_format(b"GIF89a"), Some(ImageFormat::Gif));
        for body in [
            b"{\"subsonic-response\":{\"status\":\"failed\"}}".as_slice(),
            b"<?xml version='1.0'?><error/>",
            b"",
        ] {
            assert_eq!(image_format(body), None);
        }
    }
}
