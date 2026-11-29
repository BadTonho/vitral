//! Size, spacing, placement and scrolling.

use super::Element;
use crate::{
    handles::ScrollHandle,
    prop::{IntoProp, Prop},
};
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

/// A change to a layout style computed by a reactive property.
pub(crate) type LayoutEdit = Box<dyn FnOnce(&mut LayoutStyle)>;

/// Which layout properties a reactive one sets, so a later value replaces it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutField {
    Width,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    Padding,
    Margin,
    RowGap,
    ColumnGap,
    Grow,
    Shrink,
    Basis,
    Inset,
}

pub(crate) struct LayoutBinding {
    fields: &'static [LayoutField],
    pub compute: Box<dyn Fn() -> LayoutEdit>,
}

impl Element {
    /// Stores a layout property: a value at once, a closure as a reactive binding.
    fn layout_prop<T: 'static>(
        mut self,
        fields: &'static [LayoutField],
        prop: Prop<T>,
        set: fn(&mut LayoutStyle, T),
    ) -> Self {
        // A value set later wins over a closure set earlier for the same property.
        for binding in &mut self.layout_bindings {
            if binding.fields.iter().all(|field| fields.contains(field)) {
                binding.fields = &[];
            }
        }
        self.layout_bindings
            .retain(|binding| !binding.fields.is_empty());
        match prop {
            Prop::Static(value) => set(&mut self.layout, value),
            Prop::Dynamic(compute) => self.layout_bindings.push(LayoutBinding {
                fields,
                compute: Box::new(move || {
                    let value = compute();
                    Box::new(move |style| set(style, value))
                }),
            }),
        }
        self
    }

    // ---- size ---------------------------------------------------------------------------

    pub fn width(self, width: impl IntoProp<Length>) -> Self {
        self.layout_prop(&[LayoutField::Width], width.into_prop(), |style, value| {
            style.width = value
        })
    }

    pub fn height(self, height: impl IntoProp<Length>) -> Self {
        self.layout_prop(
            &[LayoutField::Height],
            height.into_prop(),
            |style, value| style.height = value,
        )
    }

    /// Sets the width and height.
    pub fn size(self, width: impl IntoProp<Length>, height: impl IntoProp<Length>) -> Self {
        self.width(width).height(height)
    }

    pub fn min_width(self, width: impl IntoProp<Length>) -> Self {
        self.layout_prop(
            &[LayoutField::MinWidth],
            width.into_prop(),
            |style, value| style.min_width = value,
        )
    }

    pub fn min_height(self, height: impl IntoProp<Length>) -> Self {
        self.layout_prop(
            &[LayoutField::MinHeight],
            height.into_prop(),
            |style, value| style.min_height = value,
        )
    }

    pub fn max_width(self, width: impl IntoProp<Length>) -> Self {
        self.layout_prop(
            &[LayoutField::MaxWidth],
            width.into_prop(),
            |style, value| style.max_width = value,
        )
    }

    pub fn max_height(self, height: impl IntoProp<Length>) -> Self {
        self.layout_prop(
            &[LayoutField::MaxHeight],
            height.into_prop(),
            |style, value| style.max_height = value,
        )
    }

    /// Width divided by height, used when only one of them is known.
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        self.layout.aspect_ratio = Some(ratio);
        self
    }

    // ---- spacing ------------------------------------------------------------------------

    /// Space between the element's edge and its content.
    pub fn padding(self, padding: impl IntoProp<Edges>) -> Self {
        self.layout_prop(
            &[LayoutField::Padding],
            padding.into_prop(),
            |style, value| style.padding = value,
        )
    }

    /// Space around the element.
    pub fn margin(self, margin: impl IntoProp<Edges>) -> Self {
        self.layout_prop(
            &[LayoutField::Margin],
            margin.into_prop(),
            |style, value| style.margin = value,
        )
    }

    /// Space between children, in both directions.
    pub fn gap(self, gap: impl IntoProp<f32>) -> Self {
        self.layout_prop(
            &[LayoutField::RowGap, LayoutField::ColumnGap],
            gap.into_prop(),
            |style, value| {
                style.row_gap = value;
                style.column_gap = value;
            },
        )
    }

    pub fn row_gap(self, gap: impl IntoProp<f32>) -> Self {
        self.layout_prop(&[LayoutField::RowGap], gap.into_prop(), |style, value| {
            style.row_gap = value
        })
    }

    pub fn column_gap(self, gap: impl IntoProp<f32>) -> Self {
        self.layout_prop(
            &[LayoutField::ColumnGap],
            gap.into_prop(),
            |style, value| style.column_gap = value,
        )
    }

    // ---- placement ----------------------------------------------------------------------

    /// How much of the parent's free space this element takes, relative to its siblings.
    pub fn grow(self, grow: impl IntoProp<f32>) -> Self {
        self.layout_prop(&[LayoutField::Grow], grow.into_prop(), |style, value| {
            style.grow = value
        })
    }

    /// How much this element gives up when space is short, relative to its siblings.
    pub fn shrink(self, shrink: impl IntoProp<f32>) -> Self {
        self.layout_prop(
            &[LayoutField::Shrink],
            shrink.into_prop(),
            |style, value| style.shrink = value,
        )
    }

    /// The starting size along the parent's main axis, before growing or shrinking.
    pub fn basis(self, basis: impl IntoProp<Length>) -> Self {
        self.layout_prop(&[LayoutField::Basis], basis.into_prop(), |style, value| {
            style.basis = value
        })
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
    pub fn absolute(mut self, inset: impl IntoProp<Inset>) -> Self {
        self.layout.position = Position::Absolute;
        self.layout_prop(&[LayoutField::Inset], inset.into_prop(), |style, value| {
            style.inset = value
        })
    }

    /// Replaces every layout property at once, for cases the methods above do not cover.
    pub fn layout(mut self, layout: LayoutStyle) -> Self {
        self.layout_bindings.clear();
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
