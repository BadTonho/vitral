//! The layout tree and its translation to `taffy`.

use crate::style::{
    Align, Direction, Display, Inset, Justify, LayoutStyle, Length, Position, Track,
};
use std::{collections::HashMap, hash::Hash};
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
            let _ = self.taffy.remove(node);
        }
        self.rects.remove(&id);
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
        self.rects.clear();
        if result.is_ok() {
            self.collect_rects(root_node, Point::default());
        }
    }

    /// The node's rectangle from the last [`LayoutTree::compute`], relative to the root.
    pub fn rect(&self, id: Id) -> Option<Rect> {
        self.rects.get(&id).copied()
    }

    fn collect_rects(&mut self, node: NodeId, parent_origin: Point) {
        let Ok(layout) = self.taffy.layout(node) else {
            return;
        };
        let origin = parent_origin + Point::new(layout.location.x, layout.location.y);
        let rect = Rect::new(origin.x, origin.y, layout.size.width, layout.size.height);
        if let Some(data) = self.taffy.get_node_context(node) {
            self.rects.insert(data.id, rect);
        }
        let children = self.taffy.children(node).unwrap_or_default();
        for child in children {
            self.collect_rects(child, origin);
        }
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
        ..taffy::Style::default()
    }
}
