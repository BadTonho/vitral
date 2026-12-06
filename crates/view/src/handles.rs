//! Handles that connect application code to the state the tree keeps for an element: focus,
//! scrolling and interaction. They are `Copy`, backed by signals, so reading them in a
//! closure property makes it update when the state changes.

use vitral_core::{Point, Rect, Size};
use vitral_reactive::{Signal, signal};
use vitral_theme::InteractionState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FocusState {
    pub focused: bool,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FocusRequest {
    #[default]
    None,
    Focus,
    Blur,
}

/// Controls redraws of a [`gpu_surface`](crate::gpu_surface) element.
///
/// Cheap and `Copy`, backed by a signal. Call [`GpuSurfaceHandle::request_redraw`] when
/// application state inside a custom `wgpu` renderer changes and the surface should paint
/// a new frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuSurfaceHandle {
    pub(crate) tick: Signal<u64>,
}

impl GpuSurfaceHandle {
    pub fn new() -> Self {
        Self { tick: signal(0) }
    }

    /// Asks the window to repaint the surface on the next frame.
    pub fn request_redraw(self) {
        self.tick.update(|n| *n = n.wrapping_add(1));
    }
}

impl Default for GpuSurfaceHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// Where a [`native_host`](crate::native_host) element is on screen, in logical pixels of
/// the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NativeBounds {
    /// The area the element reserved, inside its padding.
    pub rect: Rect,
    /// The part of `rect` not cut off by clipping ancestors, such as a scroll container.
    /// Content drawn outside the scene should be clipped to it.
    pub visible: Rect,
    /// Whether anything is drawn over the area, such as a menu, popover or dialog. Native
    /// content always shows above the interface, so it should step aside while covered.
    pub covered: bool,
}

impl NativeBounds {
    /// Whether any of the area can be seen: it was painted, is not clipped away entirely and
    /// nothing covers it.
    pub fn is_shown(&self) -> bool {
        !self.covered && self.visible.size.width > 0.0 && self.visible.size.height > 0.0
    }
}

/// Connects a [`native_host`](crate::native_host) element to the code that puts native
/// content, such as a webview or a video player's child window, over it.
///
/// Cheap and `Copy`. [`NativeHostHandle::bounds`] is `None` until the element is painted,
/// and again once it is hidden, faded out or removed from the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeHostHandle {
    pub(crate) id: u64,
    pub(crate) bounds: Signal<Option<NativeBounds>>,
}

impl NativeHostHandle {
    pub fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            bounds: signal(None),
        }
    }

    /// A number that identifies the host for as long as the program runs.
    pub fn id(self) -> u64 {
        self.id
    }

    /// Where the element is and what of it shows; reading it in an effect follows changes.
    pub fn bounds(self) -> Option<NativeBounds> {
        self.bounds.get()
    }

    /// Like [`NativeHostHandle::bounds`], without following changes.
    pub fn bounds_untracked(self) -> Option<NativeBounds> {
        self.bounds.get_untracked()
    }

    /// The signal behind [`NativeHostHandle::bounds`].
    pub fn bounds_signal(self) -> Signal<Option<NativeBounds>> {
        self.bounds
    }
}

impl Default for NativeHostHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// Keyboard focus of one element: attach it with [`Element::focus`](crate::Element::focus),
/// then read or change the focus from anywhere.
///
/// ```
/// use vitral_view::{FocusHandle, text_edit};
/// use vitral_reactive::signal;
///
/// let search = FocusHandle::new();
/// let query = signal(String::new());
/// let field = text_edit(query).focus(search);
/// // Later, for example from a shortcut handler:
/// search.focus();
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusHandle {
    pub(crate) state: Signal<FocusState>,
    pub(crate) request: Signal<FocusRequest>,
}

impl FocusHandle {
    /// A handle owned by the scope that is running, usually the view function.
    pub fn new() -> Self {
        Self {
            state: signal(FocusState::default()),
            request: signal(FocusRequest::None),
        }
    }

    /// Moves keyboard focus to the element, as if the user tabbed to it, so its focus ring
    /// shows.
    pub fn focus(self) {
        self.request.set(FocusRequest::Focus);
    }

    /// Removes focus from the element, if it has it.
    pub fn blur(self) {
        self.request.set(FocusRequest::Blur);
    }

    /// Whether the element has focus. Reactive.
    pub fn is_focused(self) -> bool {
        self.state.with(|state| state.focused)
    }

    /// Whether the element has focus that came from the keyboard, so a focus ring should
    /// show. Reactive.
    pub fn is_focus_visible(self) -> bool {
        self.state.with(|state| state.focused && state.visible)
    }
}

impl Default for FocusHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// The size of a scroll container and how far it can scroll, from the last layout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollMetrics {
    /// The visible area.
    pub viewport: Size,
    /// The largest offset on each axis; zero where the content fits.
    pub range: Size,
}

impl ScrollMetrics {
    /// The size of the whole content.
    pub fn content(&self) -> Size {
        Size::new(
            self.viewport.width + self.range.width,
            self.viewport.height + self.range.height,
        )
    }

    /// `offset` limited to the range.
    pub fn clamp(&self, offset: Point) -> Point {
        let axis = |value: f32, max: f32| {
            if value.is_finite() {
                value.clamp(0.0, max.max(0.0))
            } else {
                0.0
            }
        };
        Point::new(
            axis(offset.x, self.range.width),
            axis(offset.y, self.range.height),
        )
    }
}

/// The scroll position of a scroll container: attach it with
/// [`Element::scroll_with`](crate::Element::scroll_with).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollHandle {
    pub(crate) offset: Signal<Point>,
    pub(crate) metrics: Signal<ScrollMetrics>,
}

impl ScrollHandle {
    pub fn new() -> Self {
        Self {
            offset: signal(Point::default()),
            metrics: signal(ScrollMetrics::default()),
        }
    }

    /// How far the content is scrolled: `x` to the left, `y` up. Reactive.
    pub fn offset(self) -> Point {
        self.offset.get()
    }

    /// The viewport size and scroll range. Reactive.
    pub fn metrics(self) -> ScrollMetrics {
        self.metrics.get()
    }

    /// Scrolls to `offset`. It is limited to the range when the container is next laid out,
    /// so an offset set before the content exists still applies once it does.
    pub fn scroll_to(self, offset: Point) {
        self.offset.set(offset);
    }

    /// Scrolls by `delta` from the current position, within the range.
    pub fn scroll_by(self, delta: Point) {
        let metrics = self.metrics.get_untracked();
        let current = metrics.clamp(self.offset.get_untracked());
        self.offset
            .set(metrics.clamp(Point::new(current.x + delta.x, current.y + delta.y)));
    }

    /// Scrolls as little as possible to show `rect`, given relative to the top-left corner
    /// of the content. A rectangle larger than the viewport shows its top-left part.
    pub fn scroll_into_view(self, rect: Rect) {
        let metrics = self.metrics.get_untracked();
        let current = metrics.clamp(self.offset.get_untracked());
        let next = Point::new(
            reveal(
                current.x,
                metrics.viewport.width,
                rect.origin.x,
                rect.size.width,
            ),
            reveal(
                current.y,
                metrics.viewport.height,
                rect.origin.y,
                rect.size.height,
            ),
        );
        if next != current {
            self.offset.set(next);
        }
    }
}

impl Default for ScrollHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// The offset along one axis that shows `start..start + length` in a viewport of `viewport`.
pub(crate) fn reveal(offset: f32, viewport: f32, start: f32, length: f32) -> f32 {
    if start < offset || length > viewport {
        start
    } else if start + length > offset + viewport {
        start + length - viewport
    } else {
        offset
    }
}

/// Whether an element is hovered, pressed, focused or disabled: attach it with
/// [`Element::interaction`](crate::Element::interaction) and read it in closure properties
/// to style each state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interaction {
    pub(crate) state: Signal<InteractionState>,
}

impl Interaction {
    pub fn new() -> Self {
        Self {
            state: signal(InteractionState::default()),
        }
    }

    /// The whole state. Reactive.
    pub fn get(self) -> InteractionState {
        self.state.get()
    }

    pub fn is_hovered(self) -> bool {
        self.state.with(|state| state.hovered)
    }

    pub fn is_pressed(self) -> bool {
        self.state.with(|state| state.pressed)
    }

    pub fn is_focused(self) -> bool {
        self.state.with(|state| state.focused)
    }

    pub fn is_focus_visible(self) -> bool {
        self.state.with(|state| state.focus_visible)
    }

    pub fn is_disabled(self) -> bool {
        self.state.with(|state| state.disabled)
    }
}

impl Default for Interaction {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revealing_moves_as_little_as_possible() {
        // Already visible.
        assert_eq!(reveal(100.0, 50.0, 110.0, 10.0), 100.0);
        // Above: align its start.
        assert_eq!(reveal(100.0, 50.0, 80.0, 10.0), 80.0);
        // Below: align its end.
        assert_eq!(reveal(100.0, 50.0, 160.0, 10.0), 120.0);
        // Too large: show its start.
        assert_eq!(reveal(100.0, 50.0, 160.0, 90.0), 160.0);
    }

    #[test]
    fn scrolling_by_stays_within_the_range() {
        let scope = vitral_reactive::Scope::new();
        scope.run(|| {
            let handle = ScrollHandle::new();
            handle.metrics.set(ScrollMetrics {
                viewport: Size::new(100.0, 100.0),
                range: Size::new(0.0, 300.0),
            });
            handle.scroll_by(Point::new(50.0, 500.0));
            assert_eq!(handle.offset(), Point::new(0.0, 300.0));
            handle.scroll_by(Point::new(0.0, -50.0));
            assert_eq!(handle.offset(), Point::new(0.0, 250.0));
            handle.scroll_into_view(Rect::new(0.0, 10.0, 10.0, 10.0));
            assert_eq!(handle.offset(), Point::new(0.0, 10.0));
            assert_eq!(handle.metrics().content(), Size::new(100.0, 400.0));
            // Offsets set before layout are kept as they are.
            handle.scroll_to(Point::new(0.0, 9999.0));
            assert_eq!(handle.offset(), Point::new(0.0, 9999.0));
        });
        scope.dispose();
    }
}
