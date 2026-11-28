//! Layout properties, independent of the engine that computes them.

use vitral_core::Edges;

/// How a node lays out its children.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    /// Children follow each other along [`LayoutStyle::direction`].
    #[default]
    Flex,
    /// Children are placed in the rows and columns of a grid.
    Grid,
    /// The node and its children take no space and are not shown.
    None,
}

/// The main axis of a flex container.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

/// A size along one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /// Sized by the content and the layout rules.
    #[default]
    Auto,
    /// Logical pixels.
    Px(f32),
    /// A fraction of the parent's size, from 0.0 to 1.0.
    Percent(f32),
}

impl From<f32> for Length {
    fn from(pixels: f32) -> Self {
        Length::Px(pixels)
    }
}

/// How items are placed across the main axis, or how one item overrides that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    End,
    Center,
    /// Fill the cross axis.
    Stretch,
    /// Line up the first lines of text.
    Baseline,
}

/// How free space along the main axis is distributed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    End,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// Whether a node takes part in its parent's layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Relative,
    /// Taken out of the flow and placed by [`LayoutStyle::inset`] relative to the parent.
    Absolute,
}

/// Distances from the parent's edges for absolutely positioned nodes. `None` leaves the side
/// free.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inset {
    pub top: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
    pub left: Option<f32>,
}

/// What happens to content that does not fit inside a node, along one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overflow {
    /// The content is shown outside the node and makes the node grow to fit it, as usual.
    #[default]
    Visible,
    /// The content is cut off at the node's edge, but still makes the node grow to fit it.
    Clip,
    /// The node may be smaller than its content, which can be scrolled. See
    /// [`LayoutTree::scroll_range`](crate::LayoutTree::scroll_range).
    Scroll,
}

/// The size of one grid row or column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Px(f32),
    Percent(f32),
    /// A share of the free space: `Fr(1.0)` and `Fr(2.0)` split it one to two.
    Fr(f32),
    /// Sized by the content.
    Auto,
}

/// How a node is sized and how it places its children.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutStyle {
    pub display: Display,
    pub direction: Direction,
    /// Whether flex items move to a new line when they do not fit.
    pub wrap: bool,
    /// Space between columns (flex items in a row, or grid columns).
    pub column_gap: f32,
    /// Space between rows (flex items in a column, or grid rows).
    pub row_gap: f32,
    pub padding: Edges,
    pub margin: Edges,
    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Length,
    pub max_height: Length,
    /// Width divided by height, used when only one of them is known.
    pub aspect_ratio: Option<f32>,
    /// Placement of children across the main axis. `None` stretches them.
    pub align_items: Option<Align>,
    /// Overrides the parent's `align_items` for this node.
    pub align_self: Option<Align>,
    /// Distribution of free space along the main axis. `None` packs children at the start.
    pub justify_content: Option<Justify>,
    /// How much of the free space this node takes, relative to its siblings.
    pub grow: f32,
    /// How much this node gives up when space is short, relative to its siblings.
    pub shrink: f32,
    /// The starting size along the main axis, before growing or shrinking.
    pub basis: Length,
    pub position: Position,
    pub inset: Inset,
    pub grid_columns: Vec<Track>,
    pub grid_rows: Vec<Track>,
    /// Content that does not fit horizontally.
    pub overflow_x: Overflow,
    /// Content that does not fit vertically.
    pub overflow_y: Overflow,
}

impl Default for LayoutStyle {
    fn default() -> Self {
        Self {
            display: Display::Flex,
            direction: Direction::Row,
            wrap: false,
            column_gap: 0.0,
            row_gap: 0.0,
            padding: Edges::default(),
            margin: Edges::default(),
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            min_height: Length::Auto,
            max_width: Length::Auto,
            max_height: Length::Auto,
            aspect_ratio: None,
            align_items: None,
            align_self: None,
            justify_content: None,
            grow: 0.0,
            shrink: 1.0,
            basis: Length::Auto,
            position: Position::Relative,
            inset: Inset::default(),
            grid_columns: Vec::new(),
            grid_rows: Vec::new(),
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
        }
    }
}

impl LayoutStyle {
    /// A flex container that stacks its children vertically.
    pub fn column() -> Self {
        Self {
            direction: Direction::Column,
            ..Self::default()
        }
    }

    /// A flex container that places its children side by side.
    pub fn row() -> Self {
        Self::default()
    }

    /// Sets the same space between rows and between columns.
    pub fn with_gap(mut self, gap: f32) -> Self {
        self.row_gap = gap;
        self.column_gap = gap;
        self
    }
}
