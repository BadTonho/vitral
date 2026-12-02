//! Preparing images for the GPU, and keeping their textures. No GPU code but the types the
//! cache holds.

use std::{collections::HashMap, hash::Hash};
use vitral_core::Bitmap;

/// How many bytes of image textures are kept for images not drawn in the last frame.
pub(crate) const CACHE_BUDGET: u64 = 128 * 1024 * 1024;

/// One level of an image ready to upload: premultiplied RGBA.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Level {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Multiplies the colors by their alpha, which filtering needs: otherwise the colors of
/// transparent pixels would bleed into the edges.
fn premultiply(pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len());
    for pixel in pixels.as_chunks::<4>().0 {
        let alpha = u16::from(pixel[3]);
        let scale = |channel: u8| ((u16::from(channel) * alpha + 127) / 255) as u8;
        out.extend_from_slice(&[scale(pixel[0]), scale(pixel[1]), scale(pixel[2]), pixel[3]]);
    }
    out
}

/// Half the size, each pixel the average of the ones it covers.
fn halve(level: &Level) -> Level {
    let width = (level.width / 2).max(1);
    let height = (level.height / 2).max(1);
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    let sample = |x: u32, y: u32, channel: usize| {
        let x = x.min(level.width - 1) as usize;
        let y = y.min(level.height - 1) as usize;
        u32::from(level.pixels[(y * level.width as usize + x) * 4 + channel])
    };
    for y in 0..height {
        for x in 0..width {
            for channel in 0..4 {
                let sum = sample(2 * x, 2 * y, channel)
                    + sample(2 * x + 1, 2 * y, channel)
                    + sample(2 * x, 2 * y + 1, channel)
                    + sample(2 * x + 1, 2 * y + 1, channel);
                pixels.push(((sum + 2) / 4) as u8);
            }
        }
    }
    Level {
        width,
        height,
        pixels,
    }
}

/// The image and its smaller copies down to one pixel, so that images drawn small do not
/// shimmer. An image larger than the GPU takes starts at the first copy that fits.
pub(crate) fn mip_chain(image: &Bitmap, max_size: u32) -> Vec<Level> {
    let mut level = Level {
        width: image.width(),
        height: image.height(),
        pixels: premultiply(image.pixels()),
    };
    while level.width > max_size.max(1) || level.height > max_size.max(1) {
        level = halve(&level);
    }
    let mut levels = vec![level];
    while let Some(last) = levels.last()
        && (last.width > 1 || last.height > 1)
    {
        let next = halve(last);
        levels.push(next);
    }
    levels
}

struct Entry<T> {
    value: T,
    bytes: u64,
    /// The last frame that drew it.
    used: u64,
}

/// Textures by key, dropping those not drawn lately when they take too much memory.
pub(crate) struct Cache<K, T> {
    entries: HashMap<K, Entry<T>>,
    bytes: u64,
    frame: u64,
}

impl<K, T> Default for Cache<K, T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            frame: 0,
        }
    }
}

impl<K: Eq + Hash + Copy, T> Cache<K, T> {
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    /// Marks the entry as drawn in this frame. Returns whether it is kept already.
    pub fn use_key(&mut self, id: K) -> bool {
        match self.entries.get_mut(&id) {
            Some(entry) => {
                entry.used = self.frame;
                true
            }
            None => false,
        }
    }

    pub fn insert(&mut self, id: K, value: T, bytes: u64) {
        let entry = Entry {
            value,
            bytes,
            used: self.frame,
        };
        self.bytes += bytes;
        if let Some(previous) = self.entries.insert(id, entry) {
            self.bytes -= previous.bytes;
        }
    }

    pub fn get(&self, id: K) -> Option<&T> {
        self.entries.get(&id).map(|entry| &entry.value)
    }

    /// Forgets the entries drawn longest ago until `budget` is met. Those of this frame
    /// stay, however large.
    pub fn evict(&mut self, budget: u64) {
        if self.bytes <= budget {
            return;
        }
        let mut old: Vec<(u64, K)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.used < self.frame)
            .map(|(id, entry)| (entry.used, *id))
            .collect();
        old.sort_unstable_by_key(|(used, _)| *used);
        for (_, id) in old {
            if self.bytes <= budget {
                break;
            }
            if let Some(entry) = self.entries.remove(&id) {
                self.bytes -= entry.bytes;
            }
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparent_colors_do_not_bleed() {
        // Opaque red next to transparent green.
        let image = Bitmap::from_rgba8(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 0]).expect("valid");
        let levels = mip_chain(&image, 4096);
        assert_eq!(levels.len(), 2);
        assert_eq!(levels[0].pixels, [255, 0, 0, 255, 0, 0, 0, 0]);
        // The average is half-transparent red, with no green.
        assert_eq!(levels[1].pixels, [128, 0, 0, 128]);
    }

    #[test]
    fn chains_reach_one_pixel_and_respect_the_largest_size() {
        let image = Bitmap::from_rgba8(5, 3, vec![255; 60]).expect("valid");
        let sizes: Vec<_> = mip_chain(&image, 4096)
            .iter()
            .map(|level| (level.width, level.height))
            .collect();
        assert_eq!(sizes, [(5, 3), (2, 1), (1, 1)]);
        let capped = mip_chain(&image, 2);
        assert_eq!((capped[0].width, capped[0].height), (2, 1));
        assert!(capped[0].pixels.iter().all(|byte| *byte == 255));
    }

    #[test]
    fn the_cache_drops_the_images_drawn_longest_ago() {
        let mut cache = Cache::default();
        for id in 1..=3 {
            cache.begin_frame();
            cache.insert(id, id, 10);
        }
        cache.begin_frame();
        assert!(cache.use_key(1));
        cache.evict(25);
        assert_eq!(cache.len(), 2);
        assert!(cache.get(2).is_none());
        assert!(cache.get(1).is_some() && cache.get(3).is_some());
        // What this frame draws stays even over the budget.
        cache.evict(0);
        assert_eq!(cache.len(), 1);
        assert!(cache.get(1).is_some());
    }
}
