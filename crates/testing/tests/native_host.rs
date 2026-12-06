//! Native hosts: elements that reserve room for content drawn outside the scene, and report
//! where it should go.

use std::rc::Rc;
use vitral_core::{Color, Rect};
use vitral_reactive::signal;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_view::{
    NativeHostHandle, Overlay, ScrollAxes, ScrollHandle, column, container, native_host,
    use_service,
};

#[test]
fn hosts_report_their_place_after_a_frame() {
    let host = NativeHostHandle::new();
    let mut ui = TestHarness::new(300.0, 300.0, move || {
        column((
            container("Above").size(300.0, 40.0),
            native_host(host).size(200.0, 100.0).padding(10.0),
        ))
    });
    assert_eq!(host.bounds_untracked(), None, "nothing until it is painted");
    ui.scene();
    let bounds = host.bounds_untracked().expect("painted");
    assert_eq!(bounds.rect, Rect::new(10.0, 50.0, 180.0, 80.0));
    assert_eq!(bounds.visible, bounds.rect);
    assert!(!bounds.covered);
    assert!(bounds.is_shown());
}

#[test]
fn hosts_follow_layout_and_hiding() {
    let host = NativeHostHandle::new();
    let width = signal(100.0_f32);
    let hidden = signal(false);
    let mut ui = TestHarness::new(300.0, 300.0, move || {
        native_host(host)
            .width(move || vitral_layout::Length::Px(width.get()))
            .height(50.0)
            .hidden(move || hidden.get())
    });
    ui.scene();
    assert_eq!(host.bounds_untracked().unwrap().rect.size.width, 100.0);
    width.set(150.0);
    ui.scene();
    assert_eq!(host.bounds_untracked().unwrap().rect.size.width, 150.0);
    hidden.set(true);
    ui.scene();
    assert_eq!(host.bounds_untracked(), None, "hidden hosts are gone");
    hidden.set(false);
    ui.scene();
    assert!(host.bounds_untracked().is_some());
}

#[test]
fn hosts_removed_from_the_tree_are_told_they_are_gone() {
    let host = NativeHostHandle::new();
    let shown = signal(true);
    let mut ui = TestHarness::new(300.0, 300.0, move || {
        vitral_view::dynamic(move || {
            if shown.get() {
                native_host(host).size(80.0, 80.0)
            } else {
                container("Placeholder")
            }
        })
    });
    ui.scene();
    assert!(host.bounds_untracked().is_some());
    shown.set(false);
    ui.scene();
    assert_eq!(host.bounds_untracked(), None);
}

#[test]
fn scrolling_moves_hosts_and_clips_what_leaves_the_viewport() {
    let host = NativeHostHandle::new();
    let scroll = ScrollHandle::new();
    let mut ui = TestHarness::new(300.0, 300.0, move || {
        column((
            container("Header").size(200.0, 100.0),
            native_host(host).size(200.0, 100.0),
            container("Footer").size(200.0, 300.0),
        ))
        .size(200.0, 150.0)
        .scroll_with(scroll, ScrollAxes::Vertical)
    });
    ui.scene();
    let first = host.bounds_untracked().unwrap();
    assert_eq!(first.rect.origin.y, 100.0);
    assert_eq!(first.visible, Rect::new(0.0, 100.0, 200.0, 50.0));
    scroll.scroll_to(vitral_core::Point::new(0.0, 80.0));
    ui.scene();
    let moved = host.bounds_untracked().unwrap();
    assert_eq!(moved.rect.origin.y, 20.0);
    assert_eq!(moved.visible, Rect::new(0.0, 20.0, 200.0, 100.0));
    scroll.scroll_to(vitral_core::Point::new(0.0, 400.0));
    ui.scene();
    let gone = host.bounds_untracked().unwrap();
    assert!(!gone.is_shown(), "scrolled out of view: {gone:?}");
}

#[test]
fn overlays_over_a_host_cover_it() {
    let host = NativeHostHandle::new();
    let open = signal(false);
    let mut ui = TestHarness::new(300.0, 300.0, move || {
        let overlay = Overlay::new(open, || container("Menu").size(150.0, 150.0))
            .modal(|| Color::rgba(0.0, 0.0, 0.0, 0.3));
        column((
            container("Owner").size(50.0, 20.0).overlay(overlay),
            native_host(host).size(200.0, 200.0),
        ))
    });
    ui.scene();
    assert!(!host.bounds_untracked().unwrap().covered);
    open.set(true);
    ui.scene();
    assert!(host.bounds_untracked().unwrap().covered);
    open.set(false);
    // Overlays may animate away; time moves them along.
    ui.advance_time(std::time::Duration::from_secs(2));
    ui.scene();
    assert!(!host.bounds_untracked().unwrap().covered);
}

#[test]
fn services_reach_views_through_the_harness() {
    struct Notifier {
        name: &'static str,
    }
    let found = std::cell::Cell::new(None);
    let options = HarnessOptions::default().service(Rc::new(Notifier { name: "fake" }));
    let _ui = TestHarness::with_options(100.0, 100.0, options, || {
        found.set(use_service::<Notifier>().map(|notifier| notifier.name));
        container("")
    });
    assert_eq!(found.get(), Some("fake"));
}
