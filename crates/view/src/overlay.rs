//! Content that floats over the interface, anchored to an element: what lists of choices,
//! popups and menus are made of.
//!
//! An overlay belongs to the element it is attached to with
//! [`Element::overlay`](crate::Element::overlay): keys and actions travel from it through
//! that element, and it closes when the element is removed, hidden or disabled. It is drawn
//! over everything, without being clipped by the elements around its owner, and placed
//! next to its anchor, moving to the other side and shrinking when the window is too
//! small. Presses, the wheel and scrolling into view stay inside it.
//!
//! Escape closes the overlay on top, as does a press outside it and its anchor, or the
//! window losing focus. Closing it while it has focus gives focus back to what had it
//! before.

use crate::{
    builder::{Element, View},
    control::ElementRef,
};
use vitral_core::{Point, Rect, Size};
use vitral_reactive::Signal;

/// The side of its anchor an overlay opens on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

/// How an overlay lines up with its anchor across the side it opens on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OverlayAlign {
    #[default]
    Start,
    Center,
    End,
}

/// Where an overlay opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub side: Side,
    pub align: OverlayAlign,
    /// The space between the anchor and the overlay.
    pub offset: f32,
    /// Whether to open on the opposite side when that one has more room and this one is
    /// too small.
    pub flip: bool,
}

impl Default for Placement {
    fn default() -> Self {
        Self::new(Side::Bottom, OverlayAlign::Start)
    }
}

impl Placement {
    pub fn new(side: Side, align: OverlayAlign) -> Self {
        Self {
            side,
            align,
            offset: 4.0,
            flip: true,
        }
    }

    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    pub fn flip(mut self, flip: bool) -> Self {
        self.flip = flip;
        self
    }
}

/// What a press outside an overlay does besides closing it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OutsidePress {
    /// Only closes the overlay, so the press does nothing to what is under it.
    #[default]
    Consume,
    /// Also reaches what is under it.
    PassThrough,
}

/// What Tab does while focus is in an overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OverlayTab {
    /// Closes the overlay and moves on from the element focus returns to.
    #[default]
    Dismiss,
    /// Stays inside the overlay.
    Trap,
}

/// Why an overlay closed itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DismissReason {
    Escape,
    OutsidePress,
    Tab,
    WindowFocusLost,
    /// The owner was hidden or disabled, or the anchor scrolled out of sight.
    AnchorGone,
}

pub(crate) type Content = Box<dyn FnMut() -> Element>;

/// A floating layer: attach it with [`Element::overlay`](crate::Element::overlay).
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_view::{Overlay, container, text};
///
/// let open = signal(false);
/// let help = container(text("?"))
///     .on_click(move |_| open.update(|open| *open = !*open))
///     .overlay(Overlay::new(open, || text("Press ? again to close")));
/// ```
#[must_use = "an overlay does nothing until it is attached to an element"]
pub struct Overlay {
    pub(crate) open: Signal<bool>,
    pub(crate) content: Content,
    pub(crate) options: OverlayOptions,
}

pub(crate) struct OverlayOptions {
    pub anchor: Option<ElementRef>,
    pub placement: Placement,
    pub match_anchor_width: bool,
    pub outside_press: OutsidePress,
    pub tab: OverlayTab,
    pub initial_focus: Option<ElementRef>,
    pub on_dismiss: Option<Box<dyn FnMut(DismissReason)>>,
}

impl Overlay {
    /// Shows what `content` builds while `open` is true. It is built each time the overlay
    /// opens. Closing it by itself sets `open` to false.
    pub fn new<V: View>(open: Signal<bool>, mut content: impl FnMut() -> V + 'static) -> Self {
        Self {
            open,
            content: Box::new(move || content().into_element()),
            options: OverlayOptions {
                anchor: None,
                placement: Placement::default(),
                match_anchor_width: false,
                outside_press: OutsidePress::default(),
                tab: OverlayTab::default(),
                initial_focus: None,
                on_dismiss: None,
            },
        }
    }

    /// Places the overlay next to this element rather than its owner. Presses on the
    /// anchor do not count as outside.
    pub fn anchor_to(mut self, anchor: ElementRef) -> Self {
        self.options.anchor = Some(anchor);
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.options.placement = placement;
        self
    }

    /// Makes the overlay at least as wide as its anchor.
    pub fn match_anchor_width(mut self) -> Self {
        self.options.match_anchor_width = true;
        self
    }

    pub fn outside_press(mut self, outside_press: OutsidePress) -> Self {
        self.options.outside_press = outside_press;
        self
    }

    pub fn on_tab(mut self, tab: OverlayTab) -> Self {
        self.options.tab = tab;
        self
    }

    /// Moves focus to this element of the content when the overlay opens.
    pub fn initial_focus(mut self, element: ElementRef) -> Self {
        self.options.initial_focus = Some(element);
        self
    }

    /// Runs when the overlay closes itself. Setting `open` to false does not run it.
    pub fn on_dismiss(mut self, handler: impl FnMut(DismissReason) + 'static) -> Self {
        self.options.on_dismiss = Some(Box::new(handler));
        self
    }
}

/// The space kept between an overlay and the edges of the window.
pub(crate) const WINDOW_MARGIN: f32 = 4.0;

/// Where an overlay goes and how large it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Position {
    pub origin: Point,
    /// The largest the overlay may be. It depends only on the anchor and the window, so
    /// applying it never changes the choice it comes from.
    pub max: Size,
    pub side: Side,
}

/// Places an overlay of `size` next to `anchor` in a window of `window`.
pub(crate) fn place(anchor: Rect, size: Size, window: Size, placement: Placement) -> Position {
    let offset = placement.offset;
    let room = |side: Side| {
        let space = match side {
            Side::Top => anchor.origin.y,
            Side::Bottom => window.height - anchor.bottom(),
            Side::Left => anchor.origin.x,
            Side::Right => window.width - anchor.right(),
        };
        (space - offset - WINDOW_MARGIN).max(0.0)
    };
    let opposite = match placement.side {
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    };
    let vertical = matches!(placement.side, Side::Top | Side::Bottom);
    let wanted = if vertical { size.height } else { size.width };
    let side =
        if placement.flip && wanted > room(placement.side) && room(opposite) > room(placement.side)
        {
            opposite
        } else {
            placement.side
        };
    let along = if placement.flip {
        room(placement.side).max(room(opposite))
    } else {
        room(placement.side)
    };
    let across = (if vertical {
        window.width
    } else {
        window.height
    } - 2.0 * WINDOW_MARGIN)
        .max(0.0);
    let max = if vertical {
        Size::new(across, along)
    } else {
        Size::new(along, across)
    };
    let width = size.width.min(max.width);
    let height = size.height.min(room(side)).max(0.0);
    let (width, height) = if vertical {
        (width, height)
    } else {
        (size.width.min(room(side)), size.height.min(max.height))
    };
    // Along the side it opens on.
    let main = match side {
        Side::Top => anchor.origin.y - offset - height,
        Side::Bottom => anchor.bottom() + offset,
        Side::Left => anchor.origin.x - offset - width,
        Side::Right => anchor.right() + offset,
    };
    // Across it, shifted to stay inside the window.
    let (start, anchor_length, length, limit) = if vertical {
        (anchor.origin.x, anchor.size.width, width, window.width)
    } else {
        (anchor.origin.y, anchor.size.height, height, window.height)
    };
    let aligned = match placement.align {
        OverlayAlign::Start => start,
        OverlayAlign::Center => start + (anchor_length - length) / 2.0,
        OverlayAlign::End => start + anchor_length - length,
    };
    let cross = aligned
        .min(limit - WINDOW_MARGIN - length)
        .max(WINDOW_MARGIN);
    let origin = if vertical {
        Point::new(cross, main)
    } else {
        Point::new(main, cross)
    };
    Position {
        // Whole pixels keep text sharp.
        origin: Point::new(origin.x.round(), origin.y.round()),
        max,
        side,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size {
        width: 400.0,
        height: 300.0,
    };

    fn below() -> Placement {
        Placement::new(Side::Bottom, OverlayAlign::Start)
    }

    #[test]
    fn it_opens_below_when_it_fits() {
        let placed = place(
            Rect::new(20.0, 30.0, 100.0, 20.0),
            Size::new(150.0, 100.0),
            WINDOW,
            below(),
        );
        assert_eq!(placed.origin, Point::new(20.0, 54.0));
        assert_eq!(placed.side, Side::Bottom);
        // Below: 300 - 50 - 4 - 4.
        assert_eq!(placed.max, Size::new(392.0, 242.0));
    }

    #[test]
    fn it_flips_to_the_side_with_more_room() {
        let anchor = Rect::new(20.0, 250.0, 100.0, 20.0);
        let placed = place(anchor, Size::new(150.0, 100.0), WINDOW, below());
        assert_eq!(placed.side, Side::Top);
        assert_eq!(placed.origin.y, 146.0);
        let stays = place(anchor, Size::new(150.0, 100.0), WINDOW, below().flip(false));
        assert_eq!(stays.side, Side::Bottom);
        assert_eq!(stays.max.height, 22.0);
    }

    #[test]
    fn too_large_for_either_side_it_takes_the_larger_and_its_height() {
        let anchor = Rect::new(20.0, 100.0, 100.0, 20.0);
        let placed = place(anchor, Size::new(150.0, 900.0), WINDOW, below());
        assert_eq!(placed.side, Side::Bottom);
        assert_eq!(placed.max.height, 172.0);
        assert_eq!(placed.origin.y, 124.0);
        // The same answer once the size is limited.
        let again = place(anchor, Size::new(150.0, 172.0), WINDOW, below());
        assert_eq!(again, placed);
    }

    #[test]
    fn it_shifts_across_to_stay_in_the_window() {
        let anchor = Rect::new(350.0, 10.0, 40.0, 20.0);
        let size = Size::new(150.0, 50.0);
        assert_eq!(place(anchor, size, WINDOW, below()).origin.x, 246.0);
        let end = Placement::new(Side::Bottom, OverlayAlign::End);
        assert_eq!(
            place(Rect::new(10.0, 10.0, 40.0, 20.0), size, WINDOW, end)
                .origin
                .x,
            4.0
        );
        let center = Placement::new(Side::Bottom, OverlayAlign::Center);
        assert_eq!(
            place(Rect::new(180.0, 10.0, 40.0, 20.0), size, WINDOW, center)
                .origin
                .x,
            125.0
        );
    }

    #[test]
    fn it_opens_beside_the_anchor_too() {
        let right = Placement::new(Side::Right, OverlayAlign::Start);
        let placed = place(
            Rect::new(300.0, 20.0, 80.0, 20.0),
            Size::new(100.0, 50.0),
            WINDOW,
            right,
        );
        assert_eq!(placed.side, Side::Left);
        assert_eq!(placed.origin, Point::new(196.0, 20.0));
    }
}
