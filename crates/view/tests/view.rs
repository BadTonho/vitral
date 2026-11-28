use std::{cell::RefCell, rc::Rc};
use vitral_core::{Border, Color, Point, Shadow, Size};
use vitral_reactive::signal;
use vitral_render::Primitive;
use vitral_text::TextSystem;
use vitral_view::{MouseButton, View, ViewTree, column, container, empty, row, text};

const WINDOW: Size = Size {
    width: 400.0,
    height: 300.0,
};

fn text_system() -> TextSystem {
    let inter = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");
    TextSystem::with_fonts([inter.to_vec()])
}

fn center_of(tree: &ViewTree, content: &str) -> Point {
    let info = tree
        .texts()
        .into_iter()
        .find(|info| info.text == content)
        .unwrap_or_else(|| panic!("no text {content:?}"));
    Point::new(
        info.rect.origin.x + info.rect.size.width / 2.0,
        info.rect.origin.y + info.rect.size.height / 2.0,
    )
}

fn click(tree: &ViewTree, at: Point) {
    tree.pointer_pressed(at, MouseButton::Left);
    tree.pointer_released(at, MouseButton::Left);
}

#[test]
fn texts_are_laid_out_in_order() {
    let mut fonts = text_system();
    let tree = ViewTree::new(|| column(("First", text("Second"))).gap(10.0).padding(20.0));
    tree.layout(WINDOW, &mut fonts);
    let texts = tree.texts();
    assert_eq!(texts.len(), 2);
    assert_eq!(texts[0].text, "First");
    assert_eq!(texts[0].rect.origin, Point::new(20.0, 20.0));
    assert!(texts[1].rect.origin.y >= texts[0].rect.origin.y + texts[0].rect.size.height + 10.0);
}

#[test]
fn reactive_text_updates_the_layout() {
    let mut fonts = text_system();
    let label = signal(String::from("Hi"));
    let tree = ViewTree::new(move || row(text(move || label.get())));
    tree.frame(WINDOW, &mut fonts);
    assert!(!tree.needs_frame());
    let narrow = tree.texts()[0].rect.size.width;

    label.set(String::from("Hello there, a longer label"));
    assert!(tree.needs_frame());
    tree.frame(WINDOW, &mut fonts);
    let texts = tree.texts();
    assert_eq!(texts[0].text, "Hello there, a longer label");
    assert!(texts[0].rect.size.width > narrow * 3.0);
}

#[test]
fn a_click_handler_can_change_signals_the_tree_depends_on() {
    let mut fonts = text_system();
    let tree = ViewTree::new(|| {
        let count = signal(0);
        column((
            text(move || format!("Clicks: {}", count.get())),
            container("Add").on_click(move |_| count.update(|count| *count += 1)),
        ))
    });
    tree.layout(WINDOW, &mut fonts);
    let button = center_of(&tree, "Add");
    click(&tree, button);
    click(&tree, button);
    tree.layout(WINDOW, &mut fonts);
    assert_eq!(tree.texts()[0].text, "Clicks: 2");
}

#[test]
fn the_nearest_click_handler_wins_and_receives_local_coordinates() {
    let mut fonts = text_system();
    let log = Rc::new(RefCell::new(Vec::new()));
    let (outer_log, inner_log) = (log.clone(), log.clone());
    let tree = ViewTree::new(move || {
        container((
            container("inner")
                .padding(5.0)
                .on_click(move |event| inner_log.borrow_mut().push(("inner", event.local))),
            text("outer only"),
        ))
        .padding(30.0)
        .on_click(move |event| outer_log.borrow_mut().push(("outer", event.local)))
    });
    tree.layout(WINDOW, &mut fonts);
    click(&tree, center_of(&tree, "inner"));
    click(&tree, center_of(&tree, "outer only"));
    // Below all content: only the window root, which has no handler.
    click(&tree, Point::new(5.0, 295.0));
    let log = log.borrow();
    let names: Vec<_> = log.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["inner", "outer"]);
    // The inner element starts at (30, 30), so the local point is relative to it.
    let inner_local = log[0].1;
    assert!(inner_local.x > 0.0 && inner_local.x < 100.0);
    assert!(inner_local.y > 0.0 && inner_local.y < 40.0);
}

#[test]
fn a_click_needs_press_and_release_on_the_same_element_with_the_same_button() {
    let mut fonts = text_system();
    let clicks = Rc::new(RefCell::new(0));
    let counter = clicks.clone();
    let tree = ViewTree::new(move || {
        column((
            container("Button").on_click(move |_| *counter.borrow_mut() += 1),
            text("Elsewhere"),
        ))
    });
    tree.layout(WINDOW, &mut fonts);
    let (button, elsewhere) = (center_of(&tree, "Button"), center_of(&tree, "Elsewhere"));
    tree.pointer_pressed(button, MouseButton::Left);
    tree.pointer_released(elsewhere, MouseButton::Left);
    tree.pointer_pressed(button, MouseButton::Left);
    tree.pointer_released(button, MouseButton::Right);
    tree.pointer_pressed(button, MouseButton::Left);
    tree.pointer_left(button);
    tree.pointer_released(button, MouseButton::Left);
    assert_eq!(*clicks.borrow(), 0);
    click(&tree, button);
    assert_eq!(*clicks.borrow(), 1);
}

#[test]
fn hover_enters_and_leaves_in_order() {
    let mut fonts = text_system();
    let log = Rc::new(RefCell::new(Vec::new()));
    let (a, b, c, d) = (log.clone(), log.clone(), log.clone(), log.clone());
    let tree = ViewTree::new(move || {
        column((
            container("Card")
                .padding(10.0)
                .on_pointer_enter(move |_| a.borrow_mut().push("enter card"))
                .on_pointer_leave(move |_| b.borrow_mut().push("leave card")),
            container("Other")
                .on_pointer_enter(move |_| c.borrow_mut().push("enter other"))
                .on_pointer_leave(move |_| d.borrow_mut().push("leave other")),
        ))
    });
    tree.layout(WINDOW, &mut fonts);
    let (card, other) = (center_of(&tree, "Card"), center_of(&tree, "Other"));
    tree.pointer_moved(card);
    tree.pointer_moved(Point::new(card.x + 1.0, card.y));
    let card_id = tree.hit_test(card).unwrap();
    assert!(tree.is_hovered(card_id));
    tree.pointer_moved(other);
    tree.pointer_left(other);
    assert_eq!(
        *log.borrow(),
        ["enter card", "leave card", "enter other", "leave other"]
    );
    assert!(!tree.is_hovered(card_id));
}

#[test]
fn hidden_elements_take_no_space_and_ignore_the_pointer() {
    let mut fonts = text_system();
    let hidden = signal(false);
    let tree =
        ViewTree::new(move || column((text("Top").hidden(move || hidden.get()), text("Bottom"))));
    tree.layout(WINDOW, &mut fonts);
    assert_eq!(tree.texts().len(), 2);
    let bottom_before = center_of(&tree, "Bottom");

    hidden.set(true);
    tree.layout(WINDOW, &mut fonts);
    let texts = tree.texts();
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].text, "Bottom");
    let bottom_after = center_of(&tree, "Bottom");
    assert!(bottom_after.y < bottom_before.y);
}

#[test]
fn the_scene_paints_shadow_box_text_and_clips_children() {
    let mut fonts = text_system();
    let tree = ViewTree::new(|| {
        container(container("Inside").width(500.0))
            .width(100.0)
            .height(50.0)
            .background(Color::WHITE)
            .border(Border::new(1.0, Color::BLACK))
            .corner_radius(8.0)
            .shadow(Shadow::new(Point::new(0.0, 2.0), 6.0, 0.0, Color::BLACK))
            .clip()
    });
    let scene = tree.frame(WINDOW, &mut fonts);
    let items = scene.items();
    assert!(matches!(items[0].primitive, Primitive::Shadow { .. }));
    let Primitive::Box { rect, paint } = &items[1].primitive else {
        panic!("the box follows its shadow");
    };
    assert_eq!(rect.size, Size::new(100.0, 50.0));
    assert_eq!(paint.corners.top_left, 8.0);
    assert!(matches!(items[2].primitive, Primitive::Text { .. }));
    assert_eq!(items[2].clip.unwrap().size, Size::new(100.0, 50.0));
    assert!(items[1].clip.is_none());
}

#[test]
fn reactive_paint_changes_only_repaint() {
    let mut fonts = text_system();
    let dark = signal(false);
    let tree = ViewTree::new(move || {
        empty().size(10.0, 10.0).background(move || {
            if dark.get() {
                Color::BLACK
            } else {
                Color::WHITE
            }
        })
    });
    let scene = tree.frame(WINDOW, &mut fonts);
    let Primitive::Box { paint, .. } = &scene.items()[0].primitive else {
        panic!("a box");
    };
    assert_eq!(paint.background, Color::WHITE);
    dark.set(true);
    assert!(tree.needs_frame());
    let scene = tree.frame(WINDOW, &mut fonts);
    let Primitive::Box { paint, .. } = &scene.items()[0].primitive else {
        panic!("a box");
    };
    assert_eq!(paint.background, Color::BLACK);
}

#[test]
fn children_can_be_vectors_arrays_and_strings() {
    let mut fonts = text_system();
    let tree = ViewTree::new(|| {
        column((
            column(vec!["a", "b"]),
            row(["c", "d"]),
            String::from("e").into_element(),
        ))
    });
    tree.layout(WINDOW, &mut fonts);
    let texts: Vec<String> = tree.texts().into_iter().map(|info| info.text).collect();
    assert_eq!(texts, ["a", "b", "c", "d", "e"]);
}

#[test]
fn dropping_the_tree_stops_its_effects() {
    let mut fonts = text_system();
    let label = signal(String::from("one"));
    let runs = Rc::new(RefCell::new(0));
    let counter = runs.clone();
    let tree = ViewTree::new(move || {
        text(move || {
            *counter.borrow_mut() += 1;
            label.get()
        })
    });
    tree.layout(WINDOW, &mut fonts);
    drop(tree);
    label.set(String::from("two"));
    assert_eq!(*runs.borrow(), 1);
}
