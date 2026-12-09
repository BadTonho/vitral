//! The layout tree and its translation to `taffy`.

use crate::style::{
    Align, Direction, Display, Inset, Justify, LayoutStyle, Length, Overflow, Position, Track,
};
use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};
use taffy::{
    AlignContent, AlignItems, AvailableSpace, Dimension, LayoutOutput, LengthPercentage,
    LengthPercentageAuto, NodeId, TaffyTree, prelude::TaffyAuto,
};
use vitral_core::{Edges, Point, Rect, Size};

/// What a measured leaf may use to size itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasureInput {
    /// Sizes the layout already decided; the measure function should respect them.
    pub known_width: Option<f32>,
    pub known_height: Option<f32>,
    /// The widest the content may be: the known width, the space offered by the parent, or
    /// zero when the parent asks for the narrowest size. `None` means unlimited.
    pub max_width: Option<f32>,
}

#[derive(Clone, Copy)]
struct NodeData<Id> {
    id: Id,
    measured: bool,
}

/// Nodes keyed by the caller's ids, with an absolute rectangle for each after
/// [`LayoutTree::compute`].
pub struct LayoutTree<Id: Copy + Eq + Hash> {
    taffy: TaffyTree<NodeData<Id>>,
    nodes: HashMap<Id, NodeId>,
    rects: HashMap<Id, Rect>,
    /// Where translated nodes are moved to, from where the layout put them.
    translations: HashMap<Id, Point>,
    /// How far each scrolled node's content is moved up and left.
    offsets: HashMap<Id, Point>,
    /// The largest offset each scroll container accepts, from the last layout.
    ranges: HashMap<Id, Size>,
    /// The root of the last layout, so rectangles can be recomputed after scrolling.
    last_root: Option<NodeId>,
    /// Removed nodes, detached from the tree but kept until no containing block lists them.
    /// `taffy` records the absolutely positioned boxes each containing block lays out, and a
    /// list kept from an earlier layout can still name a box removed since; freeing the box
    /// at once would leave that list pointing at nothing.
    released: Vec<NodeId>,
}

impl<Id: Copy + Eq + Hash> Default for LayoutTree<Id> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Id: Copy + Eq + Hash> LayoutTree<Id> {
    pub fn new() -> Self {
        Self {
            taffy: TaffyTree::new(),
            nodes: HashMap::new(),
            rects: HashMap::new(),
            translations: HashMap::new(),
            offsets: HashMap::new(),
            ranges: HashMap::new(),
            last_root: None,
            released: Vec::new(),
        }
    }

    /// Adds a node or changes its style. A `measured` node is a leaf whose size comes from the
    /// measure function, such as text.
    pub fn set_node(&mut self, id: Id, style: &LayoutStyle, measured: bool) {
        let style = to_taffy(style);
        let data = NodeData { id, measured };
        match self.nodes.get(&id) {
            Some(&node) => {
                // Errors only happen for unknown nodes, and `node` comes from the map.
                let _ = self.taffy.set_style(node, style);
                let _ = self.taffy.set_node_context(node, Some(data));
            }
            None => {
                if let Ok(node) = self.taffy.new_leaf_with_context(style, data) {
                    self.nodes.insert(id, node);
                }
            }
        }
    }

    /// Replaces the children of `parent`, in order. Ids without a node are skipped.
    pub fn set_children(&mut self, parent: Id, children: &[Id]) {
        let Some(&parent) = self.nodes.get(&parent) else {
            return;
        };
        let children: Vec<NodeId> = children
            .iter()
            .filter_map(|child| self.nodes.get(child).copied())
            .collect();
        let _ = self.taffy.set_children(parent, &children);
    }

    /// Removes a node. Its children stay in the tree, detached, until removed too.
    pub fn remove(&mut self, id: Id) {
        if let Some(node) = self.nodes.remove(&id) {
            if let Some(parent) = self.taffy.parent(node) {
                let _ = self.taffy.remove_child(parent, node);
            }
            let _ = self.taffy.set_node_context(node, None);
            self.released.push(node);
        }
        self.rects.remove(&id);
        self.translations.remove(&id);
        self.offsets.remove(&id);
        self.ranges.remove(&id);
    }

    /// Tells the layout that a measured node's content changed, so it is measured again.
    pub fn mark_dirty(&mut self, id: Id) {
        if let Some(&node) = self.nodes.get(&id) {
            let _ = self.taffy.mark_dirty(node);
        }
    }

    pub fn contains(&self, id: Id) -> bool {
        self.nodes.contains_key(&id)
    }

    /// Lays out the tree under `root` in a space of `available` logical pixels, calling
    /// `measure` for measured leaves. Afterwards [`LayoutTree::rect`] gives each node's
    /// position relative to the root's top-left corner.
    pub fn compute(
        &mut self,
        root: Id,
        available: Size,
        mut measure: impl FnMut(Id, MeasureInput) -> Size,
    ) {
        let Some(&root_node) = self.nodes.get(&root) else {
            return;
        };
        let space = taffy::Size {
            width: AvailableSpace::Definite(available.width),
            height: AvailableSpace::Definite(available.height),
        };
        let result = self.taffy.compute_layout_with_measure(
            root_node,
            space,
            |input, _node, data, _style| {
                let known = input.known_dimensions;
                let measured = match data {
                    Some(data) if data.measured => {
                        let max_width = known.width.or(match input.available_space.width {
                            AvailableSpace::Definite(width) => Some(width),
                            AvailableSpace::MinContent => Some(0.0),
                            AvailableSpace::MaxContent => None,
                        });
                        measure(
                            data.id,
                            MeasureInput {
                                known_width: known.width,
                                known_height: known.height,
                                max_width,
                            },
                        )
                    }
                    _ => Size::default(),
                };
                LayoutOutput::from_outer_size(taffy::Size {
                    width: known.width.unwrap_or(measured.width),
                    height: known.height.unwrap_or(measured.height),
                })
            },
        );
        self.last_root = result.is_ok().then_some(root_node);
        self.refresh_rects();
        self.free_released();
    }

    /// Frees the removed nodes that no containing block lists any more.
    fn free_released(&mut self) {
        if self.released.is_empty() {
            return;
        }
        let listed: HashSet<NodeId> = self
            .nodes
            .values()
            .chain(&self.released)
            .filter_map(|node| self.taffy.hoisted_children(*node).ok())
            .flatten()
            .copied()
            .collect();
        let (kept, freed): (Vec<_>, Vec<_>) = std::mem::take(&mut self.released)
            .into_iter()
            .partition(|node| listed.contains(node));
        for node in freed {
            let _ = self.taffy.remove(node);
        }
        self.released = kept;
    }

    /// How many nodes the layout holds, removed ones not yet freed included.
    #[doc(hidden)]
    pub fn allocated(&self) -> usize {
        self.taffy.total_node_count()
    }

    /// The node's rectangle from the last [`LayoutTree::compute`], relative to the root and
    /// moved by the scroll offsets of the nodes around it.
    pub fn rect(&self, id: Id) -> Option<Rect> {
        self.rects.get(&id).copied()
    }

    /// Moves a node and everything in it by `translation` from where the layout puts it,
    /// at once, without a new layout; for content placed after the layout, such as a
    /// popup. Returns whether it changed.
    pub fn set_translation(&mut self, id: Id, translation: Point) -> bool {
        if self.translations.get(&id).copied().unwrap_or_default() == translation {
            return false;
        }
        self.translations.insert(id, translation);
        self.refresh_rects();
        true
    }

    /// How far a node's content can scroll on each axis, from the last layout: zero when it
    /// fits, or when the node's overflow on that axis is not [`Overflow::Scroll`].
    pub fn scroll_range(&self, id: Id) -> Size {
        self.ranges.get(&id).copied().unwrap_or_default()
    }

    /// The node's scroll offset, as last set and limited to its range.
    pub fn scroll_offset(&self, id: Id) -> Point {
        self.offsets.get(&id).copied().unwrap_or_default()
    }

    /// Moves the content of a scroll container `offset.x` pixels left and `offset.y` pixels
    /// up. The offset is limited to the node's [`LayoutTree::scroll_range`], and the
    /// rectangles of its descendants are updated at once, without a new layout. Returns the
    /// offset applied.
    pub fn set_scroll_offset(&mut self, id: Id, offset: Point) -> Point {
        let applied = clamp_offset(offset, self.scroll_range(id));
        if self.scroll_offset(id) != applied {
            if applied == Point::default() {
                self.offsets.remove(&id);
            } else {
                self.offsets.insert(id, applied);
            }
            self.refresh_rects();
        }
        applied
    }

    /// Sets several scroll offsets at once, recomputing the rectangles only once. Each offset
    /// is limited to its node's range; read the result with [`LayoutTree::scroll_offset`].
    pub fn set_scroll_offsets(&mut self, offsets: &[(Id, Point)]) {
        for &(id, offset) in offsets {
            let applied = clamp_offset(offset, self.scroll_range(id));
            if applied == Point::default() {
                self.offsets.remove(&id);
            } else {
                self.offsets.insert(id, applied);
            }
        }
        self.refresh_rects();
    }

    /// Recomputes every rectangle from the last layout and the current scroll offsets.
    fn refresh_rects(&mut self) {
        self.rects.clear();
        self.ranges.clear();
        if let Some(root) = self.last_root {
            self.collect_rects(root, Point::default());
        }
    }

    fn collect_rects(&mut self, node: NodeId, parent_origin: Point) {
        let Ok(layout) = self.taffy.layout(node) else {
            return;
        };
        let translation = self
            .taffy
            .get_node_context(node)
            .and_then(|data| self.translations.get(&data.id))
            .copied()
            .unwrap_or_default();
        let origin = parent_origin + Point::new(layout.location.x, layout.location.y) + translation;
        let rect = Rect::new(origin.x, origin.y, layout.size.width, layout.size.height);
        let available = Size::new(layout.scroll_width(), layout.scroll_height());
        let mut content_origin = origin;
        if let Some(data) = self.taffy.get_node_context(node).copied() {
            self.rects.insert(data.id, rect);
            let (scroll_x, scroll_y) = self.taffy.style(node).map_or((false, false), |style| {
                (
                    style.overflow.x == taffy::Overflow::Scroll,
                    style.overflow.y == taffy::Overflow::Scroll,
                )
            });
            let range = Size::new(
                if scroll_x { available.width } else { 0.0 },
                if scroll_y { available.height } else { 0.0 },
            );
            if range != Size::default() {
                self.ranges.insert(data.id, range);
            }
            // When the content shrank, the offset is brought back within the new range.
            if let Some(offset) = self.offsets.get(&data.id).copied() {
                let clamped = clamp_offset(offset, range);
                if clamped == Point::default() {
                    self.offsets.remove(&data.id);
                } else {
                    self.offsets.insert(data.id, clamped);
                }
                content_origin = Point::new(origin.x - clamped.x, origin.y - clamped.y);
            }
        }
        let children = self.taffy.children(node).unwrap_or_default();
        for child in children {
            self.collect_rects(child, content_origin);
        }
    }
}

fn clamp_offset(offset: Point, range: Size) -> Point {
    let axis = |value: f32, max: f32| {
        if value.is_finite() {
            value.clamp(0.0, max)
        } else {
            0.0
        }
    };
    Point::new(axis(offset.x, range.width), axis(offset.y, range.height))
}

fn overflow(overflow: Overflow) -> taffy::Overflow {
    match overflow {
        Overflow::Visible => taffy::Overflow::Visible,
        Overflow::Clip => taffy::Overflow::Clip,
        Overflow::Scroll => taffy::Overflow::Scroll,
    }
}

fn length_percentage(pixels: f32) -> LengthPercentage {
    LengthPercentage::length(pixels)
}

fn padding(edges: Edges) -> taffy::Rect<LengthPercentage> {
    taffy::Rect {
        left: length_percentage(edges.left),
        right: length_percentage(edges.right),
        top: length_percentage(edges.top),
        bottom: length_percentage(edges.bottom),
    }
}

fn margin(edges: Edges) -> taffy::Rect<LengthPercentageAuto> {
    taffy::Rect {
        left: LengthPercentageAuto::length(edges.left),
        right: LengthPercentageAuto::length(edges.right),
        top: LengthPercentageAuto::length(edges.top),
        bottom: LengthPercentageAuto::length(edges.bottom),
    }
}

fn dimension(length: Length) -> Dimension {
    match length {
        Length::Auto => Dimension::AUTO,
        Length::Px(pixels) => Dimension::length(pixels),
        Length::Percent(fraction) => Dimension::percent(fraction),
    }
}

fn limit(length: Length) -> LengthPercentageAuto {
    match length {
        Length::Auto => LengthPercentageAuto::AUTO,
        Length::Px(pixels) => LengthPercentageAuto::length(pixels),
        Length::Percent(fraction) => LengthPercentageAuto::percent(fraction),
    }
}

fn inset(inset: Inset) -> taffy::Rect<LengthPercentageAuto> {
    let side =
        |value: Option<f32>| value.map_or(LengthPercentageAuto::AUTO, LengthPercentageAuto::length);
    taffy::Rect {
        left: side(inset.left),
        right: side(inset.right),
        top: side(inset.top),
        bottom: side(inset.bottom),
    }
}

fn align(align: Align) -> AlignItems {
    match align {
        Align::Start => AlignItems::FLEX_START,
        Align::End => AlignItems::FLEX_END,
        Align::Center => AlignItems::CENTER,
        Align::Stretch => AlignItems::STRETCH,
        Align::Baseline => AlignItems::BASELINE,
    }
}

fn justify(justify: Justify) -> AlignContent {
    match justify {
        Justify::Start => AlignContent::FLEX_START,
        Justify::End => AlignContent::FLEX_END,
        Justify::Center => AlignContent::CENTER,
        Justify::SpaceBetween => AlignContent::SPACE_BETWEEN,
        Justify::SpaceAround => AlignContent::SPACE_AROUND,
        Justify::SpaceEvenly => AlignContent::SPACE_EVENLY,
    }
}

fn track(track: Track) -> taffy::GridTemplateComponent<String> {
    use taffy::style_helpers::{auto, fr, length, percent};
    match track {
        Track::Px(pixels) => length(pixels),
        Track::Percent(fraction) => percent(fraction),
        Track::Fr(share) => fr(share),
        Track::Auto => auto(),
    }
}

fn to_taffy(style: &LayoutStyle) -> taffy::Style {
    taffy::Style {
        display: match style.display {
            Display::Flex => taffy::Display::Flex,
            Display::Grid => taffy::Display::Grid,
            Display::None => taffy::Display::None,
        },
        flex_direction: match style.direction {
            Direction::Row => taffy::FlexDirection::Row,
            Direction::Column => taffy::FlexDirection::Column,
            Direction::RowReverse => taffy::FlexDirection::RowReverse,
            Direction::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        },
        flex_wrap: if style.wrap {
            taffy::FlexWrap::Wrap
        } else {
            taffy::FlexWrap::NoWrap
        },
        gap: taffy::Size {
            width: length_percentage(style.column_gap),
            height: length_percentage(style.row_gap),
        },
        padding: padding(style.padding),
        margin: margin(style.margin),
        size: taffy::Size {
            width: dimension(style.width),
            height: dimension(style.height),
        },
        min_size: taffy::Size {
            width: limit(style.min_width),
            height: limit(style.min_height),
        },
        max_size: taffy::Size {
            width: limit(style.max_width),
            height: limit(style.max_height),
        },
        aspect_ratio: style.aspect_ratio,
        align_items: style.align_items.map_or(AlignItems::NORMAL, align),
        align_self: style.align_self.map(align),
        justify_content: style.justify_content.map_or(AlignContent::NORMAL, justify),
        flex_grow: style.grow.max(0.0),
        flex_shrink: style.shrink.max(0.0),
        flex_basis: dimension(style.basis),
        position: match style.position {
            Position::Relative => taffy::Position::Relative,
            Position::Absolute => taffy::Position::Absolute,
        },
        inset: inset(style.inset),
        grid_template_columns: style.grid_columns.iter().copied().map(track).collect(),
        grid_template_rows: style.grid_rows.iter().copied().map(track).collect(),
        border: taffy::Rect::zero(),
        overflow: taffy::Point {
            x: overflow(style.overflow_x),
            y: overflow(style.overflow_y),
        },
        // Scrollbars are drawn over the content, so they take no space.
        scrollbar_width: 0.0,
        ..taffy::Style::default()
    }
}
