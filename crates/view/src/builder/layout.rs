//! Size, spacing, placement and scrolling.

use super::Element;
use crate::{handles::ScrollHandle, prop::IntoProp};
use vitral_core::Edges;
use vitral_layout::{
    Align, Display, Inset, Justify, LayoutStyle, Length, Overflow, Position, Track,
};

/// The directions a scroll container scrolls in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollAxes {
    Vertical,
    Horizontal,
    Both,
}

impl ScrollAxes {
    pub fn vertical(self) -> bool {
        matches!(self, ScrollAxes::Vertical | ScrollAxes::Both)
    }

    pub fn horizontal(self) -> bool {
        matches!(self, ScrollAxes::Horizontal | ScrollAxes::Both)
    }
}

impl Element {
    // ---- size ---------------------------------------------------------------------------

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.layout.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.layout.height = height.into();
        self
    }

    /// Sets the width and height.
    pub fn size(self, width: impl Into<Length>, height: impl Into<Length>) -> Self {
        self.width(width).height(height)
    }

    pub fn min_width(mut self, width: impl Into<Length>) -> Self {
        self.layout.min_width = width.into();
        self
    }

    pub fn min_height(mut self, height: impl Into<Length>) -> Self {
        self.layout.min_height = height.into();
        self
    }

    pub fn max_width(mut self, width: impl Into<Length>) -> Self {
        self.layout.max_width = width.into();
        self
    }

    pub fn max_height(mut self, height: impl Into<Length>) -> Self {
        self.layout.max_height = height.into();
        self
    }

    /// Width divided by height, used when only one of them is known.
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        self.layout.aspect_ratio = Some(ratio);
        self
    }

    // ---- spacing ------------------------------------------------------------------------

    /// Space between the element's edge and its content.
    pub fn padding(mut self, padding: impl Into<Edges>) -> Self {
        self.layout.padding = padding.into();
        self
    }

    /// Space around the element.
    pub fn margin(mut self, margin: impl Into<Edges>) -> Self {
        self.layout.margin = margin.into();
        self
    }

    /// Space between children, in both directions.
    pub fn gap(mut self, gap: f32) -> Self {
        self.layout.row_gap = gap;
        self.layout.column_gap = gap;
        self
    }

    pub fn row_gap(mut self, gap: f32) -> Self {
        self.layout.row_gap = gap;
        self
    }

    pub fn column_gap(mut self, gap: f32) -> Self {
        self.layout.column_gap = gap;
        self
    }

    // ---- placement ----------------------------------------------------------------------

    /// How much of the parent's free space this element takes, relative to its siblings.
    pub fn grow(mut self, grow: f32) -> Self {
        self.layout.grow = grow;
        self
    }

    /// How much this element gives up when space is short, relative to its siblings.
    pub fn shrink(mut self, shrink: f32) -> Self {
        self.layout.shrink = shrink;
        self
    }

    /// The starting size along the parent's main axis, before growing or shrinking.
    pub fn basis(mut self, basis: impl Into<Length>) -> Self {
        self.layout.basis = basis.into();
        self
    }

    /// Placement of the children across the main axis.
    pub fn align_items(mut self, align: Align) -> Self {
        self.layout.align_items = Some(align);
        self
    }

    /// Overrides the parent's `align_items` for this element.
    pub fn align_self(mut self, align: Align) -> Self {
        self.layout.align_self = Some(align);
        self
    }

    /// Distribution of free space along the main axis.
    pub fn justify(mut self, justify: Justify) -> Self {
        self.layout.justify_content = Some(justify);
        self
    }

    /// Centers the children on both axes.
    pub fn center(self) -> Self {
        self.align_items(Align::Center).justify(Justify::Center)
    }

    /// Lets children move to a new line when they do not fit.
    pub fn wrap(mut self) -> Self {
        self.layout.wrap = true;
        self
    }

    /// Places the children in a grid with these columns, and these rows if given.
    pub fn grid(mut self, columns: Vec<Track>, rows: Vec<Track>) -> Self {
        self.layout.display = Display::Grid;
        self.layout.grid_columns = columns;
        self.layout.grid_rows = rows;
        self
    }

    /// Takes the element out of its parent's flow and places it at `inset` from the
    /// parent's edges. Sides left as `None` are free.
    pub fn absolute(mut self, inset: Inset) -> Self {
        self.layout.position = Position::Absolute;
        self.layout.inset = inset;
        self
    }

    /// Replaces every layout property at once, for cases the methods above do not cover.
    pub fn layout(mut self, layout: LayoutStyle) -> Self {
        self.layout = layout;
        self
    }

    /// Hides the element and its children, taking no space, while `hidden` is true.
    pub fn hidden(mut self, hidden: impl IntoProp<bool>) -> Self {
        self.hidden = Some(hidden.into_prop());
        self
    }

    // ---- scrolling ----------------------------------------------------------------------

    /// Lets the content scroll when it does not fit, with the wheel, the scrollbars and the
    /// scrolling keys. The element's own size then comes from its parent or its size
    /// properties, not from its content, and its children keep their size instead of
    /// shrinking to fit.
    pub fn scroll(self, axes: ScrollAxes) -> Self {
        self.scroll_with(ScrollHandle::new(), axes)
    }

    /// Like [`Element::scroll`], with a handle to read and change the scroll position.
    pub fn scroll_with(mut self, handle: ScrollHandle, axes: ScrollAxes) -> Self {
        let overflow = |scrolls: bool| {
            if scrolls {
                Overflow::Scroll
            } else {
                Overflow::Clip
            }
        };
        self.layout.overflow_x = overflow(axes.horizontal());
        self.layout.overflow_y = overflow(axes.vertical());
        self.clip = true;
        self.scroll = Some((handle, axes));
        self
    }
}
