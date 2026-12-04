//! Lists that build only the rows that can be seen, for any number of rows.

use crate::{
    builder::{Element, ScrollAxes, View, column, dynamic, empty, for_each},
    handles::ScrollHandle,
};
use std::{ops::Range, rc::Rc};
use vitral_core::Point;
use vitral_reactive::memo;

/// How tall the rows of a [`virtual_list`] are. Heights must be known without building the
/// rows, so the list can tell which rows are visible.
#[derive(Clone)]
pub enum ItemHeight {
    /// Every row has this height, in logical pixels.
    Fixed(f32),
    /// The height of the row at each index. It may read signals; the list follows them.
    Variable(Rc<dyn Fn(usize) -> f32>),
}

impl ItemHeight {
    /// Rows whose height the closure gives.
    pub fn variable(height: impl Fn(usize) -> f32 + 'static) -> Self {
        ItemHeight::Variable(Rc::new(height))
    }

    fn height(&self, index: usize) -> f32 {
        let height = match self {
            ItemHeight::Fixed(height) => *height,
            ItemHeight::Variable(height) => height(index),
        };
        if height.is_finite() {
            height.max(0.0)
        } else {
            0.0
        }
    }

    /// Where the row at `index` starts, from the top of the list.
    pub fn offset(&self, index: usize) -> f32 {
        match self {
            ItemHeight::Fixed(_) => index as f32 * self.height(0),
            ItemHeight::Variable(_) => (0..index).map(|row| self.height(row)).sum(),
        }
    }

    /// The height of `len` rows.
    pub fn total(&self, len: usize) -> f32 {
        self.offset(len)
    }
}

/// Where the rows of a list are, computed once per change of length or heights.
#[derive(Clone)]
enum Rows {
    /// `len` rows of one height: positions are computed, nothing is stored.
    Fixed { height: f32, len: usize },
    /// The start of each row and, last, the end of the list.
    Variable(Rc<[f32]>),
}

impl PartialEq for Rows {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Rows::Fixed { height, len }, Rows::Fixed { height: h, len: l }) => {
                height == h && len == l
            }
            (Rows::Variable(a), Rows::Variable(b)) => a == b,
            _ => false,
        }
    }
}

impl Rows {
    fn new(height: &ItemHeight, len: usize) -> Self {
        match height {
            ItemHeight::Fixed(_) => Rows::Fixed {
                height: height.height(0),
                len,
            },
            ItemHeight::Variable(_) => {
                let mut starts = Vec::with_capacity(len + 1);
                let mut top = 0.0;
                starts.push(top);
                for index in 0..len {
                    top += height.height(index);
                    starts.push(top);
                }
                Rows::Variable(starts.into())
            }
        }
    }

    fn len(&self) -> usize {
        match self {
            Rows::Fixed { len, .. } => *len,
            Rows::Variable(starts) => starts.len().saturating_sub(1),
        }
    }

    /// The top and bottom of the row at `index`.
    fn span(&self, index: usize) -> (f32, f32) {
        match self {
            Rows::Fixed { height, .. } => (index as f32 * height, (index + 1) as f32 * height),
            Rows::Variable(starts) => (
                starts.get(index).copied().unwrap_or(0.0),
                starts.get(index + 1).copied().unwrap_or(0.0),
            ),
        }
    }

    fn total(&self) -> f32 {
        match self {
            Rows::Fixed { height, len } => *len as f32 * height,
            Rows::Variable(starts) => starts.last().copied().unwrap_or(0.0),
        }
    }

    /// The rows that overlap `top..bottom`.
    fn visible(&self, top: f32, bottom: f32) -> Range<usize> {
        let len = self.len();
        match self {
            Rows::Fixed { height, .. } => {
                if *height <= 0.0 || bottom <= top {
                    return 0..0;
                }
                let first = ((top / height).floor().max(0.0) as usize).min(len);
                let last = ((bottom / height).ceil().max(0.0) as usize).min(len);
                first..last.max(first)
            }
            Rows::Variable(starts) => {
                let first = starts
                    .partition_point(|start| *start <= top)
                    .saturating_sub(1)
                    .min(len);
                let last = starts.partition_point(|start| *start < bottom).min(len);
                first..last.max(first)
            }
        }
    }
}

/// A vertical list that builds only the rows in view, plus a margin, so it stays fast with
/// millions of rows. See [`virtual_list`].
#[must_use = "a list does nothing until it is part of a view"]
pub struct VirtualList {
    len: Rc<dyn Fn() -> usize>,
    height: ItemHeight,
    row: Rc<dyn Fn(usize) -> Element>,
    handle: Option<ScrollHandle>,
    overscan: f32,
    axes: ScrollAxes,
}

/// A scrolling list of `len()` rows, each built by `row` from its index when it comes into
/// view and removed when it leaves. `len` may read signals; rows that stay in view are kept.
///
/// The list fills the space its parent gives it, so give it a size or let it grow:
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_view::{ItemHeight, View, text, virtual_list};
///
/// let lines = signal((0..100_000).map(|n| format!("Line {n}")).collect::<Vec<_>>());
/// let list = virtual_list(
///     move || lines.with(Vec::len),
///     ItemHeight::Fixed(20.0),
///     move |index| text(lines.with(|lines| lines[index].clone())),
/// )
/// .into_element()
/// .grow(1.0);
/// ```
pub fn virtual_list<V: View>(
    len: impl Fn() -> usize + 'static,
    height: ItemHeight,
    row: impl Fn(usize) -> V + 'static,
) -> VirtualList {
    VirtualList {
        len: Rc::new(len),
        height,
        row: Rc::new(move |index| row(index).into_element()),
        handle: None,
        overscan: 200.0,
        axes: ScrollAxes::Vertical,
    }
}

impl VirtualList {
    /// Permit horizontal scrolling for wide rows, while virtualizing vertically.
    pub fn horizontal_scroll(mut self) -> Self {
        self.axes = ScrollAxes::Both;
        self
    }
    /// Connects the list's scroll position to `handle`, for example to scroll to a row with
    /// [`VirtualList::scroll_to_index`].
    pub fn handle(mut self, handle: ScrollHandle) -> Self {
        self.handle = Some(handle);
        self
    }

    /// How many logical pixels of rows to build beyond each edge of the view, so fast
    /// scrolling shows rows at once. 200 by default.
    pub fn overscan(mut self, pixels: f32) -> Self {
        self.overscan = if pixels.is_finite() {
            pixels.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Scrolls the list attached to `handle` so the row at `index` is in view.
    pub fn scroll_to_index(handle: ScrollHandle, height: &ItemHeight, index: usize) {
        let top = height.offset(index);
        handle.scroll_into_view(vitral_core::Rect::new(0.0, top, 0.0, height.height(index)));
        // Before the first layout the viewport is unknown: aim the top at the row.
        if handle.metrics.get_untracked().viewport.height == 0.0 {
            handle.scroll_to(Point::new(0.0, top));
        }
    }
}

impl View for VirtualList {
    fn into_element(self) -> Element {
        let VirtualList {
            len,
            height,
            row,
            handle,
            overscan,
            axes,
        } = self;
        let handle = handle.unwrap_or_default();
        let layout = memo(move || Rows::new(&height, len()));
        let range = memo(move || {
            let top = handle.offset.with(|offset| offset.y).max(0.0);
            let viewport = handle.metrics.with(|metrics| metrics.viewport.height);
            layout.with(|rows| rows.visible(top - overscan, top + viewport + overscan))
        });
        // Rows are matched by index and height, so a row whose height changes is built again.
        let rows = for_each(
            move || {
                let range = range.get();
                layout.with(|rows| {
                    range
                        .map(|index| {
                            let (top, bottom) = rows.span(index);
                            (index, bottom - top)
                        })
                        .collect::<Vec<_>>()
                })
            },
            |(index, height)| (*index, height.to_bits()),
            move |(index, height)| column(row(index)).height(height),
        );
        // The rows stay in the normal flow, between two spacers as tall as the rows above and
        // below them, so the content is as tall as the whole list and scrolls as one.
        let above = dynamic(move || {
            let range = range.get();
            empty().height(layout.with(|rows| rows.span(range.start).0))
        });
        let below = dynamic(move || {
            let range = range.get();
            let height = layout.with(|rows| {
                let end = if range.is_empty() {
                    rows.span(range.start).0
                } else {
                    rows.span(range.end - 1).1
                };
                (rows.total() - end).max(0.0)
            });
            empty().height(height)
        });
        column((above, rows, below))
            .scroll_with(handle, axes)
            .focusable()
            .tab_stop(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_rows_overlap_the_range() {
        for rows in [
            Rows::new(&ItemHeight::Fixed(10.0), 100),
            Rows::new(&ItemHeight::variable(|_| 10.0), 100),
        ] {
            assert_eq!(rows.visible(0.0, 25.0), 0..3);
            assert_eq!(rows.visible(15.0, 25.0), 1..3);
            assert_eq!(rows.visible(-50.0, 5.0), 0..1);
            assert_eq!(rows.visible(995.0, 2000.0), 99..100);
            assert_eq!(rows.visible(2000.0, 3000.0), 100..100);
            assert_eq!(rows.total(), 1000.0);
            assert_eq!(rows.span(3), (30.0, 40.0));
        }
        assert_eq!(
            Rows::new(&ItemHeight::Fixed(10.0), 0).visible(0.0, 100.0),
            0..0
        );
        assert_eq!(
            Rows::new(&ItemHeight::Fixed(0.0), 5).visible(0.0, 100.0),
            0..0
        );
    }

    #[test]
    fn variable_heights_add_up() {
        let height = ItemHeight::variable(|index| if index % 2 == 0 { 10.0 } else { 30.0 });
        assert_eq!(height.offset(3), 50.0);
        assert_eq!(height.total(4), 80.0);
        let rows = Rows::new(&height, 4);
        assert_eq!(rows.visible(12.0, 45.0), 1..3);
        let broken = ItemHeight::variable(|_| f32::NAN);
        assert_eq!(broken.total(10), 0.0);
    }
}
