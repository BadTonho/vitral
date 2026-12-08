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
mod animation;
mod builder;
mod control;
mod event;
mod handles;
mod overlay;
mod prop;
mod semantics;
mod services;
mod shortcut;
mod theming;
mod tree;
mod virtual_list;
mod windows;

pub use action::{
    CaretMove, DeleteTarget, EditAction, FocusAction, KeyBinding, Keymap, ScrollAction,
};
pub use animation::{Animated, TimerHandle, Timers, animated, use_timers};
#[cfg(feature = "svg")]
pub use builder::svg;
pub use builder::{
    Children, Element, Fit, ScrollAxes, View, bitmap, canvas, column, container, dynamic, empty,
    for_each, gpu_surface, native_host, row, stroke, text, text_edit,
};
pub use control::{Control, ControlAction, ControlCx, ControlEvent, ElementRef, GroupStep};
pub use event::{
    Code, CursorIcon, DragEndEvent, DragEvent, DragPayload, DragStart, DropEffect, FileDropEvent,
    Key, KeyEvent, LINE_SCROLL, Modifiers, MouseButton, NamedKey, PointerEvent, Propagation,
    ScrollDelta, WheelEvent,
};
pub use handles::{
    FocusHandle, GpuSurfaceHandle, Interaction, NativeBounds, NativeHostHandle, ScrollHandle,
    ScrollMetrics,
};
pub use overlay::{
    Corner, DismissReason, OutsidePress, Overlay, OverlayAlign, OverlayMotion, OverlayTab,
    Placement, Side,
};
pub use prop::{IntoProp, IntoText, Prop};
pub use semantics::{
    Live, NumericValue, Orientation, Role, SemanticAction, SemanticData, SemanticNode,
    SemanticTree, Semantics, TextCharacter, TextContent, TextLine, Toggled,
};
pub use services::{
    Clipboard, ClipboardError, ClipboardHandle, Clock, ManualClock, MemoryClipboard, Services,
    SystemClock, use_clipboard, use_service,
};
pub use shortcut::{
    IntoShortcut, Keystroke, LabelPart, Modifier, ParseShortcutError, Platform, Shortcut,
    ShortcutKey,
};
pub use theming::{ThemeChoice, ThemeSource, use_system_preferences, use_theme, use_theme_choice};
pub use tree::{ElementId, InspectionNode, TextInfo, TreeOptions, ViewError, ViewTree};
pub use virtual_list::{ItemHeight, VirtualList, virtual_list};
pub use vitral_animation::{Curve, Easing, Interpolate, Spring, Transition};
pub use vitral_render::{
    CanvasCommand, CanvasDrawing, ColorStop, FillRule, GpuFrameContext, GpuPainter, GpuSurface,
    LineCap, LineJoin, Paint, Painter, Path, PathBuilder, PathSegment, StrokeStyle, Transform2D,
};
#[cfg(feature = "svg")]
pub use vitral_render::{Svg, SvgError};
pub use windows::{
    FileDialog, FileDialogDone, FileDialogError, FileDialogKind, FileDialogRequest,
    FileDialogResult, FileFilter, WindowCommand, WindowHandle, WindowHub, WindowKey, WindowOptions,
    Windows, use_file_dialog, use_window, use_windows,
};
