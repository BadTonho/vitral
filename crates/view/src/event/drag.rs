//! Internal drag-and-drop and external OS file drop events.

use std::{any::Any, fmt, path::PathBuf, rc::Rc};
use vitral_core::{Point, Size};

/// Type-erased data carried by an internal drag operation.
///
/// Cheap to clone. Any `'static` Rust value can be dragged and checked by type on drop
/// targets with [`DragPayload::downcast_ref`] or [`DragPayload::is`].
#[derive(Clone)]
pub struct DragPayload(Rc<dyn Any>);

impl DragPayload {
    pub fn new<T: 'static>(value: T) -> Self {
        Self(Rc::new(value))
    }

    pub fn is<T: 'static>(&self) -> bool {
        (*self.0).is::<T>()
    }

    pub fn downcast_ref<T: 'static>(&self) -> Option<&T> {
        (*self.0).downcast_ref::<T>()
    }
}

impl fmt::Debug for DragPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DragPayload(..)")
    }
}

/// What a drop target will do if the user releases the pointer over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DropEffect {
    /// The target does not accept this payload.
    #[default]
    None,
    /// The target will move the dragged item.
    Move,
    /// The target will copy the dragged item.
    Copy,
}

/// Returned by [`Element::on_drag_start`](crate::Element::on_drag_start) to begin an
/// internal drag.
#[derive(Clone, Debug)]
pub struct DragStart {
    pub payload: DragPayload,
    /// Optional short label shown in a floating badge near the pointer while dragging.
    pub label: Option<String>,
}

impl DragStart {
    pub fn new(payload: DragPayload) -> Self {
        Self {
            payload,
            label: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// Delivered to drop targets during an internal drag (`on_drag_enter`, `on_drag_over`,
/// `on_drop`).
#[derive(Clone, Debug)]
pub struct DragEvent {
    /// Pointer position in window logical pixels.
    pub position: Point,
    /// Pointer position relative to the target element's top-left corner.
    pub local: Point,
    /// The target element's size, to tell which part of it the pointer is over.
    pub size: Size,
    /// The payload being dragged.
    pub payload: DragPayload,
}

/// Delivered to the drag source when an internal drag finishes or is cancelled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragEndEvent {
    /// The effect returned by the drop target, or [`DropEffect::None`] if not dropped.
    pub effect: DropEffect,
    /// True if the drag was cancelled (e.g. via Escape or focus loss).
    pub cancelled: bool,
    /// Where the pointer was last, in window logical pixels.
    pub position: Point,
    /// True if the pointer was released outside the window. Platforms that keep sending
    /// pointer events while a button is held, as Windows, macOS and X11 do, report it.
    pub outside: bool,
}

/// Delivered when files from the operating system are hovered over or dropped on an element.
#[derive(Clone, Debug, PartialEq)]
pub struct FileDropEvent {
    /// Pointer position in window logical pixels.
    pub position: Point,
    /// Pointer position relative to the target element's top-left corner.
    pub local: Point,
    /// Paths of the files being dragged or dropped.
    pub paths: Vec<PathBuf>,
}
