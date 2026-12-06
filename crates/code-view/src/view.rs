//! The code view element.

use crate::{
    document::{Document, Selection, TextPos},
    highlight::{Highlighter, TokenKind, split_by_line, token_color},
};
use std::{cell::RefCell, ops::Range, rc::Rc};
use vitral_core::{Color, Edges, Point, Rect};
use vitral_layout::{Align, Inset, Justify, Length};
use vitral_reactive::{Memo, Signal, effect, memo, signal, untrack};
use vitral_theme::Theme;
use vitral_view::{
    ClipboardError, Control, ControlCx, ControlEvent, Element, FocusHandle, ItemHeight, Key,
    KeyEvent, NamedKey, Propagation, Role, ScrollHandle, Semantics, View, canvas, column,
    container, dynamic, empty, row, text, use_clipboard, use_theme, virtual_list,
};

/// The text a code view shows: fixed, or read from signals.
pub struct CodeText(Rc<dyn Fn() -> Rc<str>>);

impl From<&str> for CodeText {
    fn from(text: &str) -> Self {
        let text: Rc<str> = Rc::from(text);
        Self(Rc::new(move || text.clone()))
    }
}

impl From<String> for CodeText {
    fn from(text: String) -> Self {
        Self::from(text.as_str())
    }
}

impl From<Rc<str>> for CodeText {
    fn from(text: Rc<str>) -> Self {
        Self(Rc::new(move || text.clone()))
    }
}

impl From<Signal<String>> for CodeText {
    fn from(text: Signal<String>) -> Self {
        Self(Rc::new(move || text.with(|text| Rc::from(text.as_str()))))
    }
}

impl<F: Fn() -> String + 'static> From<F> for CodeText {
    fn from(text: F) -> Self {
        Self(Rc::new(move || Rc::from(text())))
    }
}

/// A stretch of text marked with a background, such as a search match or a line with an
/// error.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decoration {
    pub start: TextPos,
    pub end: TextPos,
    /// The background; the theme's warning color, faded, by default.
    pub color: Option<Color>,
}

impl Decoration {
    pub fn new(start: TextPos, end: TextPos) -> Self {
        Self {
            start,
            end,
            color: None,
        }
    }

    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Controls a code view from the application: scrolls it and reads or sets its selection.
/// Create one, pass it to [`CodeView::handle`] and keep a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeViewHandle {
    selection: Signal<Selection>,
    scroll: ScrollHandle,
    document: Signal<Option<Rc<Document>>>,
    line_height: Signal<f32>,
}

impl CodeViewHandle {
    pub fn new() -> Self {
        Self {
            selection: signal(Selection::default()),
            scroll: ScrollHandle::new(),
            document: signal(None),
            line_height: signal(20.0),
        }
    }

    /// The selection. Reactive.
    pub fn selection(self) -> Selection {
        self.selection.get()
    }

    /// Selects `selection`, kept inside the text, and scrolls to its end.
    pub fn select(self, selection: Selection) {
        let selection = match self.document.get_untracked() {
            Some(document) => Selection::new(
                document.clamp(selection.anchor),
                document.clamp(selection.focus),
            ),
            None => selection,
        };
        self.selection.set(selection);
        self.scroll_to_line(selection.focus.line);
    }

    /// The selected text, with its original line breaks. Reactive.
    pub fn selected_text(self) -> String {
        let selection = self.selection.get();
        self.document.with(|document| {
            document
                .as_ref()
                .map(|document| document.selected(selection).to_owned())
                .unwrap_or_default()
        })
    }

    /// Scrolls so that `line`, from 0, is in view.
    pub fn scroll_to_line(self, line: usize) {
        let height = self.line_height.get_untracked();
        self.scroll
            .scroll_into_view(Rect::new(0.0, line as f32 * height, 0.0, height));
    }

    /// The scroll position of the view.
    pub fn scroll(self) -> ScrollHandle {
        self.scroll
    }
}

impl Default for CodeViewHandle {
    fn default() -> Self {
        Self::new()
    }
}

type TokenColors = Rc<dyn Fn(TokenKind, &Theme) -> Color>;
/// The tokens of every line, with ranges within the line.
type LineTokens = Memo<Rc<Vec<Vec<(Range<usize>, TokenKind)>>>>;
type ErrorHandler = Rc<RefCell<Option<Box<dyn FnMut(ClipboardError)>>>>;

/// A read-only view of code or other monospaced text, with line numbers. Only the lines
/// in view are built, so it shows texts of any length.
///
/// The text can be selected with the mouse (double-click for a word, triple-click for a
/// line) and the keyboard (arrows, Home, End, PageUp and PageDown, with Shift to extend,
/// and Mod+A for everything), and copied with Mod+C. Colors come from a [`Highlighter`].
/// Name it with [`CodeView::accessible_label`].
///
/// Each character takes one cell of the monospaced font and tabs fill to the next stop;
/// characters that the font draws wider, such as many East Asian ones, are not measured.
///
/// ```
/// use vitral_code_view::{KeywordHighlighter, code_view};
///
/// let view = code_view("fn main() {\n    println!(\"hello\");\n}")
///     .highlighter(KeywordHighlighter::new(["fn"]).line_comment("//"))
///     .accessible_label("main.rs");
/// ```
pub fn code_view(text: impl Into<CodeText>) -> CodeView {
    CodeView {
        text: text.into(),
        highlighter: None,
        line_numbers: true,
        tab_width: 4,
        decorations: None,
        handle: None,
        label: None,
        token_colors: None,
        on_error: None,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct CodeView {
    text: CodeText,
    highlighter: Option<Rc<dyn Highlighter>>,
    line_numbers: bool,
    tab_width: usize,
    decorations: Option<Rc<dyn Fn() -> Vec<Decoration>>>,
    handle: Option<CodeViewHandle>,
    label: Option<String>,
    token_colors: Option<TokenColors>,
    on_error: Option<Box<dyn FnMut(ClipboardError)>>,
}

impl CodeView {
    /// Colors the text with `highlighter`. Without one, it is plain.
    pub fn highlighter(mut self, highlighter: impl Highlighter) -> Self {
        self.highlighter = Some(Rc::new(highlighter));
        self
    }

    /// Shows or hides the line numbers; shown by default.
    pub fn line_numbers(mut self, show: bool) -> Self {
        self.line_numbers = show;
        self
    }

    /// How many columns a tab stop spans; 4 by default.
    pub fn tab_width(mut self, width: usize) -> Self {
        self.tab_width = width.max(1);
        self
    }

    /// Marks stretches of text, such as search matches. The closure may read signals.
    pub fn decorations(mut self, decorations: impl Fn() -> Vec<Decoration> + 'static) -> Self {
        self.decorations = Some(Rc::new(decorations));
        self
    }

    pub fn handle(mut self, handle: CodeViewHandle) -> Self {
        self.handle = Some(handle);
        self
    }

    /// The name assistive technologies give the view, such as the file's name.
    pub fn accessible_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The color of each kind of token, instead of [`token_color`].
    pub fn token_colors(mut self, colors: impl Fn(TokenKind, &Theme) -> Color + 'static) -> Self {
        self.token_colors = Some(Rc::new(colors));
        self
    }

    /// Runs when copying fails, with the reason.
    pub fn on_error(mut self, handler: impl FnMut(ClipboardError) + 'static) -> Self {
        self.on_error = Some(Box::new(handler));
        self
    }
}

impl View for CodeView {
    fn into_element(self) -> Element {
        untrack(move || build(self))
    }
}

/// Space between the line numbers and the text, and after the text, in cells.
const GUTTER_GAP: f32 = 2.0;
const END_GAP: f32 = 2.0;

/// What the rows and the input share.
#[derive(Clone, Copy)]
struct Shared {
    document: Memo<Rc<Document>>,
    selection: Signal<Selection>,
    /// The width of one cell of the monospaced font, measured as it is drawn.
    cell: Signal<f32>,
    line_height: Memo<f32>,
    /// Where the text starts, after the line numbers.
    text_left: Memo<f32>,
    /// The width of every row: the widest line and some room after it.
    row_width: Memo<f32>,
    focused: FocusHandle,
    scroll: ScrollHandle,
}

impl Shared {
    fn x_of(self, line: usize, column: usize) -> f32 {
        let cells = self
            .document
            .with(|document| document.display_column(line, column));
        cells as f32 * self.cell.get()
    }

    /// The text position under `point`, in the view's content.
    fn position_at(self, point: Point) -> TextPos {
        let height = self.line_height.get_untracked();
        let document = self.document.get_untracked();
        let line = ((point.y / height).floor().max(0.0) as usize).min(document.line_count() - 1);
        let cell = self.cell.get_untracked().max(1.0);
        let cells = (point.x - self.text_left.get_untracked()) / cell;
        TextPos::new(line, document.column_at(line, cells))
    }

    /// Scrolls the line of `at` and its column into view.
    fn reveal(self, at: TextPos) {
        let height = self.line_height.get_untracked();
        let x = untrack(|| self.x_of(at.line, at.column)) + self.text_left.get_untracked();
        let cell = self.cell.get_untracked();
        self.scroll.scroll_into_view(Rect::new(
            (x - cell * 2.0).max(0.0),
            at.line as f32 * height,
            cell * 4.0,
            height,
        ));
    }
}

fn build(view: CodeView) -> Element {
    let CodeView {
        text: source,
        highlighter,
        line_numbers,
        tab_width,
        decorations,
        handle,
        label,
        token_colors,
        on_error,
    } = view;
    let theme = use_theme();
    let handle = handle.unwrap_or_default();
    let read = source.0;
    let document: Memo<Rc<Document>> = memo(move || Rc::new(Document::new(read(), tab_width)));
    let tokens: LineTokens = memo(move || {
        let document = document.get();
        let lines: Vec<Range<usize>> = (0..document.line_count())
            .map(|line| document.line_range(line))
            .collect();
        let found = highlighter
            .as_ref()
            .map(|highlighter| highlighter.highlight(document.text()))
            .unwrap_or_default();
        Rc::new(split_by_line(&found, &lines))
    });
    let style = memo(move || theme.with(|theme| theme.typography.code.clone()));
    let line_height = memo(move || style.with(|style| style.line_height_px().ceil()));
    let cell = signal(style.with_untracked(|style| style.size * 0.6));
    let digits = memo(move || document.with(|document| document.line_count().to_string().len()));
    let text_left = memo(move || {
        if line_numbers {
            (digits.get() as f32 + GUTTER_GAP) * cell.get()
        } else {
            cell.get() / 2.0
        }
    });
    let widest = memo(move || document.with(|document| document.widest()));
    let row_width = memo(move || text_left.get() + (widest.get() as f32 + END_GAP) * cell.get());
    let shared = Shared {
        document,
        selection: handle.selection,
        cell,
        line_height,
        text_left,
        row_width,
        focused: FocusHandle::new(),
        scroll: handle.scroll,
    };
    // The handle sees the text and the line height; the selection stays inside the text.
    effect(move || {
        let current = document.get();
        handle.document.set(Some(current.clone()));
        let selection = untrack(|| handle.selection.get());
        let kept = Selection::new(
            current.clamp(selection.anchor),
            current.clamp(selection.focus),
        );
        if kept != selection {
            handle.selection.set(kept);
        }
    });
    effect(move || handle.line_height.set(line_height.get()));
    let colors: TokenColors = token_colors.unwrap_or_else(|| Rc::new(token_color));
    let decorations: Memo<Vec<Decoration>> = memo(move || {
        decorations
            .as_ref()
            .map(|decorations| decorations())
            .unwrap_or_default()
    });

    // Measures a cell of the monospaced font as it is drawn: ten of them, over a canvas
    // that reports their size.
    let measure = container((
        text("0000000000").text_style(move || style.get()),
        canvas(move |_, area| {
            let width = area.width / 10.0;
            if width > 0.0 && (cell.get_untracked() - width).abs() > 0.01 {
                cell.set(width);
            }
        })
        .absolute(Inset {
            top: Some(0.0),
            left: Some(0.0),
            right: Some(0.0),
            bottom: Some(0.0),
        }),
    ))
    .absolute(Inset {
        top: Some(0.0),
        left: Some(0.0),
        ..Inset::default()
    })
    .opacity(0.0)
    .semantics_hidden();

    let rows = virtual_list(
        move || document.with(|document| document.line_count()),
        ItemHeight::variable(move |_| line_height.get()),
        move |index| {
            line_row(
                index,
                shared,
                tokens,
                decorations,
                style,
                colors.clone(),
                line_numbers,
            )
        },
    )
    .handle(handle.scroll)
    .horizontal_scroll()
    .into_element()
    .grow(1.0)
    .min_height(Length::Px(0.0));

    let copy = {
        let on_error: ErrorHandler = Rc::new(RefCell::new(on_error));
        let clipboard = use_clipboard();
        move || {
            let selection = shared.selection.get_untracked();
            if selection.is_empty() {
                return;
            }
            let text = document.with_untracked(|document| document.selected(selection).to_owned());
            if let Err(error) = clipboard.write_text(&text)
                && let Some(handler) = on_error.borrow_mut().as_mut()
            {
                handler(error);
            }
        }
    };
    let semantics = Semantics::new(Role::Document);
    let semantics = match label {
        Some(label) => semantics.label(label),
        None => semantics,
    };
    column((measure, rows))
        .min_width(Length::Px(0.0))
        .focus(shared.focused)
        .semantics(semantics)
        .control(Pointing { shared })
        .on_key_down(move |event| keys(event, shared, &copy))
        .cursor(vitral_view::CursorIcon::Text)
        .background(move || theme.with(|theme| theme.colors.surface))
        .clip()
}

/// One line: its number, the marks behind it and its text in tokens.
fn line_row(
    index: usize,
    shared: Shared,
    tokens: LineTokens,
    decorations: Memo<Vec<Decoration>>,
    style: Memo<vitral_text::TextStyle>,
    colors: TokenColors,
    line_numbers: bool,
) -> Element {
    let theme = use_theme();
    let Shared {
        document,
        selection,
        cell,
        line_height,
        text_left,
        row_width,
        focused,
        ..
    } = shared;
    let number = line_numbers.then(|| {
        container(
            text((index + 1).to_string())
                .text_style(move || style.get())
                .color(move || theme.with(|theme| theme.colors.muted_text)),
        )
        .absolute(Inset {
            top: Some(0.0),
            left: Some(0.0),
            ..Inset::default()
        })
        .width(move || Length::Px(text_left.get() - GUTTER_GAP * cell.get() / 2.0))
        .justify(Justify::End)
        .align_items(Align::End)
        .semantics_hidden()
    });
    // A stretch of the line from `from` to `to`, in characters; `to` past the end covers
    // the line break.
    let band = move |from: usize, to: usize, past_end: bool| {
        let left = shared.x_of(index, from);
        let right = shared.x_of(index, to) + if past_end { cell.get() } else { 0.0 };
        (left, (right - left).max(0.0))
    };
    let selected = memo(move || {
        let (start, end) = selection.get().ordered();
        if start == end || index < start.line || index > end.line {
            return None;
        }
        let length = document.with(|document| document.line_chars(index));
        let from = if index == start.line { start.column } else { 0 };
        let (to, past_end) = if index == end.line {
            (end.column, false)
        } else {
            (length, true)
        };
        Some(band(from, to, past_end))
    });
    let marks = dynamic(move || {
        let theme = theme.get();
        let mut marks: Vec<Element> = decorations.with(|decorations| {
            decorations
                .iter()
                .filter_map(|decoration| {
                    let (start, end) = Selection::new(decoration.start, decoration.end).ordered();
                    if index < start.line || index > end.line {
                        return None;
                    }
                    let length = document.with(|document| document.line_chars(index));
                    let from = if index == start.line { start.column } else { 0 };
                    let to = if index == end.line {
                        end.column
                    } else {
                        length
                    };
                    let (left, width) = band(from, to, false);
                    let color = decoration
                        .color
                        .unwrap_or_else(|| theme.colors.warning.with_alpha(0.3));
                    Some(fill(left, width, color))
                })
                .collect()
        });
        if let Some((left, width)) = selected.get() {
            marks.push(fill(left, width, theme.colors.selection));
        }
        let caret = selection.get().focus;
        if caret.line == index && focused.is_focused() {
            let left = shared.x_of(index, caret.column);
            marks.push(fill(left, 1.5, theme.colors.text));
        }
        container(marks).absolute(Inset {
            top: Some(0.0),
            left: Some(0.0),
            bottom: Some(0.0),
            right: Some(0.0),
        })
    });
    let words = dynamic(move || {
        let segments = document.with(|document| {
            tokens.with(|tokens| {
                segments(
                    document,
                    index,
                    tokens.get(index).map(Vec::as_slice).unwrap_or(&[]),
                )
            })
        });
        let colors = colors.clone();
        row(segments
            .into_iter()
            .map(|(shown, kind)| {
                let colors = colors.clone();
                text(shown)
                    .text_style(move || style.get())
                    .color(move || theme.with(|theme| colors(kind, theme)))
            })
            .collect::<Vec<_>>())
    });
    let body = container((marks, words))
        .absolute(Inset {
            top: Some(0.0),
            bottom: Some(0.0),
            left: Some(0.0),
            right: Some(0.0),
        })
        .padding(move || Edges {
            left: text_left.get(),
            ..Edges::default()
        });
    container((number.unwrap_or_else(empty), body))
        .height(move || Length::Px(line_height.get()))
        .min_width(move || Length::Px(row_width.get()))
}

/// A filled band at `left`, `width` wide, the height of the line.
fn fill(left: f32, width: f32, color: Color) -> Element {
    empty()
        .absolute(Inset {
            top: Some(0.0),
            bottom: Some(0.0),
            left: Some(left),
            right: None,
        })
        .width(Length::Px(width))
        .background(color)
}

/// The text of `line` in pieces of one kind, with tabs shown as spaces.
fn segments(
    document: &Document,
    line: usize,
    tokens: &[(Range<usize>, TokenKind)],
) -> Vec<(String, TokenKind)> {
    let text = document.line(line);
    let mut pieces: Vec<(Range<usize>, TokenKind)> = Vec::new();
    let mut at = 0;
    for (range, kind) in tokens {
        let start = range.start.clamp(at, text.len());
        let end = range.end.clamp(start, text.len());
        if start > at {
            pieces.push((at..start, TokenKind::Plain));
        }
        if end > start {
            pieces.push((start..end, *kind));
        }
        at = end;
    }
    if at < text.len() {
        pieces.push((at..text.len(), TokenKind::Plain));
    }
    let mut cells = 0;
    pieces
        .into_iter()
        .filter(|(range, _)| text.is_char_boundary(range.start) && text.is_char_boundary(range.end))
        .map(|(range, kind)| {
            let mut shown = String::new();
            for character in text[range].chars() {
                if character == '\t' {
                    let width = document.tab_cells(cells);
                    shown.extend(std::iter::repeat_n(' ', width));
                    cells += width;
                } else {
                    shown.push(character);
                    cells += 1;
                }
            }
            (shown, kind)
        })
        .collect()
}

/// Pointing selects: a press places the caret, a drag extends it, a double press selects
/// a word and a triple press a line.
struct Pointing {
    shared: Shared,
}

impl Pointing {
    /// `position` in the content, scrolled.
    fn content_point(&self, cx: &ControlCx<'_>, position: Point) -> Option<Point> {
        let rect = cx.rect()?;
        let offset = self.shared.scroll.offset();
        Some(Point::new(
            position.x - rect.origin.x + offset.x,
            position.y - rect.origin.y + offset.y,
        ))
    }
}

impl Control for Pointing {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        let shared = self.shared;
        match event {
            ControlEvent::PointerDown(pointer) => {
                let Some(point) = self.content_point(cx, pointer.position) else {
                    return Propagation::Continue;
                };
                cx.capture_pointer();
                cx.focus(false);
                let at = shared.position_at(point);
                let selection =
                    shared
                        .document
                        .with_untracked(|document| match pointer.click_count {
                            2 => document.word_at(at),
                            count if count >= 3 => document.whole_line(at.line),
                            _ => Selection::caret(at),
                        });
                shared.selection.set(selection);
                Propagation::Stop
            }
            ControlEvent::PointerDrag(pointer) => {
                if let Some(point) = self.content_point(cx, pointer.position) {
                    let at = shared.position_at(point);
                    let anchor = shared.selection.get_untracked().anchor;
                    shared.selection.set(Selection::new(anchor, at));
                    shared.reveal(at);
                }
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

/// The keyboard moves the caret, extends the selection with Shift and copies.
fn keys(event: &KeyEvent, shared: Shared, copy: &impl Fn()) -> Propagation {
    let modifiers = event.modifiers;
    let command = modifiers.control || modifiers.meta;
    if let Key::Character(character) = &event.key
        && command
    {
        match character.to_lowercase().as_str() {
            "a" => {
                let end = shared.document.with_untracked(|document| document.end());
                shared
                    .selection
                    .set(Selection::new(TextPos::default(), end));
                return Propagation::Stop;
            }
            "c" => {
                copy();
                return Propagation::Stop;
            }
            _ => return Propagation::Continue,
        }
    }
    let Key::Named(key) = &event.key else {
        return Propagation::Continue;
    };
    let current = shared.selection.get_untracked();
    if *key == NamedKey::Escape {
        if current.is_empty() {
            return Propagation::Continue;
        }
        shared.selection.set(Selection::caret(current.focus));
        return Propagation::Stop;
    }
    let document = shared.document.get_untracked();
    let caret = current.focus;
    let page = {
        let viewport = shared.scroll.metrics().viewport.height;
        ((viewport / shared.line_height.get_untracked()).floor() as usize).max(1)
    };
    // Up and down keep the caret's column on screen.
    let vertical = |line: usize| {
        let cells = document.display_column(caret.line, caret.column) as f32;
        TextPos::new(line, document.column_at(line, cells))
    };
    let last = document.line_count() - 1;
    let target = match key {
        NamedKey::ArrowLeft if !modifiers.shift && !current.is_empty() => current.ordered().0,
        NamedKey::ArrowRight if !modifiers.shift && !current.is_empty() => current.ordered().1,
        NamedKey::ArrowLeft if caret.column > 0 => TextPos::new(caret.line, caret.column - 1),
        NamedKey::ArrowLeft if caret.line > 0 => {
            TextPos::new(caret.line - 1, document.line_chars(caret.line - 1))
        }
        NamedKey::ArrowLeft => caret,
        NamedKey::ArrowRight if caret.column < document.line_chars(caret.line) => {
            TextPos::new(caret.line, caret.column + 1)
        }
        NamedKey::ArrowRight if caret.line < last => TextPos::new(caret.line + 1, 0),
        NamedKey::ArrowRight => caret,
        NamedKey::ArrowUp if caret.line > 0 => vertical(caret.line - 1),
        NamedKey::ArrowUp => TextPos::new(0, 0),
        NamedKey::ArrowDown if caret.line < last => vertical(caret.line + 1),
        NamedKey::ArrowDown => document.end(),
        NamedKey::PageUp => vertical(caret.line.saturating_sub(page)),
        NamedKey::PageDown => vertical((caret.line + page).min(last)),
        NamedKey::Home if command => TextPos::default(),
        NamedKey::End if command => document.end(),
        NamedKey::Home => TextPos::new(caret.line, 0),
        NamedKey::End => TextPos::new(caret.line, document.line_chars(caret.line)),
        _ => return Propagation::Continue,
    };
    let next = if modifiers.shift {
        Selection::new(current.anchor, target)
    } else {
        Selection::caret(target)
    };
    shared.selection.set(next);
    shared.reveal(target);
    Propagation::Stop
}
