//! Editable text elements: editing actions, typing, input methods, mouse selection,
//! measuring and painting.

use super::{
    ElementId, ViewError,
    node::{Drag, EditorState, Inner, NodeKind, SelectUnit, Shared, set_later, settle},
};
use crate::{
    action::{CaretMove, DeleteTarget, EditAction},
    semantics::{TextCharacter, TextLine},
};
use std::ops::Range;
use vitral_core::{Color, Point, Rect, Size};
use vitral_render::{BoxPaint, Scene};
use vitral_text::{CharacterBox, Display, Movement, TextLayout, TextSystem};

/// How wide the caret is drawn.
const CARET_WIDTH: f32 = 1.5;

/// The shaped display text of an editor and where it is drawn.
pub(crate) struct EditorGeometry {
    pub layout: TextLayout,
    pub display: Display,
    /// Where the layout's top-left corner is, in window coordinates.
    pub origin: Point,
    /// The area the text is drawn in.
    pub content: Rect,
}

fn wrap_width(editor: &EditorState, content: Rect) -> Option<f32> {
    // A little slack so rounding never wraps text that was measured on one line.
    editor
        .buffer
        .is_multiline()
        .then_some(content.size.width + 0.5)
}

pub(crate) fn geometry(inner: &Inner, id: ElementId) -> Option<EditorGeometry> {
    let node = inner.nodes.get(id)?;
    let editor = node.editor()?;
    let rect = inner.layout.rect(id)?;
    let content = rect.inset(node.layout.padding);
    let display = editor.buffer.display();
    let layout =
        inner
            .text
            .borrow_mut()
            .layout(&display.text, &editor.style, wrap_width(editor, content));
    Some(EditorGeometry {
        layout,
        display,
        origin: Point::new(content.origin.x - editor.scroll_x, content.origin.y),
        content,
    })
}

/// The visual lines of an editor's content as shown, without a composition, for assistive
/// technologies.
pub(crate) fn text_lines(inner: &Inner, id: ElementId) -> Vec<TextLine> {
    let Some(node) = inner.nodes.get(id) else {
        return Vec::new();
    };
    let (Some(editor), Some(rect)) = (node.editor(), inner.layout.rect(id)) else {
        return Vec::new();
    };
    let content = rect.inset(node.layout.padding);
    let shown = editor.buffer.shown_text();
    let layout = inner
        .text
        .borrow_mut()
        .layout(&shown, &editor.style, wrap_width(editor, content));
    let left = content.origin.x - editor.scroll_x;
    layout
        .line_boxes(&shown)
        .into_iter()
        .map(|line| {
            let right = line
                .characters
                .iter()
                .map(|character| character.x + character.width)
                .fold(0.0_f32, f32::max);
            let words = if editor.buffer.is_masked() {
                Vec::new()
            } else {
                word_starts(&shown, &line.range, &line.characters)
            };
            TextLine {
                bounds: Rect::new(left, content.origin.y + line.top, right, line.height),
                characters: line
                    .characters
                    .iter()
                    .map(|character| TextCharacter {
                        length: character.length,
                        x: character.x,
                        width: character.width,
                    })
                    .collect(),
                word_starts: words,
                range: line.range,
            }
        })
        .collect()
}

/// The indices of the characters of a line that start a word: a letter or digit after
/// something else.
fn word_starts(text: &str, range: &Range<usize>, characters: &[CharacterBox]) -> Vec<usize> {
    let word = |text: &str| text.chars().next().is_some_and(char::is_alphanumeric);
    let mut offset = range.start;
    let mut starts = Vec::new();
    for (index, character) in characters.iter().enumerate() {
        let end = offset + character.length;
        let after_word = text[..offset]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        if word(&text[offset..end]) && !after_word {
            starts.push(index);
        }
        offset = end;
    }
    starts
}

/// The size an editor's content needs, for layout. At least one line tall, with room for
/// the caret at the end.
pub(crate) fn measure(text: &mut TextSystem, editor: &EditorState, max_width: Option<f32>) -> Size {
    let display = editor.buffer.display();
    let width = if editor.buffer.is_multiline() {
        max_width
    } else {
        None
    };
    let mut measured = text.measure(&display.text, &editor.style, width);
    if display.text.is_empty() && !editor.placeholder.is_empty() {
        // Room for the hint shown in place of the text.
        let hint = text.measure(&editor.placeholder, &editor.style, width);
        measured = Size::new(hint.width, hint.height);
    }
    Size::new(
        (measured.width + CARET_WIDTH).ceil(),
        measured.height.max(editor.style.line_height_px()).ceil(),
    )
}

/// Records an edit: a new layout, the new value for the signal and the caret to reveal.
fn edited(inner: &mut Inner, id: ElementId, text_changed: bool) {
    let now = inner.now();
    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut()) else {
        return;
    };
    editor.activity = now;
    let value = editor.value;
    let text = editor.buffer.text().to_owned();
    let on_change = editor.on_change.clone();
    if text_changed {
        inner.defer(set_later(value, text.clone()));
        if let Some(on_change) = on_change {
            // After the signal holds the new text. A handler that changes the text itself
            // is not called again while running.
            inner.defer(move || {
                if let Ok(mut on_change) = on_change.try_borrow_mut() {
                    on_change(&text);
                }
            });
        }
        inner.layout.mark_dirty(id);
        inner.needs_layout = true;
    }
    inner.needs_paint = true;
    inner.reveal_caret = Some(id);
}

fn caret_move(movement: CaretMove) -> Option<Movement> {
    Some(match movement {
        CaretMove::Left => Movement::Left,
        CaretMove::Right => Movement::Right,
        CaretMove::WordLeft => Movement::WordLeft,
        CaretMove::WordRight => Movement::WordRight,
        CaretMove::DocumentStart => Movement::Start,
        CaretMove::DocumentEnd => Movement::End,
        _ => return None,
    })
}

/// The offset a movement that needs the layout leads to: up, down, by page, or to the ends
/// of the visual line.
fn layout_target(inner: &mut Inner, id: ElementId, movement: CaretMove) -> Option<usize> {
    let geometry = geometry(inner, id)?;
    let editor = inner.nodes.get_mut(id)?.editor_mut()?;
    // The layout shows the text as displayed, which a mask changes.
    let focus = editor.buffer.to_shown(editor.buffer.selection().focus);
    let layout = &geometry.layout;
    let caret = layout.caret_rect(focus);
    let x = *editor.preferred_x.get_or_insert(caret.origin.x);
    let text_len = geometry.display.text.len();
    let lines = |count: usize, up: bool| {
        let mut offset = focus;
        for _ in 0..count.max(1) {
            let next = if up {
                layout.offset_above(offset, x)
            } else {
                layout.offset_below(offset, x)
            };
            match next {
                Some(next) => offset = next,
                // Past the first or last line: to the start or end.
                None => return if up { 0 } else { text_len },
            }
        }
        offset
    };
    let page = ((geometry.content.size.height / layout.line_height()).floor() as usize).max(1);
    let target = match movement {
        CaretMove::Up => lines(1, true),
        CaretMove::Down => lines(1, false),
        CaretMove::PageUp => lines(page, true),
        CaretMove::PageDown => lines(page, false),
        CaretMove::LineStart => {
            editor.preferred_x = None;
            layout.line_range(focus).start
        }
        CaretMove::LineEnd => {
            editor.preferred_x = None;
            layout.line_range(focus).end
        }
        _ => return None,
    };
    Some(editor.buffer.from_shown(target))
}

/// Runs an editing action on an editor. Returns false when the element is not an editor.
pub(crate) fn handle_action(tree: &Shared, id: ElementId, action: EditAction) -> bool {
    let mut inner = tree.borrow_mut();
    let Some(editor) = inner.nodes.get(id).and_then(|node| node.editor()) else {
        return false;
    };
    // While an input method composes text, it owns the keyboard.
    if editor.buffer.preedit().is_some() {
        return true;
    }
    let read_only = editor.read_only;
    let multiline = editor.buffer.is_multiline();
    let claimed = !multiline
        && inner
            .nodes
            .get(id)
            .and_then(|node| node.control.as_ref())
            .is_some_and(|control| control.claims_vertical_keys());
    match action {
        EditAction::Move(movement) | EditAction::Select(movement) => {
            let extend = matches!(action, EditAction::Select(_));
            let vertical = matches!(
                movement,
                CaretMove::Up | CaretMove::Down | CaretMove::PageUp | CaretMove::PageDown
            );
            if claimed && vertical && !extend {
                return false;
            }
            let target = match caret_move(movement) {
                Some(simple) => {
                    let editor = editor_mut(&mut inner, id);
                    editor.buffer.move_caret(simple, extend);
                    None
                }
                None => layout_target(&mut inner, id, movement),
            };
            let editor = editor_mut(&mut inner, id);
            if let Some(target) = target {
                editor.buffer.move_caret_to(target, extend);
            }
            if !vertical {
                editor.preferred_x = None;
            }
            edited(&mut inner, id, false);
        }
        EditAction::Delete(target) => {
            if read_only {
                return true;
            }
            let line = match target {
                DeleteTarget::ToLineStart => Some(CaretMove::LineStart),
                DeleteTarget::ToLineEnd => Some(CaretMove::LineEnd),
                _ => None,
            };
            let line_target = line.and_then(|line| layout_target(&mut inner, id, line));
            let editor = editor_mut(&mut inner, id);
            editor.preferred_x = None;
            let changed = match (target, line_target) {
                (DeleteTarget::Backward, _) => editor.buffer.delete(Movement::Left),
                (DeleteTarget::Forward, _) => editor.buffer.delete(Movement::Right),
                (DeleteTarget::WordBackward, _) => editor.buffer.delete(Movement::WordLeft),
                (DeleteTarget::WordForward, _) => editor.buffer.delete(Movement::WordRight),
                (_, Some(line_target)) => {
                    if editor.buffer.selection().is_empty() {
                        editor.buffer.move_caret_to(line_target, true);
                    }
                    editor.buffer.delete(Movement::Left)
                }
                (_, None) => false,
            };
            edited(&mut inner, id, changed);
        }
        EditAction::SelectAll => {
            editor_mut(&mut inner, id).buffer.select_all();
            edited(&mut inner, id, false);
        }
        EditAction::Undo | EditAction::Redo => {
            if read_only {
                return true;
            }
            let editor = editor_mut(&mut inner, id);
            let changed = if action == EditAction::Undo {
                editor.buffer.undo()
            } else {
                editor.buffer.redo()
            };
            edited(&mut inner, id, changed);
        }
        EditAction::Copy | EditAction::Cut => {
            // A password never reaches the clipboard.
            if editor.buffer.is_masked() {
                return true;
            }
            let cut = action == EditAction::Cut && !read_only;
            let editor = editor_mut(&mut inner, id);
            if editor.buffer.selection().is_empty() {
                return true;
            }
            let text = if cut {
                editor.buffer.cut().unwrap_or_default()
            } else {
                editor.buffer.selected_text().to_owned()
            };
            edited(&mut inner, id, cut);
            let clipboard = inner.clipboard.clone();
            drop(inner);
            if let Err(error) = clipboard.write_text(&text) {
                tree.borrow_mut().errors.push(ViewError::Clipboard(error));
            }
        }
        EditAction::Paste => {
            if read_only {
                return true;
            }
            let clipboard = inner.clipboard.clone();
            drop(inner);
            let pasted = clipboard.read_text();
            let mut inner = tree.borrow_mut();
            match pasted {
                Ok(Some(text)) if !text.is_empty() => {
                    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut())
                    else {
                        return true;
                    };
                    let changed = editor.buffer.paste(&text);
                    editor.preferred_x = None;
                    edited(&mut inner, id, changed);
                }
                Ok(_) => {}
                Err(error) => inner.errors.push(ViewError::Clipboard(error)),
            }
        }
        EditAction::Enter | EditAction::LineBreak => {
            if multiline {
                if !read_only {
                    let editor = editor_mut(&mut inner, id);
                    let changed = editor.buffer.insert("\n");
                    editor.preferred_x = None;
                    edited(&mut inner, id, changed);
                }
            } else if action == EditAction::Enter {
                drop(inner);
                submit(tree, id);
            }
        }
    }
    true
}

fn editor_mut(inner: &mut Inner, id: ElementId) -> &mut EditorState {
    match inner.nodes.get_mut(id).map(|node| &mut node.kind) {
        Some(NodeKind::Editor(editor)) => editor,
        // Callers check that the node is an editor first.
        _ => unreachable!("the node was checked to be an editor"),
    }
}

/// Calls the editor's submit handler with its text, with the tree released.
fn submit(tree: &Shared, id: ElementId) {
    let taken = tree
        .borrow_mut()
        .nodes
        .get_mut(id)
        .and_then(|node| node.editor_mut())
        .and_then(|editor| Some((editor.on_submit.take()?, editor.buffer.text().to_owned())));
    settle(tree);
    let Some((mut handler, text)) = taken else {
        return;
    };
    handler(&text);
    if let Some(editor) = tree
        .borrow_mut()
        .nodes
        .get_mut(id)
        .and_then(|node| node.editor_mut())
        && editor.on_submit.is_none()
    {
        editor.on_submit = Some(handler);
    }
}

/// Types `text` into the editor. Returns false when it is not an editor, or a read-only one,
/// so the key can still trigger a shortcut.
pub(crate) fn insert_text(tree: &Shared, id: ElementId, text: &str) -> bool {
    let mut inner = tree.borrow_mut();
    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut()) else {
        return false;
    };
    if editor.read_only {
        return false;
    }
    if text.is_empty() {
        return true;
    }
    let changed = editor.buffer.insert(text);
    editor.preferred_x = None;
    edited(&mut inner, id, changed);
    true
}

/// Replaces the whole content of an editor, as the user would. Returns false for read-only
/// ones.
pub(crate) fn replace_all(tree: &Shared, id: ElementId, text: &str) -> bool {
    let mut inner = tree.borrow_mut();
    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut()) else {
        return false;
    };
    if editor.read_only {
        return false;
    }
    editor.buffer.set_preedit("", None);
    editor.buffer.select_all();
    let changed = if text.is_empty() {
        editor.buffer.cut().is_some()
    } else {
        editor.buffer.paste(text)
    };
    editor.preferred_x = None;
    edited(&mut inner, id, changed);
    true
}

/// Selects text by byte offsets into the text as shown, which are limited to it.
pub(crate) fn select(tree: &Shared, id: ElementId, anchor: usize, focus: usize) -> bool {
    let mut inner = tree.borrow_mut();
    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut()) else {
        return false;
    };
    editor.buffer.set_preedit("", None);
    let anchor = editor.buffer.from_shown(anchor);
    let focus = editor.buffer.from_shown(focus);
    editor.buffer.select(anchor, focus);
    editor.preferred_x = None;
    edited(&mut inner, id, false);
    true
}

/// Shows text being composed by an input method.
pub(crate) fn preedit(tree: &Shared, id: ElementId, text: &str, cursor: Option<Range<usize>>) {
    let mut inner = tree.borrow_mut();
    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut()) else {
        return;
    };
    if editor.read_only {
        return;
    }
    editor.buffer.set_preedit(text, cursor);
    inner.layout.mark_dirty(id);
    inner.needs_layout = true;
    edited(&mut inner, id, false);
}

/// Inserts the text an input method finished composing.
pub(crate) fn commit(tree: &Shared, id: ElementId, text: &str) {
    let mut inner = tree.borrow_mut();
    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut()) else {
        return;
    };
    if editor.read_only {
        editor.buffer.set_preedit("", None);
        return;
    }
    // The composition disappears even when nothing of it is let in.
    let changed = editor.buffer.commit(text);
    inner.layout.mark_dirty(id);
    inner.needs_layout = true;
    edited(&mut inner, id, changed);
}

/// The buffer offset under a window position.
fn offset_at(inner: &Inner, id: ElementId, point: Point) -> Option<usize> {
    let geometry = geometry(inner, id)?;
    let local = Point::new(point.x - geometry.origin.x, point.y - geometry.origin.y);
    let shown = geometry.layout.hit(local);
    Some(inner.nodes.get(id)?.editor()?.buffer.from_shown(shown))
}

/// A press in an editor: places the caret, or selects a word or a paragraph for double and
/// triple clicks, and starts a drag that extends the selection.
pub(crate) fn press(tree: &Shared, id: ElementId, point: Point, clicks: u32, extend: bool) {
    let mut inner = tree.borrow_mut();
    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut()) else {
        return;
    };
    // A click ends any composition without inserting it.
    editor.buffer.set_preedit("", None);
    let Some(offset) = offset_at(&inner, id, point) else {
        return;
    };
    let editor = editor_mut(&mut inner, id);
    editor.preferred_x = None;
    let (unit, range) = match clicks {
        0 | 1 => {
            editor.buffer.move_caret_to(offset, extend);
            let anchor = editor.buffer.selection().anchor;
            (SelectUnit::Grapheme, anchor..anchor)
        }
        2 => (SelectUnit::Word, editor.buffer.word_at(offset)),
        _ => (SelectUnit::Paragraph, editor.buffer.paragraph_range(offset)),
    };
    if unit != SelectUnit::Grapheme {
        editor.buffer.select(range.start, range.end);
    }
    inner.drag = Some(Drag::Select {
        editor: id,
        unit,
        anchor: (range.start, range.end),
    });
    edited(&mut inner, id, false);
}

/// The pointer moved while selecting with a button held.
pub(crate) fn drag(
    tree: &Shared,
    id: ElementId,
    unit: SelectUnit,
    anchor: (usize, usize),
    point: Point,
) {
    let mut inner = tree.borrow_mut();
    let Some(offset) = offset_at(&inner, id, point) else {
        return;
    };
    let editor = editor_mut(&mut inner, id);
    let unit_range = |offset: usize| match unit {
        SelectUnit::Grapheme => offset..offset,
        SelectUnit::Word => editor.buffer.word_at(offset),
        SelectUnit::Paragraph => editor.buffer.paragraph_range(offset),
    };
    let range = unit_range(offset);
    let (from, to) = if offset < anchor.0 {
        (anchor.1, range.start)
    } else {
        (anchor.0, range.end.max(anchor.1))
    };
    let (from, to) = if unit == SelectUnit::Grapheme {
        (anchor.0, offset)
    } else {
        (from, to)
    };
    if editor.buffer.selection().anchor != from || editor.buffer.selection().focus != to {
        editor.buffer.select(from, to);
        edited(&mut inner, id, false);
    }
}

/// Whether the caret is in the visible half of its blink.
pub(crate) fn caret_visible(inner: &Inner, editor: &EditorState) -> bool {
    let blink = inner.theme.motion.caret_blink;
    if blink.is_zero() {
        return true;
    }
    let elapsed = inner.now().saturating_sub(editor.activity);
    (elapsed.as_millis() / blink.as_millis().max(1)).is_multiple_of(2)
}

/// The caret of the focused editor, in window coordinates.
pub(crate) fn caret_rect(inner: &Inner, id: ElementId) -> Option<Rect> {
    let geometry = geometry(inner, id)?;
    let caret = geometry.layout.caret_rect(geometry.display.caret);
    Some(Rect::new(
        geometry.origin.x + caret.origin.x,
        geometry.origin.y + caret.origin.y,
        CARET_WIDTH,
        caret.size.height,
    ))
}

/// Keeps the caret of a single-line editor inside its box by scrolling the text sideways.
pub(crate) fn keep_caret_visible(inner: &mut Inner, id: ElementId) {
    let Some(geometry) = geometry(inner, id) else {
        return;
    };
    let caret = geometry.layout.caret_rect(geometry.display.caret).origin.x;
    let width = geometry.content.size.width;
    let text_width = geometry.layout.size().width + CARET_WIDTH;
    let Some(editor) = inner.nodes.get_mut(id).and_then(|node| node.editor_mut()) else {
        return;
    };
    if editor.buffer.is_multiline() {
        editor.scroll_x = 0.0;
        return;
    }
    let mut scroll = editor.scroll_x;
    if caret < scroll {
        scroll = caret;
    } else if caret + CARET_WIDTH > scroll + width {
        scroll = caret + CARET_WIDTH - width;
    }
    // Never leave empty space after the text when it could show more of it.
    let scroll = scroll.min((text_width - width).max(0.0)).max(0.0);
    if scroll != editor.scroll_x {
        editor.scroll_x = scroll;
        inner.needs_paint = true;
    }
}

/// Draws an editor: selection, text, composition underline and caret.
pub(crate) fn paint(inner: &Inner, id: ElementId, color: Color, scene: &mut Scene) {
    let Some(node) = inner.nodes.get(id) else {
        return;
    };
    let Some(editor) = node.editor() else {
        return;
    };
    let Some(geometry) = geometry(inner, id) else {
        return;
    };
    let colors = &inner.theme.colors;
    let focused = inner.focused == Some(id);
    scene.push_clip(geometry.content.expanded(CARET_WIDTH));
    let at = |rect: Rect| rect.translated(geometry.origin);
    if focused || !geometry.display.selection.is_empty() {
        let selection = BoxPaint {
            background: colors.selection,
            ..BoxPaint::default()
        };
        for rect in geometry
            .layout
            .selection_rects(geometry.display.selection.clone())
        {
            scene.draw_box(at(rect), selection);
        }
    }
    if geometry.display.text.is_empty() && !editor.placeholder.is_empty() {
        let hint = inner.text.borrow_mut().layout(
            &editor.placeholder,
            &editor.style,
            wrap_width(editor, geometry.content),
        );
        scene.draw_text(hint, geometry.content.origin, colors.muted_text);
    }
    scene.draw_text(geometry.layout.clone(), geometry.origin, color);
    if !geometry.display.preedit.is_empty() {
        let underline = BoxPaint {
            background: color,
            ..BoxPaint::default()
        };
        for rect in geometry
            .layout
            .selection_rects(geometry.display.preedit.clone())
        {
            let rect = at(rect);
            scene.draw_box(
                Rect::new(rect.origin.x, rect.bottom() - 1.5, rect.size.width, 1.0),
                underline,
            );
        }
    }
    if focused && !editor.read_only && caret_visible(inner, editor) {
        let caret = geometry.layout.caret_rect(geometry.display.caret);
        let caret = at(Rect::new(
            caret.origin.x,
            caret.origin.y,
            CARET_WIDTH,
            caret.size.height,
        ));
        scene.draw_box(
            caret,
            BoxPaint {
                background: color,
                ..BoxPaint::default()
            },
        );
    }
    scene.pop_clip();
}
