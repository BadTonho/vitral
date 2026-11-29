//! Shaped text and the geometry an editor needs: hit testing, carets and selections.

use crate::glyph::{GlyphKey, PlacedGlyph};
use cosmic_text::{Buffer, Cursor};
use std::{ops::Range, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;
use vitral_core::{Point, Rect, Size};

/// Text that has been shaped and broken into lines, in logical pixels. Cheap to clone.
///
/// Offsets are byte offsets into the text that was shaped.
#[derive(Clone)]
pub struct TextLayout {
    pub(crate) size: Size,
    pub(crate) lines: usize,
    pub(crate) line_height: f32,
    pub(crate) buffer: Rc<Buffer>,
    /// Where each paragraph of the shaped text starts (cosmic-text splits at line breaks).
    pub(crate) paragraph_starts: Rc<[usize]>,
    pub(crate) text_len: usize,
}

/// One character as a user sees it (a grapheme) on a visual line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterBox {
    /// Its length in bytes.
    pub length: usize,
    /// Where it starts, from the layout's left edge.
    pub x: f32,
    pub width: f32,
}

/// The characters of one visual line, for describing text to assistive technologies.
#[derive(Clone, Debug, PartialEq)]
pub struct LineBoxes {
    /// The line's bytes in the text, including the spaces and the line break that end it.
    pub range: Range<usize>,
    pub top: f32,
    pub height: f32,
    pub characters: Vec<CharacterBox>,
}

/// One visual line: a paragraph, or part of one when it wraps.
#[derive(Clone, Copy, Debug)]
struct Line {
    paragraph: usize,
    top: f32,
    height: f32,
    /// The first and last byte offsets of the line's glyphs, in the whole text.
    start: usize,
    end: usize,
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

    /// The height of one line, in logical pixels.
    pub fn line_height(&self) -> f32 {
        self.line_height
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

    /// The offset nearest to `point`, relative to the layout's top-left corner: where a click
    /// there places the caret. Points above the text go to the start, below it to the end.
    pub fn hit(&self, point: Point) -> usize {
        if point.y < 0.0 {
            return 0;
        }
        if point.y >= self.size.height.max(self.line_height) {
            return self.text_len;
        }
        match self.buffer.hit(point.x.max(0.0), point.y) {
            Some(cursor) => self.offset(cursor),
            None => self.text_len,
        }
    }

    /// Where the caret is drawn for `offset`: a zero-width rectangle as tall as the line.
    pub fn caret_rect(&self, offset: usize) -> Rect {
        let offset = offset.min(self.text_len);
        let cursor = self.cursor(offset);
        if let Some((x, top)) = self.buffer.cursor_position(&cursor) {
            // A caret at the end of a wrapped line that also starts the next one is drawn at
            // the start of the next line, as the next character typed appears there.
            if let Some(line) = self
                .lines()
                .find(|line| line.start == offset && line.top > top)
            {
                return Rect::new(0.0, line.top, 0.0, line.height);
            }
            return Rect::new(x, top, 0.0, self.line_height);
        }
        // An empty paragraph has no glyphs; its line still exists.
        let top = self
            .lines()
            .find(|line| line.paragraph == cursor.line)
            .map_or(0.0, |line| line.top);
        Rect::new(0.0, top, 0.0, self.line_height)
    }

    /// The rectangles that highlight `range`, one per line it covers (more for mixed
    /// left-to-right and right-to-left text).
    pub fn selection_rects(&self, range: Range<usize>) -> Vec<Rect> {
        let start = range.start.min(self.text_len);
        let end = range.end.min(self.text_len);
        if start >= end {
            return Vec::new();
        }
        let (from, to) = (self.cursor(start), self.cursor(end));
        let mut rects = Vec::new();
        let selected = self
            .buffer
            .layout_runs()
            .filter(|run| (from.line..=to.line).contains(&run.line_i));
        for run in selected {
            for (x, width) in run.highlight(from, to) {
                rects.push(Rect::new(x, run.line_top, width.max(0.0), run.line_height));
            }
            // A selected line break shows as a small box at the end of its line.
            let selects_break = run.line_i >= from.line
                && run.line_i < to.line
                && self.is_last_line_of_paragraph(&run);
            if selects_break {
                let space = self.line_height * 0.3;
                rects.push(Rect::new(run.line_w, run.line_top, space, run.line_height));
            }
        }
        rects
    }

    /// The offset one line above `offset`, at horizontal position `x`, or `None` on the first
    /// line.
    pub fn offset_above(&self, offset: usize, x: f32) -> Option<usize> {
        let caret = self.caret_rect(offset);
        (caret.origin.y > 0.0).then(|| {
            self.hit(Point::new(
                x,
                caret.origin.y - self.line_height + self.line_height / 2.0,
            ))
        })
    }

    /// The offset one line below `offset`, at horizontal position `x`, or `None` on the last
    /// line.
    pub fn offset_below(&self, offset: usize, x: f32) -> Option<usize> {
        let caret = self.caret_rect(offset);
        let below = caret.origin.y + self.line_height;
        (below + 0.5 < self.size.height)
            .then(|| self.hit(Point::new(x, below + self.line_height / 2.0)))
    }

    /// The start and end of the visual line holding `offset`, for Home and End on wrapped
    /// text.
    pub fn line_range(&self, offset: usize) -> Range<usize> {
        let offset = offset.min(self.text_len);
        let caret = self.caret_rect(offset);
        let line = self
            .lines()
            .find(|line| (line.top - caret.origin.y).abs() < 0.5);
        match line {
            Some(line) => line.start..line.end.max(line.start),
            None => {
                let paragraph = self.cursor(offset).line;
                let start = self.paragraph_starts.get(paragraph).copied().unwrap_or(0);
                start..start
            }
        }
    }

    /// Every visual line of `text`, which must be the text that was shaped, with the place
    /// of each character. The lines cover the whole text; there is always at least one.
    pub fn line_boxes(&self, text: &str) -> Vec<LineBoxes> {
        let lines: Vec<Line> = self.lines().collect();
        let starts: Vec<(usize, f32, f32)> = if lines.is_empty() {
            vec![(0, 0.0, self.line_height)]
        } else {
            lines
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    let start = if index == 0 { 0 } else { line.start };
                    (start.min(text.len()), line.top, line.height)
                })
                .collect()
        };
        starts
            .iter()
            .enumerate()
            .map(|(index, &(start, top, height))| {
                let end = starts
                    .get(index + 1)
                    .map_or(text.len(), |next| next.0)
                    .max(start);
                let line = text.get(start..end).unwrap_or_default();
                let mut characters: Vec<CharacterBox> = Vec::new();
                let mut right = 0.0_f32;
                for (offset, grapheme) in line.grapheme_indices(true) {
                    let from = start + offset;
                    let to = from + grapheme.len();
                    let caret = self.caret_rect(from);
                    let x = if (caret.origin.y - top).abs() < 0.5 {
                        caret.origin.x
                    } else {
                        right
                    };
                    let next = self.caret_rect(to);
                    // The next caret is on another line after a line's last character.
                    let width = if (next.origin.y - top).abs() < 0.5 {
                        (next.origin.x - x).abs()
                    } else {
                        self.selection_rects(from..to)
                            .first()
                            .map_or(0.0, |rect| rect.size.width)
                    };
                    right = x + width;
                    characters.push(CharacterBox {
                        length: grapheme.len(),
                        x,
                        width,
                    });
                }
                LineBoxes {
                    range: start..end,
                    top,
                    height,
                    characters,
                }
            })
            .collect()
    }

    fn lines(&self) -> impl Iterator<Item = Line> + '_ {
        self.buffer.layout_runs().map(|run| {
            let base = self
                .paragraph_starts
                .get(run.line_i)
                .copied()
                .unwrap_or(self.text_len);
            let start = run.glyphs.iter().map(|glyph| glyph.start).min();
            let end = run.glyphs.iter().map(|glyph| glyph.end).max();
            let paragraph_end = self.paragraph_end(run.line_i);
            // Trailing spaces stay on the line they end, so End stops before a wrap.
            let end = end.map_or(base, |end| (base + end).min(paragraph_end));
            Line {
                paragraph: run.line_i,
                top: run.line_top,
                height: run.line_height,
                start: start.map_or(base, |start| base + start),
                end,
            }
        })
    }

    fn is_last_line_of_paragraph(&self, run: &cosmic_text::LayoutRun<'_>) -> bool {
        let end = run.glyphs.iter().map(|glyph| glyph.end).max().unwrap_or(0);
        end >= run.text.len()
    }

    /// The end of a paragraph's text, before its line break.
    fn paragraph_end(&self, paragraph: usize) -> usize {
        let start = self.paragraph_starts.get(paragraph).copied().unwrap_or(0);
        let length = self
            .buffer
            .lines
            .get(paragraph)
            .map_or(0, |line| line.text().len());
        start + length
    }

    /// The whole-text offset of a cosmic-text cursor.
    fn offset(&self, cursor: Cursor) -> usize {
        let start = self.paragraph_starts.get(cursor.line).copied().unwrap_or(0);
        (start + cursor.index).min(self.text_len)
    }

    /// The cosmic-text cursor for a whole-text offset.
    fn cursor(&self, offset: usize) -> Cursor {
        let paragraph = match self.paragraph_starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        let start = self.paragraph_starts.get(paragraph).copied().unwrap_or(0);
        // An offset inside a line break belongs to the end of the paragraph before it.
        let index = (offset - start).min(
            self.buffer
                .lines
                .get(paragraph)
                .map_or(0, |line| line.text().len()),
        );
        Cursor::new(paragraph, index)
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

/// Where each paragraph starts, splitting at the line breaks cosmic-text recognizes.
pub(crate) fn paragraph_starts(text: &str, buffer: &Buffer) -> Rc<[usize]> {
    let mut starts = Vec::with_capacity(buffer.lines.len());
    let mut offset = 0;
    for line in &buffer.lines {
        starts.push(offset.min(text.len()));
        offset += line.text().len();
        let rest = &text[offset.min(text.len())..];
        offset += if rest.starts_with("\r\n") || rest.starts_with("\n\r") {
            2
        } else if rest.starts_with(['\n', '\r']) {
            1
        } else {
            0
        };
    }
    if starts.is_empty() {
        starts.push(0);
    }
    starts.into()
}
