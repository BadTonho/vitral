//! Webview elements and pages, without a native engine: placement, messages, navigation
//! policy and what happens without the extension.

use std::{cell::RefCell, rc::Rc};
use vitral_core::Rect;
use vitral_testing::TestHarness;
use vitral_view::{NativeBounds, column, container};
use vitral_webview::{WebView, WebViewError, placement, webview};

#[test]
fn pages_go_where_their_element_is_visible() {
    let rect = Rect::new(10.0, 20.0, 300.0, 200.0);
    let shown = NativeBounds {
        rect,
        visible: rect,
        covered: false,
    };
    assert_eq!(placement(Some(shown)), Some(rect));
    let clipped = NativeBounds {
        visible: Rect::new(10.0, 20.0, 300.0, 50.0),
        ..shown
    };
    assert_eq!(placement(Some(clipped)), Some(clipped.visible));
    let covered = NativeBounds {
        covered: true,
        ..shown
    };
    assert_eq!(placement(Some(covered)), None, "hidden under a menu");
    let gone = NativeBounds {
        visible: Rect::new(10.0, 20.0, 0.0, 0.0),
        ..shown
    };
    assert_eq!(placement(Some(gone)), None, "scrolled away");
    assert_eq!(placement(None), None);
}

#[test]
fn without_the_extension_pages_report_they_are_unavailable() {
    let page = Rc::new(RefCell::new(None));
    let kept = page.clone();
    let mut ui = TestHarness::new(400.0, 300.0, move || {
        let view = WebView::html("<p>Hello</p>");
        *kept.borrow_mut() = Some(view.clone());
        column((container("Toolbar"), webview(&view).size(300.0, 200.0)))
    });
    ui.scene();
    let page = page.borrow().clone().unwrap();
    assert_eq!(page.error(), Some(WebViewError::Unavailable));
    assert!(!page.is_created());
}

#[test]
fn messages_reach_every_handler_and_navigation_follows_the_policy() {
    let page = WebView::url("https://example.com");
    let received = Rc::new(RefCell::new(Vec::new()));
    let log = received.clone();
    page.on_message(move |message| log.borrow_mut().push(message.to_owned()));
    page.deliver_message("ready");
    assert_eq!(*received.borrow(), vec!["ready".to_owned()]);
    assert!(page.allows_navigation("https://anything.example"));
    page.on_navigation(|url| url.starts_with("https://example.com"));
    assert!(page.allows_navigation("https://example.com/help"));
    assert!(!page.allows_navigation("https://elsewhere.example"));
}

#[test]
fn navigating_before_the_page_exists_is_remembered() {
    let page = WebView::url("https://example.com").devtools(true);
    assert_eq!(page.current_url(), "https://example.com");
    page.navigate("https://example.com/docs");
    page.eval("document.title");
    page.reload();
    assert_eq!(page.current_url(), "https://example.com/docs");
    assert!(!page.is_created());
    assert_eq!(page.title(), "");
    assert!(!page.is_loading());
}
