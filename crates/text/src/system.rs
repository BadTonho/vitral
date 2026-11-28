//! Fonts, shaping and measuring.

use crate::{
    cache::GenCache,
    glyph::{GlyphImage, GlyphKey, PlacedGlyph},
    style::{FontFamily, TextStyle},
};
use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight, fontdb,
};
use std::rc::Rc;
use vitral_core::{Point, Size};

/// How many shaped texts are kept per cache generation.
const LAYOUT_CACHE_LIMIT: usize = 4096;

#[derive(Clone, PartialEq, Eq, Hash)]
struct LayoutKey {
    text: String,
    family: FontFamily,
    size: u32,
    line_height: u32,
    weight: u16,
    italic: bool,
    max_width: Option<u32>,
}

/// Text that has been shaped and broken into lines, in logical pixels. Cheap to clone.
#[derive(Clone)]
pub struct TextLayout {
    size: Size,
    lines: usize,
    buffer: Rc<Buffer>,
}

impl TextLayout {
    /// The width of the longest line and the height of all lines.
    pub fn size(&self) -> Size {
        self.size
    }

    /// How many lines the text was broken into. Never zero.
    pub fn line_count(&self) -> usize {
        self.lines
    }

    /// The glyphs to draw with the layout's top-left corner at `origin` (logical pixels), at
    /// `scale` physical pixels per logical pixel.
    pub fn glyphs(&self, origin: Point, scale: f32) -> Vec<PlacedGlyph> {
        let mut glyphs = Vec::new();
        for run in self.buffer.layout_runs() {
            let offset = (origin.x * scale, (origin.y + run.line_y) * scale);
            for glyph in run.glyphs {
                let physical = glyph.physical(offset, scale);
                glyphs.push(PlacedGlyph {
                    key: GlyphKey(physical.cache_key),
                    x: physical.x,
                    y: physical.y,
                });
            }
        }
        glyphs
    }
}

impl std::fmt::Debug for TextLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextLayout")
            .field("size", &self.size)
            .field("lines", &self.lines)
            .finish_non_exhaustive()
    }
}

/// Loaded fonts plus caches for shaped text and rasterized glyphs.
pub struct TextSystem {
    fonts: FontSystem,
    rasterizer: SwashCache,
    layouts: GenCache<LayoutKey, TextLayout>,
}

impl TextSystem {
    /// Uses the fonts installed on the system.
    pub fn new() -> Self {
        Self::from_font_system(FontSystem::new())
    }

    /// Uses only the given font files (TrueType or OpenType data), ignoring system fonts. The
    /// first font's family becomes every generic family, so text always finds a font. Useful
    /// for applications that ship their own fonts and for tests that must measure the same
    /// on every machine.
    pub fn with_fonts(fonts: impl IntoIterator<Item = Vec<u8>>) -> Self {
        let mut database = fontdb::Database::new();
        for font in fonts {
            database.load_font_data(font);
        }
        let first_family = database
            .faces()
            .next()
            .and_then(|face| face.families.first())
            .map(|(name, _)| name.clone());
        if let Some(family) = first_family {
            database.set_sans_serif_family(family.clone());
            database.set_serif_family(family.clone());
            database.set_monospace_family(family.clone());
            database.set_cursive_family(family.clone());
            database.set_fantasy_family(family);
        }
        Self::from_font_system(FontSystem::new_with_locale_and_db("en-US".into(), database))
    }

    fn from_font_system(fonts: FontSystem) -> Self {
        Self {
            fonts,
            rasterizer: SwashCache::new(),
            layouts: GenCache::new(LAYOUT_CACHE_LIMIT),
        }
    }

    /// Adds a font file. Shaped text is discarded, since it may now use the new font.
    pub fn load_font(&mut self, data: Vec<u8>) {
        self.fonts.db_mut().load_font_data(data);
        self.layouts.clear();
    }

    /// Shapes `text`, breaking lines at `max_width` logical pixels when given. Results are
    /// cached, so laying out the same text again is cheap.
    pub fn layout(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
        let max_width = max_width.filter(|width| width.is_finite() && *width >= 0.0);
        let key = LayoutKey {
            text: text.to_owned(),
            family: style.family.clone(),
            size: style.safe_size().to_bits(),
            line_height: style.line_height_px().to_bits(),
            weight: style.weight,
            italic: style.italic,
            max_width: max_width.map(f32::to_bits),
        };
        let fonts = &mut self.fonts;
        self.layouts
            .get_or_insert_with(key, || shape(fonts, text, style, max_width))
            .clone()
    }

    /// The size `text` takes up; see [`TextSystem::layout`].
    pub fn measure(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Size {
        self.layout(text, style, max_width).size()
    }

    /// Renders one glyph, or `None` if it draws nothing (such as a space) or its font is gone.
    pub fn rasterize(&mut self, key: GlyphKey) -> Option<GlyphImage> {
        let image = self.rasterizer.get_image_uncached(&mut self.fonts, key.0)?;
        GlyphImage::from_raster(
            image.placement.width,
            image.placement.height,
            image.placement.left,
            image.placement.top,
            image.content,
            &image.data,
        )
    }
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

fn shape(
    fonts: &mut FontSystem,
    text: &str,
    style: &TextStyle,
    max_width: Option<f32>,
) -> TextLayout {
    let line_height = style.line_height_px();
    let mut buffer = Buffer::new(fonts, Metrics::new(style.safe_size(), line_height));
    buffer.set_size(max_width, None);
    let family = match &style.family {
        FontFamily::SansSerif => Family::SansSerif,
        FontFamily::Serif => Family::Serif,
        FontFamily::Monospace => Family::Monospace,
        FontFamily::Named(name) => Family::Name(name),
    };
    let attrs = Attrs::new()
        .family(family)
        .weight(Weight(style.weight))
        .style(if style.italic {
            Style::Italic
        } else {
            Style::Normal
        });
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let mut width: f32 = 0.0;
    let mut lines = 0;
    for run in buffer.layout_runs() {
        width = width.max(run.line_w);
        lines += 1;
    }
    let lines = lines.max(1);
    TextLayout {
        size: Size::new(width, lines as f32 * line_height),
        lines,
        buffer: Rc::new(buffer),
    }
}
