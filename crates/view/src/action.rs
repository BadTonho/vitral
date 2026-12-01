//! Actions and the keymaps that bind shortcuts to them.
//!
//! An action is any `'static` value, usually a unit struct or an enum defined by the
//! application, such as `Save` or `Command::Find`. Shortcuts are bound to actions with
//! [`Element::bind`](crate::Element::bind) or a [`Keymap`]; elements handle them with
//! [`Element::on_action`](crate::Element::on_action). An action travels from the focused
//! element up to the root, and the first element with a handler for its type runs it.
//!
//! Vitral's own behaviors are actions too ([`EditAction`], [`ControlAction`],
//! [`ScrollAction`] and [`FocusAction`]), bound by [`Keymap::platform_defaults`], so
//! applications can rebind them. A key bound to several of them tries editing first, then
//! the focused component, then scrolling.

use crate::{
    control::ControlAction,
    shortcut::{IntoShortcut, ParseShortcutError, Platform, Shortcut},
};
use std::{any::Any, rc::Rc};

/// A caret movement in editable text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaretMove {
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    /// To the start of the visual line.
    LineStart,
    LineEnd,
    DocumentStart,
    DocumentEnd,
    /// One screen up or down.
    PageUp,
    PageDown,
}

/// What a delete key removes when nothing is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeleteTarget {
    Backward,
    Forward,
    WordBackward,
    WordForward,
    ToLineStart,
    ToLineEnd,
}

/// Editing actions, handled by [`text_edit`](crate::text_edit) elements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditAction {
    /// Moves the caret, collapsing the selection.
    Move(CaretMove),
    /// Moves the caret, extending the selection.
    Select(CaretMove),
    Delete(DeleteTarget),
    SelectAll,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    /// Enter: a line break in multiline text, a submission on a single line.
    Enter,
    /// A line break in multiline text, ignored on a single line.
    LineBreak,
}

/// Scrolling actions, handled by the nearest scroll container around the focused element,
/// or under the pointer when nothing has focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollAction {
    LineUp,
    LineDown,
    LineLeft,
    LineRight,
    PageUp,
    PageDown,
    /// To the top.
    Start,
    /// To the bottom.
    End,
}

/// Moves keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FocusAction {
    Next,
    Previous,
}

pub(crate) type AnyAction = Rc<dyn Any>;

/// A shortcut and the actions it triggers. When several actions are given, they are tried in
/// order and the first one that some element handles runs, so one key can, for example,
/// move a caret in a text field and scroll elsewhere.
#[derive(Clone)]
pub struct KeyBinding {
    pub(crate) shortcut: Shortcut,
    pub(crate) actions: Vec<AnyAction>,
}

impl KeyBinding {
    pub fn new<A: 'static>(shortcut: Shortcut, action: A) -> Self {
        Self {
            shortcut,
            actions: vec![Rc::new(action)],
        }
    }

    /// Adds an action tried when no element handles the ones before it.
    pub fn or<A: 'static>(mut self, action: A) -> Self {
        self.actions.push(Rc::new(action));
        self
    }

    pub fn shortcut(&self) -> &Shortcut {
        &self.shortcut
    }

    /// Whether this binding triggers an action equal to `action`.
    pub fn triggers<A: PartialEq + 'static>(&self, action: &A) -> bool {
        self.actions
            .iter()
            .any(|candidate| candidate.downcast_ref::<A>() == Some(action))
    }
}

impl std::fmt::Debug for KeyBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyBinding")
            .field("shortcut", &self.shortcut)
            .field("actions", &self.actions.len())
            .finish()
    }
}

/// A list of key bindings. Later bindings for the same shortcut take precedence over earlier
/// ones.
#[derive(Clone, Debug, Default)]
pub struct Keymap {
    pub(crate) bindings: Vec<KeyBinding>,
    pub(crate) errors: Vec<ParseShortcutError>,
}

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds `shortcut` to `action`. A shortcut that cannot be parsed is skipped and kept in
    /// [`Keymap::errors`].
    pub fn bind<A: 'static>(mut self, shortcut: impl IntoShortcut, action: A) -> Self {
        match shortcut.into_shortcut() {
            Ok(shortcut) => self.bindings.push(KeyBinding::new(shortcut, action)),
            Err(error) => self.errors.push(error),
        }
        self
    }

    /// Adds a binding built with [`KeyBinding::new`].
    pub fn binding(mut self, binding: KeyBinding) -> Self {
        self.bindings.push(binding);
        self
    }

    /// Adds every binding of `other` after these, so they take precedence.
    pub fn extend(mut self, other: Keymap) -> Self {
        self.bindings.extend(other.bindings);
        self.errors.extend(other.errors);
        self
    }

    pub fn bindings(&self) -> &[KeyBinding] {
        &self.bindings
    }

    /// The shortcuts that could not be parsed.
    pub fn errors(&self) -> &[ParseShortcutError] {
        &self.errors
    }

    /// The bindings whose actions include one equal to `action`, for showing shortcuts in
    /// menus.
    pub fn shortcuts_for<A: PartialEq + 'static>(&self, action: &A) -> Vec<&Shortcut> {
        self.bindings
            .iter()
            .filter(|binding| binding.triggers(action))
            .map(|binding| &binding.shortcut)
            .collect()
    }

    /// The keys every Vitral interface understands on `platform`: Tab and Shift+Tab for
    /// focus, the editing keys of text fields, and the scrolling keys.
    pub fn platform_defaults(platform: Platform) -> Self {
        let mut keymap = Keymap::new();
        let mut add = |text: &str, binding: fn(Shortcut) -> KeyBinding| {
            // The texts below are fixed and valid; a failure would show in the tests.
            if let Ok(shortcut) = Shortcut::parse_for(text, platform) {
                keymap.bindings.push(binding(shortcut));
            }
        };
        use CaretMove as M;
        use ControlAction as C;
        use EditAction as E;
        use ScrollAction as S;

        add("Tab", |s| KeyBinding::new(s, FocusAction::Next));
        add("Shift+Tab", |s| KeyBinding::new(s, FocusAction::Previous));

        add("Left", |s| {
            KeyBinding::new(s, E::Move(M::Left))
                .or(C::Left)
                .or(S::LineLeft)
        });
        add("Right", |s| {
            KeyBinding::new(s, E::Move(M::Right))
                .or(C::Right)
                .or(S::LineRight)
        });
        add("Up", |s| {
            KeyBinding::new(s, E::Move(M::Up)).or(C::Up).or(S::LineUp)
        });
        add("Down", |s| {
            KeyBinding::new(s, E::Move(M::Down))
                .or(C::Down)
                .or(S::LineDown)
        });
        add("Alt+Down", |s| KeyBinding::new(s, C::Open));
        add("Escape", |s| KeyBinding::new(s, C::Cancel));
        add("Shift+F10", |s| KeyBinding::new(s, C::ContextMenu));
        add("ContextMenu", |s| KeyBinding::new(s, C::ContextMenu));
        add("Shift+Left", |s| KeyBinding::new(s, E::Select(M::Left)));
        add("Shift+Right", |s| KeyBinding::new(s, E::Select(M::Right)));
        add("Shift+Up", |s| KeyBinding::new(s, E::Select(M::Up)));
        add("Shift+Down", |s| KeyBinding::new(s, E::Select(M::Down)));
        add("PageUp", |s| {
            KeyBinding::new(s, E::Move(M::PageUp))
                .or(C::PageUp)
                .or(S::PageUp)
        });
        add("PageDown", |s| {
            KeyBinding::new(s, E::Move(M::PageDown))
                .or(C::PageDown)
                .or(S::PageDown)
        });
        add("Shift+PageUp", |s| KeyBinding::new(s, E::Select(M::PageUp)));
        add("Shift+PageDown", |s| {
            KeyBinding::new(s, E::Select(M::PageDown))
        });
        add("Space", |s| KeyBinding::new(s, C::Press).or(S::PageDown));
        add("Shift+Space", |s| KeyBinding::new(s, S::PageUp));

        add("Backspace", |s| {
            KeyBinding::new(s, E::Delete(DeleteTarget::Backward))
        });
        add("Shift+Backspace", |s| {
            KeyBinding::new(s, E::Delete(DeleteTarget::Backward))
        });
        add("Delete", |s| {
            KeyBinding::new(s, E::Delete(DeleteTarget::Forward))
        });
        add("Enter", |s| KeyBinding::new(s, E::Enter).or(C::Confirm));
        add("Shift+Enter", |s| KeyBinding::new(s, E::LineBreak));
        add("Mod+A", |s| KeyBinding::new(s, E::SelectAll));
        add("Mod+Z", |s| KeyBinding::new(s, E::Undo));
        add("Mod+Shift+Z", |s| KeyBinding::new(s, E::Redo));
        add("Mod+C", |s| KeyBinding::new(s, E::Copy));
        add("Mod+X", |s| KeyBinding::new(s, E::Cut));
        add("Mod+V", |s| KeyBinding::new(s, E::Paste));

        if platform == Platform::MacOs {
            add("Alt+Left", |s| KeyBinding::new(s, E::Move(M::WordLeft)));
            add("Alt+Right", |s| KeyBinding::new(s, E::Move(M::WordRight)));
            add("Alt+Shift+Left", |s| {
                KeyBinding::new(s, E::Select(M::WordLeft))
            });
            add("Alt+Shift+Right", |s| {
                KeyBinding::new(s, E::Select(M::WordRight))
            });
            add("Cmd+Left", |s| KeyBinding::new(s, E::Move(M::LineStart)));
            add("Cmd+Right", |s| KeyBinding::new(s, E::Move(M::LineEnd)));
            add("Cmd+Shift+Left", |s| {
                KeyBinding::new(s, E::Select(M::LineStart))
            });
            add("Cmd+Shift+Right", |s| {
                KeyBinding::new(s, E::Select(M::LineEnd))
            });
            add("Ctrl+A", |s| KeyBinding::new(s, E::Move(M::LineStart)));
            add("Ctrl+E", |s| KeyBinding::new(s, E::Move(M::LineEnd)));
            add("Cmd+Up", |s| {
                KeyBinding::new(s, E::Move(M::DocumentStart)).or(S::Start)
            });
            add("Cmd+Down", |s| {
                KeyBinding::new(s, E::Move(M::DocumentEnd)).or(S::End)
            });
            add("Cmd+Shift+Up", |s| {
                KeyBinding::new(s, E::Select(M::DocumentStart))
            });
            add("Cmd+Shift+Down", |s| {
                KeyBinding::new(s, E::Select(M::DocumentEnd))
            });
            // On macOS, Home and End scroll without moving the caret.
            add("Home", |s| KeyBinding::new(s, C::Home).or(S::Start));
            add("End", |s| KeyBinding::new(s, C::End).or(S::End));
            add("Shift+Home", |s| {
                KeyBinding::new(s, E::Select(M::DocumentStart))
            });
            add("Shift+End", |s| {
                KeyBinding::new(s, E::Select(M::DocumentEnd))
            });
            add("Alt+Backspace", |s| {
                KeyBinding::new(s, E::Delete(DeleteTarget::WordBackward))
            });
            add("Alt+Delete", |s| {
                KeyBinding::new(s, E::Delete(DeleteTarget::WordForward))
            });
            add("Cmd+Backspace", |s| {
                KeyBinding::new(s, E::Delete(DeleteTarget::ToLineStart))
            });
            add("Ctrl+K", |s| {
                KeyBinding::new(s, E::Delete(DeleteTarget::ToLineEnd))
            });
        } else {
            add("Ctrl+Left", |s| KeyBinding::new(s, E::Move(M::WordLeft)));
            add("Ctrl+Right", |s| KeyBinding::new(s, E::Move(M::WordRight)));
            add("Ctrl+Shift+Left", |s| {
                KeyBinding::new(s, E::Select(M::WordLeft))
            });
            add("Ctrl+Shift+Right", |s| {
                KeyBinding::new(s, E::Select(M::WordRight))
            });
            add("Home", |s| {
                KeyBinding::new(s, E::Move(M::LineStart))
                    .or(C::Home)
                    .or(S::Start)
            });
            add("End", |s| {
                KeyBinding::new(s, E::Move(M::LineEnd))
                    .or(C::End)
                    .or(S::End)
            });
            add("Shift+Home", |s| {
                KeyBinding::new(s, E::Select(M::LineStart))
            });
            add("Shift+End", |s| KeyBinding::new(s, E::Select(M::LineEnd)));
            add("Ctrl+Home", |s| {
                KeyBinding::new(s, E::Move(M::DocumentStart)).or(S::Start)
            });
            add("Ctrl+End", |s| {
                KeyBinding::new(s, E::Move(M::DocumentEnd)).or(S::End)
            });
            add("Ctrl+Shift+Home", |s| {
                KeyBinding::new(s, E::Select(M::DocumentStart))
            });
            add("Ctrl+Shift+End", |s| {
                KeyBinding::new(s, E::Select(M::DocumentEnd))
            });
            add("Ctrl+Backspace", |s| {
                KeyBinding::new(s, E::Delete(DeleteTarget::WordBackward))
            });
            add("Ctrl+Delete", |s| {
                KeyBinding::new(s, E::Delete(DeleteTarget::WordForward))
            });
            add("Ctrl+Y", |s| KeyBinding::new(s, E::Redo));
            add("Ctrl+Insert", |s| KeyBinding::new(s, E::Copy));
            add("Shift+Delete", |s| KeyBinding::new(s, E::Cut));
            add("Shift+Insert", |s| KeyBinding::new(s, E::Paste));
        }
        keymap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse_on_every_platform_and_follow_its_conventions() {
        for platform in [Platform::Windows, Platform::Linux, Platform::MacOs] {
            let keymap = Keymap::platform_defaults(platform);
            assert!(keymap.errors().is_empty());
            let undo = keymap.shortcuts_for(&EditAction::Undo);
            let expected = Shortcut::parse_for("Mod+Z", platform).unwrap();
            assert_eq!(undo, [&expected]);
        }
        let mac = Keymap::platform_defaults(Platform::MacOs);
        let word = mac.shortcuts_for(&EditAction::Move(CaretMove::WordLeft));
        assert_eq!(
            word,
            [&Shortcut::parse_for("Alt+Left", Platform::MacOs).unwrap()]
        );
        let linux = Keymap::platform_defaults(Platform::Linux);
        assert_eq!(linux.shortcuts_for(&EditAction::Redo).len(), 2);
        // Arrow keys fall back to scrolling.
        assert!(!linux.shortcuts_for(&ScrollAction::LineDown).is_empty());
    }

    #[test]
    fn invalid_shortcuts_are_collected() {
        let keymap = Keymap::new()
            .bind("Mod+S", "save")
            .bind("Mod+Nope", "broken");
        assert_eq!(keymap.bindings().len(), 1);
        assert_eq!(keymap.errors().len(), 1);
        assert_eq!(keymap.errors()[0].part, "Nope");
    }
}
