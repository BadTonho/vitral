//! Keyboard input: key handlers, shortcuts, actions, typed text and input methods.

use super::{
    ElementId, control, editor,
    focus::move_focus,
    node::{Inner, Node, Shared, set_later, settle},
    overlay, pointer,
};
use crate::{
    action::{AnyAction, EditAction, FocusAction, KeyBinding, ScrollAction},
    builder::{ActionHandler, KeyHandler},
    control::{ControlAction, ControlEvent},
    event::{KeyEvent, LINE_SCROLL, Propagation},
    overlay::DismissReason,
    shortcut::Keystroke,
};
use std::{any::TypeId, ops::Range};
use vitral_core::Point;

fn call_key_handler(
    tree: &Shared,
    id: ElementId,
    event: &KeyEvent,
    down: bool,
) -> Option<Propagation> {
    fn down_slot(node: &mut Node) -> &mut Option<KeyHandler> {
        &mut node.input.key_down
    }
    fn up_slot(node: &mut Node) -> &mut Option<KeyHandler> {
        &mut node.input.key_up
    }
    let mut result = None;
    super::node::with_handler(
        tree,
        id,
        if down { down_slot } else { up_slot },
        |handler| {
            result = Some(handler(event));
        },
    );
    settle(tree);
    result
}

/// Text a key types into an editor, if any: printable text, without Control or Command
/// held (AltGr, which some systems report as Control and Alt together, still types).
fn typed_text(event: &KeyEvent) -> Option<&str> {
    let text = event.text.as_deref()?;
    if text.is_empty() || text.chars().any(char::is_control) {
        return None;
    }
    let modifiers = event.modifiers;
    let alt_gr = modifiers.control && modifiers.alt;
    if modifiers.meta || (modifiers.control && !alt_gr) {
        return None;
    }
    Some(text)
}

/// A key was pressed. Returns whether something used it.
pub(crate) fn key_down(tree: &Shared, event: &KeyEvent) -> bool {
    if event.key == crate::event::Key::Named(crate::event::NamedKey::Escape)
        && super::drag::cancel(tree)
    {
        return true;
    }
    let chain = tree.borrow().focus_chain();
    // 1. Key handlers, from the focused element up.
    for &id in &chain {
        if call_key_handler(tree, id, event, true) == Some(Propagation::Stop) {
            return true;
        }
    }
    // 2. Text typed into an editor wins over shortcuts of single keys bound further up.
    let focused = tree.borrow().focused;
    if let Some(focused) = focused
        && let Some(text) = typed_text(event)
        && tree.borrow().pending_chord.is_empty()
        && type_text(tree, focused, text)
    {
        return true;
    }
    // 3. Shortcuts.
    tree.borrow_mut().shortcut_key = Some(event.clone());
    let used = shortcut(tree, &chain, event);
    tree.borrow_mut().shortcut_key = None;
    if used {
        return true;
    }
    // 4. Text for elements and controls that handle it themselves.
    if let Some(focused) = focused
        && let Some(text) = typed_text(event)
    {
        return type_text(tree, focused, text)
            || control::send(tree, focused, &ControlEvent::Text(text)) == Propagation::Stop;
    }
    false
}

/// A key was released.
pub(crate) fn key_up(tree: &Shared, event: &KeyEvent) -> bool {
    let chain = tree.borrow().focus_chain();
    for &id in &chain {
        if call_key_handler(tree, id, event, false) == Some(Propagation::Stop) {
            return true;
        }
    }
    let focused = tree.borrow().focused;
    focused
        .is_some_and(|id| control::send(tree, id, &ControlEvent::KeyUp(event)) == Propagation::Stop)
}

/// Sends typed or committed text to the element that takes it. Returns whether one did.
pub(crate) fn type_text(tree: &Shared, id: ElementId, text: &str) -> bool {
    if editor::insert_text(tree, id, text) {
        settle(tree);
        return true;
    }
    fn slot(node: &mut Node) -> &mut Option<crate::builder::TextHandler> {
        &mut node.input.text_input
    }
    let handled = super::node::with_handler(tree, id, slot, |handler| handler(text));
    settle(tree);
    handled
}

/// The bindings to search, in priority order: the focused element's last binding first, up
/// to the root, then the application's keymap and the defaults.
fn bindings(inner: &Inner, chain: &[ElementId]) -> Vec<KeyBinding> {
    let mut bindings = Vec::new();
    for id in chain {
        if let Some(node) = inner.nodes.get(*id) {
            bindings.extend(node.bindings.iter().rev().cloned());
        }
    }
    bindings.extend(inner.keymap.bindings.iter().rev().cloned());
    bindings.extend(inner.defaults.bindings.iter().rev().cloned());
    bindings
}

fn strokes_match(strokes: &[Keystroke], events: &[KeyEvent]) -> bool {
    strokes.len() >= events.len()
        && strokes
            .iter()
            .zip(events)
            .all(|(stroke, event)| stroke.matches(event))
}

/// Matches the key, after any keys of a chord typed before it, against the bindings.
fn shortcut(tree: &Shared, chain: &[ElementId], event: &KeyEvent) -> bool {
    let (bindings, sequence) = {
        let inner = tree.borrow();
        let mut sequence = inner.pending_chord.clone();
        sequence.push(event.clone());
        (bindings(&inner, chain), sequence)
    };
    let had_prefix = !tree.borrow().pending_chord.is_empty();
    // A key that starts a longer chord waits for the rest, even if it is also bound alone.
    let is_prefix = bindings.iter().any(|binding| {
        binding.shortcut.strokes().len() > sequence.len()
            && strokes_match(binding.shortcut.strokes(), &sequence)
    });
    if is_prefix {
        tree.borrow_mut().pending_chord = sequence;
        return true;
    }
    let exact: Vec<&KeyBinding> = bindings
        .iter()
        .filter(|binding| {
            binding.shortcut.strokes().len() == sequence.len()
                && strokes_match(binding.shortcut.strokes(), &sequence)
        })
        .collect();
    if !exact.is_empty() {
        tree.borrow_mut().pending_chord.clear();
        for binding in exact {
            for action in &binding.actions {
                if dispatch(tree, action) {
                    return true;
                }
            }
        }
        // Nothing handles what the key is bound to; it goes on as if unbound, unless it
        // finished a chord, which always uses it.
        return had_prefix;
    }
    if had_prefix {
        // The second key of a chord that does not exist: the chord is dropped with it.
        tree.borrow_mut().pending_chord.clear();
        return true;
    }
    false
}

/// Sends `action` from the focused element (or the one under the pointer) up to the root.
/// Returns whether an element handled it.
pub(crate) fn dispatch(tree: &Shared, action: &AnyAction) -> bool {
    let chain = tree.borrow().action_chain();
    let type_id = (**action).type_id();
    for id in chain {
        if tree.borrow().is_disabled(id) {
            continue;
        }
        if call_action_handler(tree, id, type_id, action) {
            return true;
        }
        if action.downcast_ref::<ControlAction>() == Some(&ControlAction::ContextMenu)
            && keyboard_context_menu(tree, id)
        {
            return true;
        }
        if let Some(&command) = action.downcast_ref::<ControlAction>() {
            let key = tree.borrow().shortcut_key.clone();
            let event = ControlEvent::Command {
                action: command,
                key: key.as_ref(),
            };
            if control::send(tree, id, &event) == Propagation::Stop {
                return true;
            }
        }
        if let Some(edit) = action.downcast_ref::<EditAction>()
            && editor::handle_action(tree, id, *edit)
        {
            settle(tree);
            return true;
        }
        if let Some(scroll) = action.downcast_ref::<ScrollAction>()
            && scroll_action(tree, id, *scroll)
        {
            settle(tree);
            return true;
        }
    }
    if let Some(direction) = action.downcast_ref::<FocusAction>() {
        move_focus(tree, *direction);
        return true;
    }
    // A cancel nothing else uses closes what floats on top.
    action.downcast_ref::<ControlAction>() == Some(&ControlAction::Cancel)
        && overlay::dismiss_top(tree, DismissReason::Escape)
}

/// A context menu asked for with the keyboard shows by the element that has focus.
fn keyboard_context_menu(tree: &Shared, id: ElementId) -> bool {
    let position = {
        let inner = tree.borrow();
        let focused = inner.focused.unwrap_or(id);
        inner
            .layout
            .rect(focused)
            .map(|rect| Point::new(rect.origin.x, rect.bottom()))
    };
    position.is_some_and(|position| pointer::context_menu(tree, &[id], position))
}

fn call_action_handler(tree: &Shared, id: ElementId, type_id: TypeId, action: &AnyAction) -> bool {
    let taken: Option<(usize, ActionHandler)> = {
        let mut inner = tree.borrow_mut();
        let Some(node) = inner.nodes.get_mut(id) else {
            return false;
        };
        let index = node
            .input
            .actions
            .iter()
            .rposition(|(handled, _)| *handled == type_id);
        index.map(|index| {
            let placeholder: ActionHandler = Box::new(|_| {});
            let handler = std::mem::replace(&mut node.input.actions[index].1, placeholder);
            (index, handler)
        })
    };
    let Some((index, mut handler)) = taken else {
        return false;
    };
    handler(action.as_ref());
    if let Some(node) = tree.borrow_mut().nodes.get_mut(id)
        && let Some(entry) = node.input.actions.get_mut(index)
        && entry.0 == type_id
    {
        entry.1 = handler;
    }
    settle(tree);
    true
}

/// Scrolls a scroll container for a scrolling key. Returns false when the element does not
/// scroll along the action's axis.
fn scroll_action(tree: &Shared, id: ElementId, action: ScrollAction) -> bool {
    let mut inner = tree.borrow_mut();
    let Some(scroll) = inner.nodes.get(id).and_then(|node| node.scroll.as_ref()) else {
        return false;
    };
    let (handle, axes) = (scroll.handle, scroll.axes);
    let range = inner.layout.scroll_range(id);
    let viewport = inner
        .layout
        .rect(id)
        .map(|rect| rect.size)
        .unwrap_or_default();
    let offset = inner.layout.scroll_offset(id);
    let page = (viewport.height - LINE_SCROLL).max(LINE_SCROLL);
    let vertical = |y: f32| Point::new(offset.x, y.clamp(0.0, range.height));
    let horizontal = |x: f32| Point::new(x.clamp(0.0, range.width), offset.y);
    let (allowed, next) = match action {
        ScrollAction::LineUp => (axes.vertical(), vertical(offset.y - LINE_SCROLL)),
        ScrollAction::LineDown => (axes.vertical(), vertical(offset.y + LINE_SCROLL)),
        ScrollAction::PageUp => (axes.vertical(), vertical(offset.y - page)),
        ScrollAction::PageDown => (axes.vertical(), vertical(offset.y + page)),
        ScrollAction::Start => (axes.vertical(), vertical(0.0)),
        ScrollAction::End => (axes.vertical(), vertical(range.height)),
        ScrollAction::LineLeft => (axes.horizontal(), horizontal(offset.x - LINE_SCROLL)),
        ScrollAction::LineRight => (axes.horizontal(), horizontal(offset.x + LINE_SCROLL)),
    };
    if !allowed {
        return false;
    }
    if next != offset {
        inner.defer(set_later(handle.offset, next));
    }
    true
}

/// An input method shows text being composed in the focused editor.
pub(crate) fn ime_preedit(tree: &Shared, text: &str, cursor: Option<Range<usize>>) {
    let focused = tree.borrow().focused;
    let Some(id) = focused else {
        return;
    };
    let is_editor = tree
        .borrow()
        .nodes
        .get(id)
        .is_some_and(|node| node.editor().is_some());
    if is_editor {
        editor::preedit(tree, id, text, cursor);
    } else {
        fn slot(node: &mut Node) -> &mut Option<crate::builder::PreeditHandler> {
            &mut node.input.ime_preedit
        }
        super::node::with_handler(tree, id, slot, |handler| handler(text, cursor));
    }
    settle(tree);
}

/// An input method finished composing `text`.
pub(crate) fn ime_commit(tree: &Shared, text: &str) {
    let focused = tree.borrow().focused;
    if let Some(id) = focused {
        let is_editor = tree
            .borrow()
            .nodes
            .get(id)
            .is_some_and(|node| node.editor().is_some());
        if is_editor {
            editor::commit(tree, id, text);
            settle(tree);
        } else {
            if !type_text(tree, id, text) {
                control::send(tree, id, &ControlEvent::Text(text));
            }
        }
    }
}
