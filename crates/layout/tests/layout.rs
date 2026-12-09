use vitral_core::{Edges, Rect, Size};
use vitral_layout::{
    Align, Display, Inset, Justify, LayoutStyle, LayoutTree, Length, MeasureInput, Position, Track,
};

fn fixed(width: f32, height: f32) -> LayoutStyle {
    LayoutStyle {
        width: Length::Px(width),
        height: Length::Px(height),
        ..LayoutStyle::default()
    }
}

fn no_measure(_: u32, _: MeasureInput) -> Size {
    Size::default()
}

/// Builds `root` with `children`, lays it out in `available` and returns the tree.
fn build(root: LayoutStyle, children: &[LayoutStyle], available: Size) -> LayoutTree<u32> {
    let mut tree = LayoutTree::new();
    tree.set_node(0, &root, false);
    let ids: Vec<u32> = (1..=children.len() as u32).collect();
    for (id, style) in ids.iter().zip(children) {
        tree.set_node(*id, style, false);
    }
    tree.set_children(0, &ids);
    tree.compute(0, available, no_measure);
    tree
}

#[test]
fn a_column_stacks_children_with_gap_and_padding() {
    let root = LayoutStyle {
        padding: Edges::all(10.0),
        ..LayoutStyle::column().with_gap(5.0)
    };
    let tree = build(
        root,
        &[fixed(50.0, 20.0), fixed(30.0, 40.0)],
        Size::new(200.0, 200.0),
    );
    assert_eq!(tree.rect(1), Some(Rect::new(10.0, 10.0, 50.0, 20.0)));
    assert_eq!(tree.rect(2), Some(Rect::new(10.0, 35.0, 30.0, 40.0)));
}

#[test]
fn a_row_places_children_side_by_side() {
    let tree = build(
        LayoutStyle::row().with_gap(8.0),
        &[fixed(40.0, 10.0), fixed(60.0, 10.0)],
        Size::new(300.0, 100.0),
    );
    assert_eq!(tree.rect(1).unwrap().origin.x, 0.0);
    assert_eq!(tree.rect(2).unwrap().origin.x, 48.0);
}

#[test]
fn grow_shares_the_free_space() {
    let grow = |share: f32| LayoutStyle {
        grow: share,
        height: Length::Px(10.0),
        ..LayoutStyle::default()
    };
    let tree = build(
        fixed(300.0, 10.0),
        &[fixed(60.0, 10.0), grow(1.0), grow(2.0)],
        Size::new(300.0, 10.0),
    );
    assert_eq!(tree.rect(2).unwrap().size.width, 80.0);
    assert_eq!(tree.rect(3).unwrap().size.width, 160.0);
}

#[test]
fn minimum_and_maximum_sizes_are_respected() {
    let tree = build(
        fixed(400.0, 100.0),
        &[
            LayoutStyle {
                grow: 1.0,
                max_width: Length::Px(120.0),
                ..LayoutStyle::default()
            },
            LayoutStyle {
                min_width: Length::Px(90.0),
                ..LayoutStyle::default()
            },
        ],
        Size::new(400.0, 100.0),
    );
    assert_eq!(tree.rect(1).unwrap().size.width, 120.0);
    assert_eq!(tree.rect(2).unwrap().size.width, 90.0);
}

#[test]
fn centering_and_spacing() {
    let root = LayoutStyle {
        align_items: Some(Align::Center),
        justify_content: Some(Justify::SpaceBetween),
        ..fixed(200.0, 100.0)
    };
    let tree = build(
        root,
        &[fixed(20.0, 20.0), fixed(20.0, 40.0)],
        Size::new(200.0, 100.0),
    );
    assert_eq!(tree.rect(1), Some(Rect::new(0.0, 40.0, 20.0, 20.0)));
    assert_eq!(tree.rect(2), Some(Rect::new(180.0, 30.0, 20.0, 40.0)));
}

#[test]
fn nested_nodes_get_positions_relative_to_the_root() {
    let mut tree = LayoutTree::new();
    let outer = LayoutStyle {
        padding: Edges::all(20.0),
        ..LayoutStyle::default()
    };
    let middle = LayoutStyle {
        padding: Edges::symmetric(5.0, 7.0),
        ..LayoutStyle::default()
    };
    tree.set_node("outer", &outer, false);
    tree.set_node("middle", &middle, false);
    tree.set_node("leaf", &fixed(10.0, 10.0), false);
    tree.set_children("outer", &["middle"]);
    tree.set_children("middle", &["leaf"]);
    tree.compute("outer", Size::new(500.0, 500.0), |_, _| Size::default());
    assert_eq!(tree.rect("leaf"), Some(Rect::new(27.0, 25.0, 10.0, 10.0)));
    assert_eq!(tree.rect("middle").unwrap().size, Size::new(24.0, 20.0));
}

#[test]
fn measured_leaves_use_the_measure_function_and_wrap_to_the_width() {
    let mut tree = LayoutTree::new();
    // In a column the leaf takes the full width and its own height.
    let column = LayoutStyle {
        width: Length::Px(100.0),
        height: Length::Px(300.0),
        ..LayoutStyle::column()
    };
    tree.set_node(0, &column, false);
    // A "paragraph" 300 px long when on one line, 20 px per line.
    tree.set_node(1, &LayoutStyle::default(), true);
    tree.set_children(0, &[1]);
    let mut calls = Vec::new();
    tree.compute(0, Size::new(100.0, 300.0), |id, input| {
        calls.push((id, input));
        let width = input.max_width.unwrap_or(300.0).min(300.0);
        let lines = (300.0 / width.max(1.0)).ceil();
        Size::new(width, lines * 20.0)
    });
    assert!(calls.iter().all(|(id, _)| *id == 1));
    assert!(
        calls
            .iter()
            .any(|(_, input)| input.max_width == Some(100.0))
    );
    assert_eq!(tree.rect(1).unwrap().size, Size::new(100.0, 60.0));
}

#[test]
fn marking_a_measured_leaf_dirty_measures_it_again() {
    let mut tree = LayoutTree::new();
    tree.set_node(0, &LayoutStyle::default(), false);
    tree.set_node(1, &LayoutStyle::default(), true);
    tree.set_children(0, &[1]);
    let mut width = 40.0;
    tree.compute(0, Size::new(500.0, 500.0), |_, _| Size::new(width, 10.0));
    assert_eq!(tree.rect(1).unwrap().size.width, 40.0);
    width = 90.0;
    tree.mark_dirty(1);
    tree.compute(0, Size::new(500.0, 500.0), |_, _| Size::new(width, 10.0));
    assert_eq!(tree.rect(1).unwrap().size.width, 90.0);
}

#[test]
fn absolute_nodes_are_placed_by_their_inset() {
    let overlay = LayoutStyle {
        position: Position::Absolute,
        inset: Inset {
            right: Some(10.0),
            bottom: Some(5.0),
            ..Inset::default()
        },
        ..fixed(30.0, 20.0)
    };
    let tree = build(
        fixed(200.0, 100.0),
        &[fixed(200.0, 100.0), overlay],
        Size::new(200.0, 100.0),
    );
    assert_eq!(tree.rect(2), Some(Rect::new(160.0, 75.0, 30.0, 20.0)));
}

#[test]
fn grids_place_children_in_tracks() {
    let grid = LayoutStyle {
        display: Display::Grid,
        grid_columns: vec![Track::Px(50.0), Track::Fr(1.0), Track::Fr(2.0)],
        grid_rows: vec![Track::Px(30.0), Track::Auto],
        ..fixed(350.0, 100.0)
    };
    let cell = LayoutStyle::default;
    let tree = build(
        grid,
        &[cell(), cell(), cell(), cell()],
        Size::new(350.0, 100.0),
    );
    assert_eq!(tree.rect(1), Some(Rect::new(0.0, 0.0, 50.0, 30.0)));
    assert_eq!(tree.rect(2), Some(Rect::new(50.0, 0.0, 100.0, 30.0)));
    assert_eq!(tree.rect(3), Some(Rect::new(150.0, 0.0, 200.0, 30.0)));
    // The fourth cell starts the second row.
    assert_eq!(tree.rect(4).unwrap().origin.y, 30.0);
}

#[test]
fn hidden_and_removed_nodes() {
    let hidden = LayoutStyle {
        display: Display::None,
        ..fixed(50.0, 50.0)
    };
    let mut tree = build(
        LayoutStyle::row(),
        &[hidden, fixed(10.0, 10.0)],
        Size::new(100.0, 100.0),
    );
    assert_eq!(tree.rect(1).unwrap().size, Size::new(0.0, 0.0));
    assert_eq!(tree.rect(2).unwrap().origin.x, 0.0);
    tree.remove(2);
    assert!(!tree.contains(2));
    assert_eq!(tree.rect(2), None);
    // Unknown ids are ignored instead of failing.
    tree.set_children(99, &[1]);
    tree.mark_dirty(99);
    tree.compute(99, Size::new(10.0, 10.0), no_measure);
}

#[test]
fn scroll_containers_report_their_range_and_move_their_content() {
    use vitral_core::Point;
    use vitral_layout::Overflow;
    let viewport = LayoutStyle {
        overflow_y: Overflow::Scroll,
        ..LayoutStyle::column()
    };
    let viewport = LayoutStyle {
        width: Length::Px(100.0),
        height: Length::Px(50.0),
        ..viewport
    };
    // Rows keep their height instead of shrinking to fit the viewport.
    let row = LayoutStyle {
        shrink: 0.0,
        ..fixed(100.0, 40.0)
    };
    let rows = [row.clone(), row.clone(), row];
    let mut tree = build(viewport, &rows, Size::new(500.0, 500.0));
    // 120 pixels of content in a 50-pixel viewport.
    assert_eq!(tree.scroll_range(0), Size::new(0.0, 70.0));
    assert_eq!(tree.rect(0), Some(Rect::new(0.0, 0.0, 100.0, 50.0)));

    let applied = tree.set_scroll_offset(0, Point::new(30.0, 45.0));
    // Horizontal scrolling is not allowed, so only the vertical offset applies.
    assert_eq!(applied, Point::new(0.0, 45.0));
    assert_eq!(tree.rect(2), Some(Rect::new(0.0, -5.0, 100.0, 40.0)));
    assert_eq!(tree.rect(0), Some(Rect::new(0.0, 0.0, 100.0, 50.0)));

    // Offsets are limited to the range, and invalid values reset them.
    assert_eq!(
        tree.set_scroll_offset(0, Point::new(0.0, 999.0)),
        Point::new(0.0, 70.0)
    );
    assert_eq!(
        tree.set_scroll_offset(0, Point::new(0.0, f32::NAN)),
        Point::default()
    );

    // When the content shrinks, the offset is brought back within the new range.
    tree.set_scroll_offset(0, Point::new(0.0, 70.0));
    tree.set_node(
        3,
        &LayoutStyle {
            shrink: 0.0,
            ..fixed(100.0, 10.0)
        },
        false,
    );
    tree.compute(0, Size::new(500.0, 500.0), no_measure);
    assert_eq!(tree.scroll_range(0), Size::new(0.0, 40.0));
    assert_eq!(tree.scroll_offset(0), Point::new(0.0, 40.0));
}

#[test]
fn content_that_fits_or_does_not_scroll_has_no_range() {
    use vitral_core::Point;
    use vitral_layout::Overflow;
    let clipped = LayoutStyle {
        width: Length::Px(100.0),
        height: Length::Px(50.0),
        overflow_y: Overflow::Clip,
        ..LayoutStyle::column()
    };
    let mut tree = build(clipped, &[fixed(100.0, 200.0)], Size::new(500.0, 500.0));
    assert_eq!(tree.scroll_range(0), Size::default());
    assert_eq!(
        tree.set_scroll_offset(0, Point::new(0.0, 10.0)),
        Point::default()
    );
    let fits = LayoutStyle {
        width: Length::Px(100.0),
        height: Length::Px(50.0),
        overflow_y: Overflow::Scroll,
        ..LayoutStyle::column()
    };
    let tree = build(fits, &[fixed(100.0, 20.0)], Size::new(500.0, 500.0));
    assert_eq!(tree.scroll_range(0), Size::default());
}

#[test]
fn removing_an_absolutely_positioned_box_keeps_the_next_layout_working() {
    // Root, a zero-sized holder, and two absolutely positioned boxes in it. Removing the boxes
    // must not leave the layout pointing at them, whichever containing block laid them out.
    let mut tree = LayoutTree::new();
    tree.set_node(0, &fixed(400.0, 300.0), false);
    tree.set_node(1, &fixed(0.0, 0.0), false);
    let placed = |left: f32| LayoutStyle {
        position: Position::Absolute,
        inset: Inset {
            top: Some(10.0),
            left: Some(left),
            right: None,
            bottom: None,
        },
        ..fixed(50.0, 40.0)
    };
    tree.set_node(2, &placed(20.0), false);
    tree.set_node(3, &placed(90.0), false);
    tree.set_children(0, &[1]);
    tree.set_children(1, &[2, 3]);
    let available = Size::new(400.0, 300.0);
    tree.compute(0, available, no_measure);
    let before = tree.allocated();
    assert_eq!(tree.rect(3), Some(Rect::new(90.0, 10.0, 50.0, 40.0)));

    tree.remove(3);
    tree.set_children(1, &[2]);
    tree.compute(0, available, no_measure);
    assert_eq!(tree.rect(3), None);
    assert_eq!(tree.rect(2), Some(Rect::new(20.0, 10.0, 50.0, 40.0)));

    tree.remove(2);
    tree.set_children(1, &[]);
    tree.compute(0, available, no_measure);
    tree.compute(0, available, no_measure);
    assert_eq!(tree.rect(2), None);

    // Boxes come and go many times: the removed ones are freed once no layout lists them, so
    // the tree does not grow.
    for round in 0..50u32 {
        let id = 10 + round;
        tree.set_node(id, &placed(30.0), false);
        tree.set_children(1, &[id]);
        tree.compute(0, available, no_measure);
        assert_eq!(tree.rect(id), Some(Rect::new(30.0, 10.0, 50.0, 40.0)));
        tree.remove(id);
        tree.set_children(1, &[]);
        tree.compute(0, available, no_measure);
    }
    assert!(
        tree.allocated() <= before,
        "{} nodes held after the boxes were removed, {before} before",
        tree.allocated()
    );
}
