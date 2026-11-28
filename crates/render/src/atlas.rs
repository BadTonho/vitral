//! Places rasterized glyphs in two atlas textures: coverage masks and color images.
//!
//! This part has no GPU code: it decides where each glyph goes and lists the pixels to upload,
//! and the renderer copies them into the textures.

use std::collections::HashMap;
use vitral_text::{GlyphContent, GlyphImage, GlyphKey};

/// Width and height of each atlas texture, in pixels. Every GPU supports this size.
pub(crate) const ATLAS_SIZE: u32 = 2048;

/// A rectangle reserved in an atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Fills an atlas row by row, left to right. Simple and fast for glyphs, which have similar
/// heights.
#[derive(Debug)]
pub(crate) struct ShelfPacker {
    size: u32,
    x: u32,
    y: u32,
    row_height: u32,
}

impl ShelfPacker {
    pub(crate) fn new(size: u32) -> Self {
        Self {
            size,
            x: 0,
            y: 0,
            row_height: 0,
        }
    }

    /// Reserves `width` by `height` pixels, or returns `None` when the atlas is full.
    pub(crate) fn allocate(&mut self, width: u32, height: u32) -> Option<Slot> {
        // One pixel of padding keeps neighbouring glyphs from bleeding into each other.
        let (padded_width, padded_height) = (width.checked_add(1)?, height.checked_add(1)?);
        if padded_width > self.size || padded_height > self.size {
            return None;
        }
        if self.x + padded_width > self.size {
            self.x = 0;
            self.y += self.row_height;
            self.row_height = 0;
        }
        if self.y + padded_height > self.size {
            return None;
        }
        let slot = Slot {
            x: self.x,
            y: self.y,
            width,
            height,
        };
        self.x += padded_width;
        self.row_height = self.row_height.max(padded_height);
        Some(slot)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AtlasKind {
    Mask,
    Color,
}

/// Where a glyph's image is and how it sits relative to its pen position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AtlasGlyph {
    pub kind: AtlasKind,
    pub slot: Slot,
    pub left: i32,
    pub top: i32,
}

/// Pixels waiting to be copied into an atlas texture.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Upload {
    pub kind: AtlasKind,
    pub slot: Slot,
    pub pixels: Vec<u8>,
}

/// What looking up a glyph gave.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Lookup {
    Found(AtlasGlyph),
    /// The glyph draws nothing, such as a space.
    Empty,
    /// There is no room left; the atlas must be reset before drawing it.
    Full,
}

pub(crate) struct GlyphAtlas {
    mask: ShelfPacker,
    color: ShelfPacker,
    glyphs: HashMap<GlyphKey, Option<AtlasGlyph>>,
    uploads: Vec<Upload>,
}

impl GlyphAtlas {
    pub(crate) fn new() -> Self {
        Self {
            mask: ShelfPacker::new(ATLAS_SIZE),
            color: ShelfPacker::new(ATLAS_SIZE),
            glyphs: HashMap::new(),
            uploads: Vec::new(),
        }
    }

    /// Finds the glyph, rasterizing and placing it the first time it is seen.
    pub(crate) fn lookup(
        &mut self,
        key: GlyphKey,
        rasterize: impl FnOnce() -> Option<GlyphImage>,
    ) -> Lookup {
        if let Some(known) = self.glyphs.get(&key) {
            return known.map_or(Lookup::Empty, Lookup::Found);
        }
        let Some(image) = rasterize() else {
            self.glyphs.insert(key, None);
            return Lookup::Empty;
        };
        let (kind, packer, pixels) = match image.content {
            GlyphContent::Mask(pixels) => (AtlasKind::Mask, &mut self.mask, pixels),
            GlyphContent::Color(pixels) => (AtlasKind::Color, &mut self.color, pixels),
        };
        let Some(slot) = packer.allocate(image.width, image.height) else {
            return Lookup::Full;
        };
        let glyph = AtlasGlyph {
            kind,
            slot,
            left: image.left,
            top: image.top,
        };
        self.uploads.push(Upload { kind, slot, pixels });
        self.glyphs.insert(key, Some(glyph));
        Lookup::Found(glyph)
    }

    /// Forgets every glyph, so the atlases are filled again from empty.
    pub(crate) fn reset(&mut self) {
        self.mask = ShelfPacker::new(ATLAS_SIZE);
        self.color = ShelfPacker::new(ATLAS_SIZE);
        self.glyphs.clear();
        self.uploads.clear();
    }

    pub(crate) fn take_uploads(&mut self) -> Vec<Upload> {
        std::mem::take(&mut self.uploads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral_text::{TextStyle, TextSystem};

    #[test]
    fn the_packer_wraps_rows_and_reports_when_full() {
        let mut packer = ShelfPacker::new(100);
        let first = packer.allocate(60, 10).unwrap();
        let second = packer.allocate(50, 20).unwrap();
        assert_eq!((first.x, first.y), (0, 0));
        assert_eq!((second.x, second.y), (0, 11));
        assert_eq!(packer.allocate(30, 5).unwrap().x, 51);
        assert!(packer.allocate(100, 5).is_none(), "wider than the atlas");
        assert!(
            packer.allocate(10, 90).is_none(),
            "taller than what is left"
        );
    }

    /// A real glyph key, which can only come from shaping text.
    fn glyph_key(text: &mut TextSystem, character: &str) -> GlyphKey {
        let layout = text.layout(character, &TextStyle::default(), None);
        layout.glyphs(vitral_core::Point::default(), 1.0)[0].key
    }

    fn image(width: u32, height: u32, color: bool) -> GlyphImage {
        let pixels = (width * height) as usize;
        GlyphImage {
            width,
            height,
            left: 1,
            top: 2,
            content: if color {
                GlyphContent::Color(vec![9; pixels * 4])
            } else {
                GlyphContent::Mask(vec![7; pixels])
            },
        }
    }

    #[test]
    fn glyphs_are_placed_once_by_kind_and_uploaded_once() {
        let inter = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");
        let mut text = TextSystem::with_fonts([inter.to_vec()]);
        let (a, b, space) = (
            glyph_key(&mut text, "a"),
            glyph_key(&mut text, "b"),
            glyph_key(&mut text, " "),
        );
        let mut atlas = GlyphAtlas::new();
        let Lookup::Found(mask) = atlas.lookup(a, || Some(image(4, 5, false))) else {
            panic!("placed");
        };
        let Lookup::Found(color) = atlas.lookup(b, || Some(image(3, 3, true))) else {
            panic!("placed");
        };
        assert_eq!(mask.kind, AtlasKind::Mask);
        assert_eq!(color.kind, AtlasKind::Color);
        assert_eq!((mask.left, mask.top), (1, 2));
        assert_eq!(atlas.lookup(space, || None), Lookup::Empty);
        // Known glyphs are not rasterized again.
        assert_eq!(atlas.lookup(a, || panic!("cached")), Lookup::Found(mask));
        assert_eq!(atlas.lookup(space, || panic!("cached")), Lookup::Empty);

        let uploads = atlas.take_uploads();
        assert_eq!(uploads.len(), 2);
        assert_eq!(uploads[0].pixels.len(), 20);
        assert_eq!(uploads[1].pixels.len(), 36);
        assert!(atlas.take_uploads().is_empty());

        atlas.reset();
        let mut rasterized = false;
        atlas.lookup(a, || {
            rasterized = true;
            Some(image(4, 5, false))
        });
        assert!(rasterized, "a reset forgets placed glyphs");
    }

    #[test]
    fn a_full_atlas_is_reported() {
        let inter = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");
        let mut text = TextSystem::with_fonts([inter.to_vec()]);
        let key = glyph_key(&mut text, "x");
        let mut atlas = GlyphAtlas::new();
        assert_eq!(
            atlas.lookup(key, || Some(image(ATLAS_SIZE, 2, false))),
            Lookup::Full
        );
    }
}
