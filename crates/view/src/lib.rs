//! The element tree of the Vitral UI framework, the builders that describe it, and the input
//! it handles: pointer, wheel, keyboard, focus, shortcuts, text editing and input methods.
//!
//! Interfaces are written in plain Rust with chained methods:
//!
//! ```
//! use vitral_reactive::signal;
//! use vitral_view::{View, column, container, text};
//!
//! fn counter() -> impl View {
//!     let count = signal(0);
//!     column((
//!         text(move || format!("Clicks: {}", count.get())),
//!         container(text("Add"))
//!             .padding(8.0)
//!             .on_click(move |_| count.update(|count| *count += 1)),
//!     ))
//!     .gap(12.0)
//! }
//! ```
//!
//! The view function runs once and builds a [`ViewTree`]. Properties given as closures
//! become reactive effects: when a signal they read changes, only that property of that
//! element is updated. [`dynamic`] and [`for_each`] rebuild parts of the tree when their
//! signals change, and [`virtual_list`] builds only the rows in view.
//!
//! Keyboard input goes to the focused element. Keys first reach `on_key_down` handlers, from
//! the focused element up to the root; then typed text goes to the focused editor; then
//! shortcuts bound with [`Element::bind`] or a [`Keymap`] trigger actions, which travel the
//! same way to the first [`Element::on_action`] handler for their type. Vitral's own keys
//! (Tab, editing, scrolling) are actions too, so applications can rebind them.
//!
//! The tree knows nothing about windows; the platform layer feeds it events and draws the
//! [`Scene`](vitral_render::Scene) it produces.

pub mod action;
mod builder;
mod event;
mod handles;
mod prop;
mod services;
mod shortcut;
mod theming;
mod tree;
mod virtual_list;

pub use action::{
    CaretMove, DeleteTarget, EditAction, FocusAction, KeyBinding, Keymap, ScrollAction,
};
pub use builder::{
    Children, Element, ScrollAxes, View, column, container, dynamic, empty, for_each, row, text,
    text_edit,
};
pub use event::{
    Code, CursorIcon, Key, KeyEvent, LINE_SCROLL, Modifiers, MouseButton, NamedKey, PointerEvent,
    Propagation, ScrollDelta,
};
pub use handles::{FocusHandle, Interaction, ScrollHandle, ScrollMetrics};
pub use prop::{IntoProp, IntoText};
pub use services::{
    Clipboard, ClipboardError, ClipboardHandle, Clock, ManualClock, MemoryClipboard, SystemClock,
    use_clipboard,
};
pub use shortcut::{
    IntoShortcut, Keystroke, LabelPart, Modifier, ParseShortcutError, Platform, Shortcut,
    ShortcutKey,
};
pub use theming::{ThemeChoice, use_system_preferences, use_theme, use_theme_choice};
pub use tree::{ElementId, TextInfo, TreeOptions, ViewError, ViewTree};
pub use virtual_list::{ItemHeight, VirtualList, virtual_list};
