//! The text a code view shows: its lines, positions in it and selections.

use std::{ops::Range, rc::Rc};

/// A place in the text: a line, from 0, and a character in it, from 0, counted in Unicode
/// scalar values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextPos {
    pub line: usize,
    pub column: usize,
}

impl TextPos {
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// A selected stretch of text, from where it began (`anchor`) to where it ends now
/// (`focus`), which may come first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Selection {
    pub anchor: TextPos,
    pub focus: TextPos,
}

impl Selection {
    pub const fn new(anchor: TextPos, focus: TextPos) -> Self {
        Self { anchor, focus }
    }

    /// A caret, selecting nothing, at `at`.
    pub const fn caret(at: TextPos) -> Self {
        Self {
            anchor: at,
            focus: at,
        }
    }

    /// Its start and end, in order.
    pub fn ordered(self) -> (TextPos, TextPos) {
        if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.focus
    }
}

/// Text split into lines, with what is needed to place them in columns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Document {
    text: Rc<str>,
    /// The byte where each line starts.
    starts: Vec<usize>,
    tab_width: usize,
}

impl Document {
    /// Splits `text` at `\n`, `\r\n` and lone `\r`. Tabs move to the next multiple of
    /// `tab_width` columns.
    pub fn new(text: impl Into<Rc<str>>, tab_width: usize) -> Self {
        let text = text.into();
        let mut starts = vec![0];
        let bytes = text.as_bytes();
        let mut index = 0;
        while index < bytes.len() {
            match bytes[index] {
                b'\n' => starts.push(index + 1),
                b'\r' if bytes.get(index + 1) == Some(&b'\n') => {
                    index += 1;
                    starts.push(index + 1);
                }
                b'\r' => starts.push(index + 1),
                _ => {}
            }
            index += 1;
        }
        Self {
            text,
            starts,
            tab_width: tab_width.max(1),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// The bytes of line `line`, without its line break.
    pub fn line_range(&self, line: usize) -> Range<usize> {
        let Some(&start) = self.starts.get(line) else {
            return self.text.len()..self.text.len();
        };
        let mut end = self
            .starts
            .get(line + 1)
            .copied()
            .unwrap_or(self.text.len());
        let bytes = self.text.as_bytes();
        if end > start && bytes[end - 1] == b'\n' {
            end -= 1;
        }
        if end > start && bytes[end - 1] == b'\r' {
            end -= 1;
        }
        start..end
    }

    pub fn line(&self, line: usize) -> &str {
        &self.text[self.line_range(line)]
    }

    /// How many characters line `line` has.
    pub fn line_chars(&self, line: usize) -> usize {
        self.line(line).chars().count()
    }

    /// The column, in character cells, where character `column` of `line` starts, with
    /// tabs expanded.
    pub fn display_column(&self, line: usize, column: usize) -> usize {
        let mut cells = 0;
        for character in self.line(line).chars().take(column) {
            cells += self.cells(character, cells);
        }
        cells
    }

    /// How many cells `line` takes, with tabs expanded.
    pub fn display_width(&self, line: usize) -> usize {
        self.display_column(line, usize::MAX)
    }

    /// The widest line, in cells.
    pub fn widest(&self) -> usize {
        (0..self.line_count())
            .map(|line| self.display_width(line))
            .max()
            .unwrap_or(0)
    }

    /// The character of `line` nearest to the cell boundary at `cells`.
    pub fn column_at(&self, line: usize, cells: f32) -> usize {
        let mut at = 0.0;
        for (index, character) in self.line(line).chars().enumerate() {
            let width = self.cells(character, at as usize) as f32;
            if cells < at + width / 2.0 {
                return index;
            }
            at += width;
        }
        self.line_chars(line)
    }

    /// Line `line` with tabs replaced by the spaces they stand for.
    pub fn display_line(&self, line: usize) -> String {
        let mut shown = String::new();
        let mut cells = 0;
        for character in self.line(line).chars() {
            if character == '\t' {
                let width = self.cells(character, cells);
                shown.extend(std::iter::repeat_n(' ', width));
                cells += width;
            } else {
                shown.push(character);
                cells += 1;
            }
        }
        shown
    }

    /// How many cells a tab at cell `at` fills.
    pub(crate) fn tab_cells(&self, at: usize) -> usize {
        self.tab_width - at % self.tab_width
    }

    fn cells(&self, character: char, at: usize) -> usize {
        if character == '\t' {
            self.tab_width - at % self.tab_width
        } else {
            1
        }
    }

    /// `pos` moved inside the text.
    pub fn clamp(&self, pos: TextPos) -> TextPos {
        let line = pos.line.min(self.line_count() - 1);
        TextPos::new(line, pos.column.min(self.line_chars(line)))
    }

    /// The byte offset of `pos` in the text.
    pub fn offset(&self, pos: TextPos) -> usize {
        let pos = self.clamp(pos);
        let range = self.line_range(pos.line);
        let line = &self.text[range.clone()];
        range.start
            + line
                .char_indices()
                .nth(pos.column)
                .map_or(line.len(), |(index, _)| index)
    }

    /// The text between the ends of `selection`, with the original line breaks.
    pub fn selected(&self, selection: Selection) -> &str {
        let (start, end) = selection.ordered();
        &self.text[self.offset(start)..self.offset(end)]
    }

    /// The end of the text.
    pub fn end(&self) -> TextPos {
        let last = self.line_count() - 1;
        TextPos::new(last, self.line_chars(last))
    }

    /// The word around `pos`: letters, digits and underscores, or else the single
    /// character there.
    pub fn word_at(&self, pos: TextPos) -> Selection {
        let pos = self.clamp(pos);
        let chars: Vec<char> = self.line(pos.line).chars().collect();
        let is_word = |character: char| character.is_alphanumeric() || character == '_';
        let at = pos.column.min(chars.len().saturating_sub(1));
        if chars.is_empty() || !is_word(chars[at]) {
            let end = (pos.column + 1).min(chars.len());
            return Selection::new(
                TextPos::new(pos.line, pos.column),
                TextPos::new(pos.line, end),
            );
        }
        let start = (0..=at)
            .rev()
            .take_while(|&index| is_word(chars[index]))
            .last()
            .unwrap_or(at);
        let end = (at..chars.len())
            .take_while(|&index| is_word(chars[index]))
            .last()
            .map_or(at, |index| index + 1);
        Selection::new(TextPos::new(pos.line, start), TextPos::new(pos.line, end))
    }

    /// The `line`, with its line break when there is a line after it.
    pub fn whole_line(&self, line: usize) -> Selection {
        let line = line.min(self.line_count() - 1);
        let end = if line + 1 < self.line_count() {
            TextPos::new(line + 1, 0)
        } else {
            TextPos::new(line, self.line_chars(line))
        };
        Selection::new(TextPos::new(line, 0), end)
    }

    /// The byte where `line` starts.
    pub fn line_start(&self, line: usize) -> usize {
        self.line_range(line).start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_split_at_every_kind_of_break() {
        let document = Document::new("one\ntwo\r\nthree\rfour", 4);
        assert_eq!(document.line_count(), 4);
        assert_eq!(document.line(1), "two");
        assert_eq!(document.line(2), "three");
        assert_eq!(document.line(3), "four");
        assert_eq!(Document::new("", 4).line_count(), 1);
        assert_eq!(Document::new("end\n", 4).line_count(), 2);
    }

    #[test]
    fn tabs_fill_to_the_next_stop() {
        let document = Document::new("\tx\ty", 4);
        assert_eq!(document.display_line(0), "    x   y");
        assert_eq!(document.display_column(0, 1), 4);
        assert_eq!(document.display_column(0, 3), 8);
        assert_eq!(document.display_width(0), 9);
        assert_eq!(document.column_at(0, 1.0), 0);
        assert_eq!(document.column_at(0, 3.0), 1);
        assert_eq!(document.column_at(0, 4.4), 1);
        assert_eq!(document.column_at(0, 50.0), 4);
    }

    #[test]
    fn selections_copy_the_original_text() {
        let document = Document::new("fn main() {\r\n\tprintln!(\"é\");\r\n}", 4);
        let selection = Selection::new(TextPos::new(1, 12), TextPos::new(0, 3));
        assert_eq!(document.selected(selection), "main() {\r\n\tprintln!(\"é");
        assert_eq!(document.selected(document.whole_line(2)), "}");
        assert_eq!(document.selected(document.whole_line(0)), "fn main() {\r\n");
        assert_eq!(document.clamp(TextPos::new(9, 9)), TextPos::new(2, 1));
    }

    #[test]
    fn words_are_found_around_a_position() {
        let document = Document::new("let total_sum = a+b;", 4);
        let word = document.word_at(TextPos::new(0, 7));
        assert_eq!(document.selected(word), "total_sum");
        assert_eq!(
            document.selected(document.word_at(TextPos::new(0, 17))),
            "+"
        );
    }
}
