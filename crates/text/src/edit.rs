//! Editable text: content, selection, movement, undo and input method composition.
//!
//! [`EditBuffer`] knows nothing about fonts or screens. Moving by grapheme, word or line of
//! the content happens here; moving by visual line (up, down, Home and End on wrapped text)
//! needs a [`TextLayout`](crate::TextLayout) and is done by the caller with
//! [`EditBuffer::select`].

use std::{fmt, ops::Range, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;

/// The selected part of the text, as byte offsets on grapheme boundaries. `anchor` stays where
/// the selection started; `focus` moves with the caret. They are equal when nothing is
/// selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub focus: usize,
}

impl Selection {
    /// A caret at `offset` with nothing selected.
    pub fn caret(offset: usize) -> Self {
        Self {
            anchor: offset,
            focus: offset,
        }
    }

    /// The selected bytes, from the lower offset to the higher one.
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.focus
    }
}

/// Where a movement goes, within the content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    /// One grapheme (user-perceived character) back.
    Left,
    /// One grapheme forward.
    Right,
    /// To the start of the word before the caret.
    WordLeft,
    /// To the end of the word after the caret.
    WordRight,
    /// To the start of the paragraph (the text after the previous line break).
    ParagraphStart,
    /// To the end of the paragraph (before the next line break).
    ParagraphEnd,
    /// To the start of the text.
    Start,
    /// To the end of the text.
    End,
}

/// Text being composed with an input method, shown at the caret but not yet part of the
/// content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    /// The input method's caret or highlighted range inside `text`, as byte offsets.
    pub cursor: Option<Range<usize>>,
}

/// What the text looks like with the composition inserted at the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    /// The content with the composition in place of the selection.
    pub text: String,
    /// Where the caret is drawn, as a byte offset into `text`.
    pub caret: usize,
    /// The selection to highlight, in `text`.
    pub selection: Range<usize>,
    /// The composition, in `text`, drawn underlined. Empty without one.
    pub preedit: Range<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditKind {
    /// Typing that may merge with the typing before it into one undo step.
    Typing,
    /// Deleting backward that may merge with the deletes before it.
    DeleteBackward,
    DeleteForward,
    /// Anything that is always its own undo step, such as a paste.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    text: String,
    selection: Selection,
}

/// What typing, pasting and composing may add. [`EditBuffer::set_text`] is not limited:
/// what the application sets is shown as it is.
#[derive(Clone, Default)]
struct Rules {
    max_length: Option<usize>,
    filter: Option<Filter>,
}

type Filter = Rc<dyn Fn(&str) -> String>;

impl fmt::Debug for Rules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rules")
            .field("max_length", &self.max_length)
            .field("filter", &self.filter.is_some())
            .finish()
    }
}

/// How many steps undo keeps. Older ones are forgotten.
const UNDO_LIMIT: usize = 1000;

/// An editable text with a selection, undo history and input method composition.
///
/// Its `Debug` output leaves out the text of a masked buffer, such as a password.
#[derive(Clone, Default)]
pub struct EditBuffer {
    text: String,
    rules: Rules,
    /// Shown in place of every grapheme, for passwords.
    mask: Option<char>,
    selection: Selection,
    multiline: bool,
    preedit: Option<Preedit>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// The last edit and the caret right after it, so the next one can merge with it.
    last: Option<(EditKind, usize)>,
}

impl fmt::Debug for EditBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("EditBuffer");
        if self.mask.is_some() {
            debug.field("text", &"<hidden>");
        } else {
            debug.field("text", &self.text);
        }
        debug
            .field("selection", &self.selection)
            .field("multiline", &self.multiline)
            .field("rules", &self.rules)
            .finish_non_exhaustive()
    }
}

impl EditBuffer {
    /// A buffer holding `text` on a single line, with the caret at the end. Line breaks in
    /// `text` become spaces; see [`EditBuffer::multiline`].
    pub fn new(text: impl Into<String>) -> Self {
        let mut buffer = Self::default();
        buffer.set_text(text);
        buffer
    }

    /// A buffer that accepts line breaks.
    pub fn multiline(text: impl Into<String>) -> Self {
        let mut buffer = Self {
            multiline: true,
            ..Self::default()
        };
        buffer.set_text(text);
        buffer
    }

    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    /// Limits how many graphemes (user-perceived characters) editing can reach. Text past
    /// the limit is cut off what is typed, pasted or composed.
    pub fn set_max_length(&mut self, max_length: Option<usize>) {
        self.rules.max_length = max_length;
    }

    /// Changes what is typed, pasted or composed before it is inserted, for example keeping
    /// only digits. It receives the new text alone.
    pub fn set_filter(&mut self, filter: impl Fn(&str) -> String + 'static) {
        self.rules.filter = Some(Rc::new(filter));
    }

    /// Shows `mask` in place of every grapheme, as for a password, or shows the text with
    /// `None`. While masked, the whole text counts as one word, so selecting by word does
    /// not reveal where words end.
    pub fn set_mask(&mut self, mask: Option<char>) {
        self.mask = mask;
    }

    pub fn is_masked(&self) -> bool {
        self.mask.is_some()
    }

    /// The content as shown: each grapheme replaced by the mask, if there is one.
    pub fn shown_text(&self) -> String {
        self.masked(&self.text)
    }

    /// The offset in [`EditBuffer::shown_text`] of the content offset `offset`.
    pub fn to_shown(&self, offset: usize) -> usize {
        match self.mask {
            None => offset,
            Some(mask) => {
                let offset = self.snap(offset);
                self.text[..offset].graphemes(true).count() * mask.len_utf8()
            }
        }
    }

    /// The content offset of the offset `shown` in [`EditBuffer::shown_text`].
    pub fn from_shown(&self, shown: usize) -> usize {
        match self.mask {
            None => shown,
            Some(mask) => self
                .text
                .grapheme_indices(true)
                .nth(shown / mask.len_utf8())
                .map_or(self.text.len(), |(index, _)| index),
        }
    }

    fn masked(&self, text: &str) -> String {
        match self.mask {
            None => text.to_owned(),
            Some(mask) => text.graphemes(true).map(|_| mask).collect(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection.range()]
    }

    /// Replaces all content, for changes that do not come from editing, such as loading a
    /// file. The caret moves to the end and the undo history is cleared.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = self.accept(text.into());
        self.selection = Selection::caret(self.text.len());
        self.preedit = None;
        self.undo.clear();
        self.redo.clear();
        self.last = None;
    }

    /// Selects from `anchor` to `focus`. Offsets past the end are moved to the end and offsets
    /// inside a grapheme to its start.
    pub fn select(&mut self, anchor: usize, focus: usize) {
        self.selection = Selection {
            anchor: self.snap(anchor),
            focus: self.snap(focus),
        };
        self.last = None;
    }

    /// Places the caret at `offset`, or extends the selection to it.
    pub fn move_caret_to(&mut self, offset: usize, extend: bool) {
        let anchor = if extend {
            self.selection.anchor
        } else {
            offset
        };
        self.select(anchor, offset);
    }

    pub fn select_all(&mut self) {
        self.select(0, self.text.len());
    }

    /// Moves the caret. Without `extend`, a movement by grapheme over a selection collapses
    /// it to the side moved toward, as text fields do.
    pub fn move_caret(&mut self, movement: Movement, extend: bool) {
        let range = self.selection.range();
        let target = match movement {
            Movement::Left if !extend && !self.selection.is_empty() => range.start,
            Movement::Right if !extend && !self.selection.is_empty() => range.end,
            _ => self.target(self.selection.focus, movement),
        };
        self.move_caret_to(target, extend);
    }

    /// The offset `movement` leads to from `from`.
    pub fn target(&self, from: usize, movement: Movement) -> usize {
        let from = self.snap(from);
        match movement {
            Movement::Left => self.previous_grapheme(from),
            Movement::Right => self.next_grapheme(from),
            Movement::WordLeft if self.mask.is_some() => 0,
            Movement::WordRight if self.mask.is_some() => self.text.len(),
            Movement::WordLeft => self.previous_word_start(from),
            Movement::WordRight => self.next_word_end(from),
            Movement::ParagraphStart => self.paragraph_range(from).start,
            Movement::ParagraphEnd => self.paragraph_range(from).end,
            Movement::Start => 0,
            Movement::End => self.text.len(),
        }
    }

    /// The word around `offset`, for selecting it with a double click. Between words, the
    /// run of spaces or the punctuation there.
    pub fn word_at(&self, offset: usize) -> Range<usize> {
        if self.mask.is_some() {
            return 0..self.text.len();
        }
        let offset = self.snap(offset);
        let mut previous: Option<(Range<usize>, bool)> = None;
        for (start, segment) in self.text.split_word_bound_indices() {
            let range = start..start + segment.len();
            let word = is_word(segment);
            if range.contains(&offset) {
                // A caret right after a word, before a space, selects the word.
                return match previous {
                    Some((before, true)) if !word && before.end == offset => before,
                    _ => range,
                };
            }
            previous = Some((range, word));
        }
        // At the very end, the last word if the text ends with one.
        match previous {
            Some((range, true)) => range,
            _ => offset..offset,
        }
    }

    /// The paragraph around `offset`, without its line break, for a triple click.
    pub fn paragraph_range(&self, offset: usize) -> Range<usize> {
        let offset = self.snap(offset);
        let start = self.text[..offset].rfind('\n').map_or(0, |index| index + 1);
        let end = self.text[offset..]
            .find('\n')
            .map_or(self.text.len(), |index| offset + index);
        // A `\r\n` line break ends before the `\r`.
        let end = if end > start && self.text[..end].ends_with('\r') {
            end - 1
        } else {
            end
        };
        start..end
    }

    // ---- editing ----------------------------------------------------------------------

    /// Replaces the selection with `text`, as typing does. Consecutive typing merges into one
    /// undo step until a space follows a word, the caret moves or another kind of edit
    /// happens. Returns false when the filter or the length limit rejected all of it, and
    /// nothing changed.
    pub fn insert(&mut self, text: &str) -> bool {
        let Some(text) = self.admit(text) else {
            return false;
        };
        let starts_word_break = text.chars().all(char::is_whitespace)
            && !self.text[..self.selection.range().start].ends_with(char::is_whitespace);
        if text.chars().count() != 1 {
            self.replace(self.selection.range(), &text, EditKind::Other);
            return true;
        }
        // A space after a word starts a new step, which the next word then joins.
        if starts_word_break {
            self.last = None;
        }
        self.replace(self.selection.range(), &text, EditKind::Typing);
        true
    }

    /// Replaces the selection with `text` as one undo step, as pasting does. Returns false
    /// when the filter or the length limit rejected all of it, and nothing changed.
    pub fn paste(&mut self, text: &str) -> bool {
        let Some(text) = self.admit(text) else {
            return false;
        };
        self.replace(self.selection.range(), &text, EditKind::Other);
        true
    }

    /// Deletes the selection, or from the caret to where `movement` leads when nothing is
    /// selected. Returns whether anything was deleted.
    pub fn delete(&mut self, movement: Movement) -> bool {
        let range = if self.selection.is_empty() {
            let caret = self.selection.focus;
            let target = self.target(caret, movement);
            caret.min(target)..caret.max(target)
        } else {
            self.selection.range()
        };
        if range.is_empty() {
            return false;
        }
        let kind = match movement {
            _ if !self.selection.is_empty() => EditKind::Other,
            Movement::Left => EditKind::DeleteBackward,
            Movement::Right => EditKind::DeleteForward,
            _ => EditKind::Other,
        };
        self.replace(range, "", kind);
        true
    }

    /// Removes the selected text and returns it, as cutting does.
    pub fn cut(&mut self) -> Option<String> {
        if self.selection.is_empty() {
            return None;
        }
        let cut = self.selected_text().to_owned();
        self.replace(self.selection.range(), "", EditKind::Other);
        Some(cut)
    }

    /// Undoes the last step. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.restore(previous);
        self.redo.push(current);
        true
    }

    /// Redoes the last undone step. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.restore(next);
        self.undo.push(current);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    // ---- input method composition -----------------------------------------------------

    /// Shows `text` being composed at the caret, replacing any earlier composition. An empty
    /// `text` ends the composition without inserting anything.
    pub fn set_preedit(&mut self, text: &str, cursor: Option<Range<usize>>) {
        if text.is_empty() {
            self.preedit = None;
            return;
        }
        let cursor = cursor.filter(|range| {
            range.start <= range.end
                && range.end <= text.len()
                && text.is_char_boundary(range.start)
                && text.is_char_boundary(range.end)
        });
        self.preedit = Some(Preedit {
            text: text.to_owned(),
            cursor,
        });
    }

    /// Ends the composition and inserts the final `text` as one undo step. Returns whether
    /// anything was inserted.
    pub fn commit(&mut self, text: &str) -> bool {
        self.preedit = None;
        !text.is_empty() && self.paste(text)
    }

    pub fn preedit(&self) -> Option<&Preedit> {
        self.preedit.as_ref()
    }

    /// The text to draw: the content with the composition in place of the selection.
    pub fn display(&self) -> Display {
        let range = self.selection.range();
        match &self.preedit {
            None => {
                let focus = self.to_shown(self.selection.focus);
                Display {
                    text: self.shown_text(),
                    caret: focus,
                    selection: self.to_shown(range.start)..self.to_shown(range.end),
                    preedit: focus..focus,
                }
            }
            Some(preedit) => {
                let mut text = String::with_capacity(self.text.len() + preedit.text.len());
                text.push_str(&self.text[..range.start]);
                text.push_str(&preedit.text);
                text.push_str(&self.text[range.end..]);
                let preedit_range = range.start..range.start + preedit.text.len();
                let (caret, selection) = match &preedit.cursor {
                    Some(cursor) => (
                        range.start + cursor.end,
                        range.start + cursor.start..range.start + cursor.end,
                    ),
                    None => (preedit_range.end, preedit_range.end..preedit_range.end),
                };
                let display = Display {
                    text,
                    caret,
                    selection,
                    preedit: preedit_range,
                };
                match self.mask {
                    None => display,
                    Some(mask) => mask_display(display, mask),
                }
            }
        }
    }

    // ---- internals --------------------------------------------------------------------

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            selection: self.selection,
        }
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.text = snapshot.text;
        self.selection = snapshot.selection;
        self.preedit = None;
        self.last = None;
    }

    fn replace(&mut self, range: Range<usize>, text: &str, kind: EditKind) {
        let merges = kind != EditKind::Other
            && self.last == Some((kind, self.selection.focus))
            && self.selection.is_empty();
        if !merges {
            self.undo.push(self.snapshot());
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.text.replace_range(range.clone(), text);
        let caret = range.start + text.len();
        self.selection = Selection::caret(caret);
        self.last = Some((kind, caret));
    }

    /// What editing may insert in place of the selection: `text` as the rules leave it, or
    /// `None` when they leave nothing of something.
    fn admit(&self, text: &str) -> Option<String> {
        let mut admitted = self.accept(text.to_owned());
        if let Some(filter) = &self.rules.filter {
            admitted = self.accept(filter(&admitted));
        }
        if let Some(max_length) = self.rules.max_length {
            let range = self.selection.range();
            let kept = self.text[..range.start].graphemes(true).count()
                + self.text[range.end..].graphemes(true).count();
            let room = max_length.saturating_sub(kept);
            if let Some((end, _)) = admitted.grapheme_indices(true).nth(room) {
                admitted.truncate(end);
            }
        }
        (!admitted.is_empty() || text.is_empty()).then_some(admitted)
    }

    /// Text as the buffer stores it: line breaks become spaces on a single line.
    fn accept(&self, text: String) -> String {
        if self.multiline || !text.contains(['\n', '\r']) {
            return text;
        }
        text.replace("\r\n", " ").replace(['\n', '\r'], " ")
    }

    /// `offset` limited to the text and moved back to a grapheme boundary.
    fn snap(&self, offset: usize) -> usize {
        let offset = offset.min(self.text.len());
        if self.is_grapheme_boundary(offset) {
            return offset;
        }
        self.previous_grapheme(offset)
    }

    fn is_grapheme_boundary(&self, offset: usize) -> bool {
        if !self.text.is_char_boundary(offset) {
            return false;
        }
        let mut cursor = unicode_segmentation::GraphemeCursor::new(offset, self.text.len(), true);
        cursor.is_boundary(&self.text, 0).unwrap_or(true)
    }

    fn previous_grapheme(&self, offset: usize) -> usize {
        let mut cursor = unicode_segmentation::GraphemeCursor::new(offset, self.text.len(), true);
        cursor
            .prev_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(0)
    }

    fn next_grapheme(&self, offset: usize) -> usize {
        let mut cursor = unicode_segmentation::GraphemeCursor::new(offset, self.text.len(), true);
        cursor
            .next_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(self.text.len())
    }

    fn previous_word_start(&self, offset: usize) -> usize {
        self.text[..offset]
            .split_word_bound_indices()
            .rev()
            .find(|(_, segment)| is_word(segment))
            .map_or(0, |(start, _)| start)
    }

    fn next_word_end(&self, offset: usize) -> usize {
        self.text[offset..]
            .split_word_bound_indices()
            .find(|(_, segment)| is_word(segment))
            .map_or(self.text.len(), |(start, segment)| {
                offset + start + segment.len()
            })
    }
}

/// `display` with every grapheme replaced by `mask`, and its offsets moved to match. The
/// composition is hidden too.
fn mask_display(display: Display, mask: char) -> Display {
    let position = |offset: usize| {
        display.text[..offset.min(display.text.len())]
            .graphemes(true)
            .count()
            * mask.len_utf8()
    };
    Display {
        caret: position(display.caret),
        selection: position(display.selection.start)..position(display.selection.end),
        preedit: position(display.preedit.start)..position(display.preedit.end),
        text: display.text.graphemes(true).map(|_| mask).collect(),
    }
}

/// Whether a word-boundary segment is a word rather than spaces or punctuation.
fn is_word(segment: &str) -> bool {
    segment.chars().any(char::is_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_limit_editing_but_not_what_the_application_sets() {
        let mut buffer = EditBuffer::new("");
        buffer.set_filter(|text| text.chars().filter(char::is_ascii_digit).collect());
        buffer.set_max_length(Some(4));
        assert!(!buffer.insert("a"));
        assert!(!buffer.can_undo(), "a rejected edit leaves no undo step");
        assert!(buffer.paste("1a2b3"));
        assert_eq!(buffer.text(), "123");
        assert!(buffer.paste("456"));
        assert_eq!(buffer.text(), "1234");
        assert!(!buffer.insert("5"));
        // Replacing a selection makes room.
        buffer.select(0, 2);
        assert!(buffer.commit("987"));
        assert_eq!(buffer.text(), "9834");
        buffer.set_text("abcdefgh");
        assert_eq!(buffer.text(), "abcdefgh");
        // Over the limit already, nothing more fits, but deleting works.
        assert!(!buffer.insert("1"));
        assert!(buffer.delete(Movement::Left));
    }

    #[test]
    fn the_length_limit_counts_graphemes() {
        let mut buffer = EditBuffer::new("");
        buffer.set_max_length(Some(2));
        assert!(buffer.paste("e\u{301}👨\u{200d}👩\u{200d}👧x"));
        assert_eq!(buffer.text(), "e\u{301}👨\u{200d}👩\u{200d}👧");
    }

    #[test]
    fn masks_hide_the_text_and_keep_offsets_in_step() {
        let mut buffer = EditBuffer::new("e\u{301} two👍");
        buffer.set_mask(Some('•'));
        let bullet = '•'.len_utf8();
        assert_eq!(buffer.shown_text(), "•".repeat(6));
        assert_eq!(buffer.to_shown(3), bullet);
        assert_eq!(buffer.from_shown(bullet), 3);
        assert_eq!(buffer.from_shown(6 * bullet), buffer.text().len());
        buffer.select(0, 3);
        assert_eq!(buffer.display().selection, 0..bullet);
        // Words are not revealed.
        assert_eq!(buffer.word_at(5), 0..buffer.text().len());
        assert_eq!(buffer.target(buffer.text().len(), Movement::WordLeft), 0);
        buffer.set_preedit("ne", None);
        let display = buffer.display();
        assert!(display.text.chars().all(|c| c == '•'), "{}", display.text);
        assert_eq!(display.preedit, 0..2 * bullet);
        assert!(!format!("{buffer:?}").contains("two"));
        buffer.set_mask(None);
        assert!(format!("{buffer:?}").contains("two"));
    }

    #[test]
    fn movement_follows_graphemes_words_and_paragraphs() {
        // "é" written as e + combining accent is one grapheme of three bytes.
        let mut buffer = EditBuffer::multiline("ae\u{301}b one, two\nnext");
        buffer.move_caret(Movement::Start, false);
        buffer.move_caret(Movement::Right, false);
        buffer.move_caret(Movement::Right, false);
        assert_eq!(buffer.selection(), Selection::caret(4));
        buffer.move_caret(Movement::Left, false);
        assert_eq!(buffer.selection(), Selection::caret(1));

        buffer.move_caret(Movement::WordRight, false);
        assert_eq!(buffer.selection().focus, 5);
        buffer.move_caret(Movement::WordRight, false);
        assert_eq!(&buffer.text()[..buffer.selection().focus], "ae\u{301}b one");
        buffer.move_caret(Movement::WordRight, true);
        assert_eq!(buffer.selected_text(), ", two");
        buffer.move_caret(Movement::WordLeft, false);
        assert_eq!(&buffer.text()[buffer.selection().focus..], "two\nnext");

        buffer.move_caret(Movement::ParagraphEnd, false);
        assert_eq!(&buffer.text()[buffer.selection().focus..], "\nnext");
        buffer.move_caret(Movement::End, false);
        buffer.move_caret(Movement::ParagraphStart, true);
        assert_eq!(buffer.selected_text(), "next");
    }

    #[test]
    fn left_and_right_collapse_a_selection() {
        let mut buffer = EditBuffer::new("hello");
        buffer.select(1, 4);
        buffer.move_caret(Movement::Left, false);
        assert_eq!(buffer.selection(), Selection::caret(1));
        buffer.select(4, 1);
        buffer.move_caret(Movement::Right, false);
        assert_eq!(buffer.selection(), Selection::caret(4));
    }

    #[test]
    fn offsets_are_snapped_to_graphemes_and_the_text() {
        let mut buffer = EditBuffer::new("ae\u{301}");
        buffer.select(2, 99);
        assert_eq!(
            buffer.selection(),
            Selection {
                anchor: 1,
                focus: 4
            }
        );
    }

    #[test]
    fn typing_merges_into_word_sized_undo_steps() {
        let mut buffer = EditBuffer::new("");
        for character in ["h", "i", " ", "y", "o", "u"] {
            buffer.insert(character);
        }
        assert_eq!(buffer.text(), "hi you");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "hi");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "");
        assert!(!buffer.undo());
        assert!(buffer.redo());
        assert!(buffer.redo());
        assert_eq!(buffer.text(), "hi you");
        assert!(!buffer.redo());
    }

    #[test]
    fn moving_the_caret_or_pasting_starts_a_new_undo_step() {
        let mut buffer = EditBuffer::new("");
        buffer.insert("a");
        buffer.insert("b");
        buffer.move_caret(Movement::Left, false);
        buffer.insert("c");
        buffer.paste("XY");
        assert_eq!(buffer.text(), "acXYb");
        buffer.undo();
        assert_eq!(buffer.text(), "acb");
        buffer.undo();
        assert_eq!(buffer.text(), "ab");
        // A new edit after undoing clears what could be redone.
        buffer.insert("z");
        assert!(!buffer.can_redo());
    }

    #[test]
    fn deleting_by_grapheme_word_and_selection() {
        let mut buffer = EditBuffer::new("one two three");
        assert!(buffer.delete(Movement::WordLeft));
        assert_eq!(buffer.text(), "one two ");
        assert!(buffer.delete(Movement::Left));
        assert!(buffer.delete(Movement::Left));
        assert_eq!(buffer.text(), "one tw");
        buffer.undo();
        // Consecutive backspaces are one step.
        assert_eq!(buffer.text(), "one two ");
        buffer.select(0, 4);
        assert!(buffer.delete(Movement::Right));
        assert_eq!(buffer.text(), "two ");
        buffer.move_caret(Movement::End, false);
        assert!(!buffer.delete(Movement::Right));
    }

    #[test]
    fn cut_returns_the_selection() {
        let mut buffer = EditBuffer::new("copy me");
        assert_eq!(buffer.cut(), None);
        buffer.select(5, 7);
        assert_eq!(buffer.cut().as_deref(), Some("me"));
        assert_eq!(buffer.text(), "copy ");
    }

    #[test]
    fn single_line_buffers_turn_line_breaks_into_spaces() {
        let mut buffer = EditBuffer::new("a\nb");
        assert_eq!(buffer.text(), "a b");
        buffer.paste("c\r\nd");
        assert_eq!(buffer.text(), "a bc d");
        let mut multi = EditBuffer::multiline("a\nb");
        multi.insert("\n");
        assert_eq!(multi.text(), "a\nb\n");
    }

    #[test]
    fn words_and_paragraphs_for_double_and_triple_clicks() {
        let buffer = EditBuffer::multiline("hello world\r\nnext line");
        assert_eq!(buffer.word_at(2), 0..5);
        assert_eq!(buffer.word_at(5), 0..5);
        assert_eq!(buffer.word_at(7), 6..11);
        assert_eq!(buffer.paragraph_range(3), 0..11);
        assert_eq!(buffer.paragraph_range(15), 13..22);
    }

    #[test]
    fn composition_is_shown_at_the_caret_and_committed_once() {
        let mut buffer = EditBuffer::new("ab");
        buffer.select(1, 1);
        buffer.set_preedit("にほ", Some(3..3));
        let display = buffer.display();
        assert_eq!(display.text, "aにほb");
        assert_eq!(display.preedit, 1..7);
        assert_eq!(display.caret, 4);
        // The content does not change while composing.
        assert_eq!(buffer.text(), "ab");
        buffer.set_preedit("x", Some(5..9));
        assert_eq!(buffer.preedit().and_then(|p| p.cursor.clone()), None);
        buffer.commit("日本");
        assert_eq!(buffer.text(), "a日本b");
        assert_eq!(buffer.preedit(), None);
        buffer.undo();
        assert_eq!(buffer.text(), "ab");
        buffer.set_preedit("z", None);
        buffer.set_preedit("", None);
        assert_eq!(buffer.display().text, "ab");
    }

    #[test]
    fn setting_the_text_clears_the_history() {
        let mut buffer = EditBuffer::new("a");
        buffer.insert("b");
        buffer.set_text("new");
        assert!(!buffer.can_undo());
        assert_eq!(buffer.selection(), Selection::caret(3));
    }
}
