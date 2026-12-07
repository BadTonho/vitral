//! Scroll containers, scrollbars, dynamic content, keyed lists and virtual lists.

use std::{cell::RefCell, rc::Rc};
use vitral_core::{Point, Rect};
use vitral_reactive::signal;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_view::{
    ItemHeight, Platform, ScrollAxes, ScrollDelta, ScrollHandle, View, VirtualList, column,
    container, dynamic, for_each, text, virtual_list,
};

fn linux() -> HarnessOptions {
    HarnessOptions {
        platform: Platform::Linux,
        ..HarnessOptions::default()
    }
}

/// `count` rows of 40 pixels in a 200-pixel scroll container.
fn rows(count: usize, handle: ScrollHandle) -> vitral_view::Element {
    let rows: Vec<_> = (0..count)
        .map(|index| container(text(format!("Row {index}"))).height(40.0))
        .collect();
    column(rows)
        .height(200.0)
        .scroll_with(handle, ScrollAxes::Vertical)
}

fn wheel_down(lines: f32) -> ScrollDelta {
    ScrollDelta::Lines { x: 0.0, y: lines }
}

#[test]
fn the_wheel_scrolls_within_the_content() {
    let handle = signal(None);
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        let scroll = ScrollHandle::new();
        handle.set(Some(scroll));
        rows(20, scroll)
    });
    let scroll = handle.get().unwrap();
    // 800 pixels of rows in a 200-pixel view.
    assert_eq!(scroll.metrics().range.height, 600.0);
    let first = ui.find_text("Row 0").unwrap();
    assert!(ui.scroll(Point::new(50.0, 50.0), wheel_down(2.0)));
    assert_eq!(scroll.offset(), Point::new(0.0, 80.0));
    let moved = ui.find_text("Row 0").unwrap();
    assert_eq!(moved.origin.y, first.origin.y - 80.0);
    // Far past the end stops at the end, and nothing is left to scroll.
    assert!(ui.scroll(Point::new(50.0, 50.0), wheel_down(100.0)));
    assert_eq!(scroll.offset().y, 600.0);
    assert!(!ui.scroll(Point::new(50.0, 50.0), wheel_down(1.0)));
    // Outside the container the wheel does nothing.
    assert!(!ui.scroll(Point::new(50.0, 250.0), wheel_down(-1.0)));
    // Hit testing follows the scrolled content.
    let last = ui.find_text("Row 19").unwrap();
    assert!(last.origin.y < 200.0, "{last:?}");
}

#[test]
fn the_innermost_container_that_can_move_takes_the_wheel() {
    let handles = signal(None);
    let mut ui = TestHarness::with_options(300.0, 400.0, linux(), move || {
        let (outer, inner) = (ScrollHandle::new(), ScrollHandle::new());
        handles.set(Some((outer, inner)));
        column((rows(10, inner), container(text("filler")).height(600.0)))
            .height(400.0)
            .scroll_with(outer, ScrollAxes::Vertical)
    });
    let (outer, inner) = handles.get().unwrap();
    ui.scroll(Point::new(50.0, 50.0), wheel_down(5.0));
    assert_eq!((inner.offset().y, outer.offset().y), (200.0, 0.0));
    ui.scroll(Point::new(50.0, 50.0), wheel_down(5.0));
    // The inner list is at its end, so the page scrolls.
    assert_eq!((inner.offset().y, outer.offset().y), (200.0, 200.0));
    // Shift turns the wheel sideways, which neither can do.
    ui.hold(vitral_view::Modifiers {
        shift: true,
        ..vitral_view::Modifiers::NONE
    });
    assert!(!ui.scroll(Point::new(50.0, 250.0), wheel_down(1.0)));
}

#[test]
fn handles_scroll_programmatically_and_offsets_set_early_apply_later() {
    let handle = signal(None);
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        let scroll = ScrollHandle::new();
        // Set before the content exists: kept until the first layout.
        scroll.scroll_to(Point::new(0.0, 120.0));
        handle.set(Some(scroll));
        rows(20, scroll)
    });
    let scroll = handle.get().unwrap();
    assert_eq!(scroll.offset().y, 120.0);
    assert_eq!(ui.find_text("Row 3").unwrap().origin.y, 0.0);
    scroll.scroll_to(Point::new(0.0, 5000.0));
    ui.scene();
    assert_eq!(scroll.offset().y, 600.0);
    scroll.scroll_into_view(Rect::new(0.0, 40.0, 10.0, 40.0));
    ui.scene();
    assert_eq!(scroll.offset().y, 40.0);
}

#[test]
fn scrollbar_thumbs_can_be_dragged_and_tracks_page() {
    let handle = signal(None);
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        let scroll = ScrollHandle::new();
        handle.set(Some(scroll));
        rows(20, scroll).width(300.0)
    });
    let scroll = handle.get().unwrap();
    // The thumb is at the right edge, at the top; the track below it pages.
    let thumb = Point::new(294.0, 10.0);
    ui.drag(thumb, Point::new(294.0, 60.0));
    let dragged = scroll.offset().y;
    assert!(dragged > 100.0 && dragged < 300.0, "{dragged}");
    ui.click(Point::new(294.0, 195.0));
    assert_eq!(scroll.offset().y, (dragged + 200.0).min(600.0));
    // Clicking the scrollbar does not click what is under it.
    assert!(ui.focused().is_none());
}

#[test]
fn scrolling_keys_and_focus_scroll_the_nearest_container() {
    let handle = signal(None);
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        let scroll = ScrollHandle::new();
        handle.set(Some(scroll));
        let rows: Vec<_> = (0..20)
            .map(|index| {
                container(text(format!("Row {index}")))
                    .height(40.0)
                    .focusable()
            })
            .collect();
        column(rows)
            .height(200.0)
            .scroll_with(scroll, ScrollAxes::Vertical)
    });
    let scroll = handle.get().unwrap();
    ui.tab();
    ui.press("PageDown");
    assert_eq!(scroll.offset().y, 160.0);
    ui.press("End");
    assert_eq!(scroll.offset().y, 600.0);
    ui.press("Home");
    assert_eq!(scroll.offset().y, 0.0);
    // Tabbing to a row out of view scrolls it in.
    for _ in 0..7 {
        ui.tab();
    }
    ui.scene();
    let row = ui.find_text("Row 7").unwrap();
    assert!(
        row.origin.y >= 0.0 && row.origin.y + 40.0 <= 200.5,
        "{row:?}"
    );
}

#[test]
fn dynamic_content_is_rebuilt_when_its_signals_change() {
    let signed_in = signal(false);
    let builds = Rc::new(RefCell::new(0));
    let counter = builds.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        column(dynamic(move || {
            *counter.borrow_mut() += 1;
            if signed_in.get() {
                column((text("Welcome"), text("Profile")))
            } else {
                column(text("Sign in"))
            }
        }))
    });
    assert!(ui.has_text("Sign in"));
    let before = ui.tree().element_count();
    signed_in.set(true);
    assert!(ui.has_text("Welcome") && ui.has_text("Profile"));
    assert!(!ui.has_text("Sign in"));
    signed_in.set(false);
    assert!(ui.has_text("Sign in"));
    // Old content is gone, not hidden.
    assert_eq!(ui.tree().element_count(), before);
    assert_eq!(*builds.borrow(), 3);
}

#[test]
fn keyed_lists_keep_rows_and_their_state() {
    let names = signal(vec!["ada", "grace", "linus"]);
    let built = Rc::new(RefCell::new(Vec::new()));
    let log = built.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        for_each(
            move || names.get(),
            |name| *name,
            move |name| {
                log.borrow_mut().push(name);
                // State created by a row lives as long as the row.
                let clicks = signal(0);
                container(text(move || format!("{name} {}", clicks.get())))
                    .on_click(move |_| clicks.update(|clicks| *clicks += 1))
            },
        )
    });
    let with_three = ui.tree().element_count();
    ui.click_text("grace 0");
    assert!(ui.has_text("grace 1"));
    names.set(vec!["linus", "grace", "barbara"]);
    let order: Vec<String> = ui.texts().into_iter().map(|info| info.text).collect();
    assert_eq!(order, ["linus 0", "grace 1", "barbara 0"]);
    assert_eq!(*built.borrow(), ["ada", "grace", "linus", "barbara"]);
    // Duplicate keys show the first item only.
    names.set(vec!["grace", "grace"]);
    assert_eq!(ui.texts().len(), 1);
    names.set(Vec::new());
    assert!(ui.texts().is_empty());
    // Each row is a container and its text; removed rows leave nothing behind.
    assert_eq!(ui.tree().element_count(), with_three - 6);
}

#[test]
fn virtual_lists_build_only_what_is_visible() {
    let handle = signal(None);
    let mut ui = TestHarness::with_options(300.0, 400.0, linux(), move || {
        let scroll = ScrollHandle::new();
        handle.set(Some(scroll));
        column(
            virtual_list(
                || 1_000_000,
                ItemHeight::Fixed(20.0),
                |index| text(format!("Item {index}")),
            )
            .handle(scroll)
            .overscan(0.0)
            .into_element()
            .grow(1.0),
        )
        .height(400.0)
    });
    let scroll = handle.get().unwrap();
    assert!(ui.has_text("Item 0") && ui.has_text("Item 19"));
    assert!(!ui.has_text("Item 20"));
    let shown = ui.texts().len();
    assert!(shown <= 21, "{shown}");
    let elements = ui.tree().element_count();
    assert!(elements < 100, "{elements}");

    ui.scroll(
        Point::new(50.0, 50.0),
        ScrollDelta::Pixels {
            x: 0.0,
            y: 10_000.0,
        },
    );
    ui.scene();
    assert!(ui.has_text("Item 500"), "{:?}", ui.texts());
    assert!(!ui.has_text("Item 0"));
    // The element count stays bounded however far the list scrolls.
    assert!(ui.tree().element_count() < 100);

    // A row below the view scrolls up to its bottom edge.
    VirtualList::scroll_to_index(scroll, &ItemHeight::Fixed(20.0), 999_990);
    ui.scene();
    let rect = ui.find_text("Item 999990").expect("the row is shown");
    assert_eq!(rect.origin.y, 380.0);
    VirtualList::scroll_to_index(scroll, &ItemHeight::Fixed(20.0), 999_999);
    ui.scene();
    assert_eq!(ui.find_text("Item 999999").unwrap().origin.y, 380.0);
    // A row above the view scrolls down to its top edge.
    VirtualList::scroll_to_index(scroll, &ItemHeight::Fixed(20.0), 10);
    ui.scene();
    assert_eq!(ui.find_text("Item 10").unwrap().origin.y, 0.0);
}

#[test]
fn virtual_lists_follow_their_length_and_variable_heights() {
    let len = signal(3_usize);
    let mut ui = TestHarness::with_options(300.0, 400.0, linux(), move || {
        column(
            virtual_list(
                move || len.get(),
                ItemHeight::variable(|index| if index == 0 { 100.0 } else { 20.0 }),
                |index| text(format!("Item {index}")),
            )
            .into_element()
            .grow(1.0),
        )
        .height(400.0)
    });
    assert_eq!(ui.texts().len(), 3);
    assert_eq!(ui.find_text("Item 1").unwrap().origin.y, 100.0);
    len.set(1);
    assert_eq!(ui.texts().len(), 1);
    len.set(50);
    assert!(ui.has_text("Item 15") && !ui.has_text("Item 49"));
}
