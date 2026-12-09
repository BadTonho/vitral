//! The native pages, made with wry, and keeping them where their elements are.

use crate::{Command, Content, Inner, WebView, WebViewError, WindowPages};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};
use vitral_core::Rect;
use vitral_platform::WindowAccess;
use wry::{
    PageLoadEvent, WebContext, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};

/// A page the system shows, and what it needs to live.
pub(crate) struct Native {
    view: wry::WebView,
    // Must outlive the page.
    _context: Box<WebContext>,
    live: Rc<Cell<usize>>,
    place: Cell<Option<Rect>>,
    visible: Cell<bool>,
}

impl Drop for Native {
    fn drop(&mut self) {
        self.live.set(self.live.get().saturating_sub(1));
    }
}

fn wry_rect(rect: Rect) -> wry::Rect {
    wry::Rect {
        position: LogicalPosition::new(f64::from(rect.origin.x), f64::from(rect.origin.y)).into(),
        size: LogicalSize::new(
            f64::from(rect.size.width.max(0.0)),
            f64::from(rect.size.height.max(0.0)),
        )
        .into(),
    }
}

fn failed(error: wry::Error) -> WebViewError {
    WebViewError::Failed(error.to_string())
}

/// Prepares the web engine, once, when the application starts.
pub(crate) fn start() -> Result<(), WebViewError> {
    #[cfg(target_os = "linux")]
    {
        // WebKitGTK needs GTK, whose events Vitral's loop then pumps.
        if !gtk::is_initialized() {
            gtk::init().map_err(|error| WebViewError::Failed(error.to_string()))?;
        }
    }
    Ok(())
}

/// Lets the web engine handle its events, where it needs the loop's help, and says when to
/// do so again while `live` pages exist.
pub(crate) fn pump(live: usize) -> Option<Instant> {
    #[cfg(target_os = "linux")]
    {
        if live > 0 && gtk::is_initialized() {
            while gtk::events_pending() {
                gtk::main_iteration_do(false);
            }
            return Some(Instant::now() + Duration::from_millis(16));
        }
    }
    let _ = live;
    let _ = Duration::ZERO;
    None
}

/// Whether the window system can hold a page inside `window`.
fn check_window(window: &WindowAccess) -> Result<(), WebViewError> {
    use vitral_platform::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window
        .window_handle()
        .map_err(|error| WebViewError::Failed(error.to_string()))?;
    match handle.as_raw() {
        RawWindowHandle::Wayland(_) => Err(WebViewError::Unsupported(
            "pages cannot be placed inside Wayland windows; run under X11 or XWayland".into(),
        )),
        _ => Ok(()),
    }
}

/// Creates the native page for `page` in `window`, at `place`.
pub(crate) fn create(
    pages: &WindowPages,
    window: &WindowAccess,
    page: &WebView,
    place: Rect,
) -> Result<Native, WebViewError> {
    check_window(window)?;
    let mut context = Box::new(WebContext::new(pages.data_dir.clone()));
    let options = page.inner.options.borrow().clone();
    let content = page.inner.content.borrow().clone();
    page.inner.content_changed.set(false);
    let view = {
        let mut builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(wry_rect(place))
            .with_transparent(options.transparent)
            .with_devtools(options.devtools);
        if let Some(agent) = &options.user_agent {
            builder = builder.with_user_agent(agent);
        }
        for script in &options.initialization_scripts {
            builder = builder.with_initialization_script(script);
        }
        if let Some([red, green, blue, alpha]) = options.background {
            builder = builder.with_background_color((red, green, blue, alpha));
        }
        if options.deny_downloads {
            builder = builder.with_download_started_handler(|_, _| false);
        }
        if options.deny_permissions {
            builder = builder.with_permission_handler(|_| wry::PermissionResponse::Deny);
        }
        if page.inner.on_new_window.borrow().is_some() {
            let (tasks, proxy) = (pages.tasks.clone(), pages.proxy.clone());
            let weak = Rc::downgrade(&page.inner);
            builder = builder.with_new_window_req_handler(move |url, _| {
                let weak = weak.clone();
                // The handler runs on the event loop, with nothing borrowed.
                WindowPages::later(&tasks, &proxy, move || {
                    if let Some(inner) = weak.upgrade() {
                        WebView { inner }.request_new_window(&url);
                    }
                });
                wry::NewWindowResponse::Deny
            });
        }
        builder = match content {
            Content::Url(url) => builder.with_url(url),
            Content::Html(html) => builder.with_html(html),
        };
        let (tasks, proxy) = (pages.tasks.clone(), pages.proxy.clone());
        let weak = Rc::downgrade(&page.inner);
        builder = builder.with_ipc_handler(move |request| {
            let message = request.body().clone();
            let weak = weak.clone();
            WindowPages::later(&tasks, &proxy, move || {
                if let Some(inner) = weak.upgrade() {
                    WebView { inner }.deliver_message(&message);
                }
            });
        });
        let weak = Rc::downgrade(&page.inner);
        builder = builder.with_navigation_handler(move |url| {
            weak.upgrade()
                .is_none_or(|inner| WebView { inner }.allows_navigation(&url))
        });
        let (tasks, proxy) = (pages.tasks.clone(), pages.proxy.clone());
        let weak = Rc::downgrade(&page.inner);
        builder = builder.with_document_title_changed_handler(move |title| {
            let weak = weak.clone();
            WindowPages::later(&tasks, &proxy, move || {
                if let Some(inner) = weak.upgrade() {
                    inner.title.set(title);
                }
            });
        });
        let (tasks, proxy) = (pages.tasks.clone(), pages.proxy.clone());
        let weak = Rc::downgrade(&page.inner);
        builder = builder.with_on_page_load_handler(move |event, url| {
            let weak = weak.clone();
            WindowPages::later(&tasks, &proxy, move || {
                if let Some(inner) = weak.upgrade() {
                    inner.loading.set(matches!(event, PageLoadEvent::Started));
                    if !url.is_empty() && !url.starts_with("data:") {
                        inner.url.set(url);
                    }
                }
            });
        });
        builder.build_as_child(window).map_err(failed)?
    };
    pages.live.set(pages.live.get() + 1);
    Ok(Native {
        view,
        _context: context,
        live: pages.live.clone(),
        place: Cell::new(Some(place)),
        visible: Cell::new(true),
    })
}

/// Moves the page to `place`, or hides it when there is none.
pub(crate) fn place(inner: &Inner, place: Option<Rect>) {
    let guard = inner.native.borrow();
    let Some(native) = guard.as_ref() else {
        return;
    };
    let result = match place {
        Some(rect) => {
            let mut result = Ok(());
            if native.place.get() != Some(rect) {
                native.place.set(Some(rect));
                result = native.view.set_bounds(wry_rect(rect));
            }
            if !native.visible.get() {
                native.visible.set(true);
                result = result.and(native.view.set_visible(true));
            }
            result
        }
        None if native.visible.get() => {
            native.visible.set(false);
            native.view.set_visible(false)
        }
        None => Ok(()),
    };
    drop(guard);
    if let Err(error) = result {
        inner.error.set(Some(failed(error)));
    }
}

/// Applies new content and what was asked of the page, once it exists.
pub(crate) fn flush(inner: &Inner) {
    let guard = inner.native.borrow();
    let Some(native) = guard.as_ref() else {
        return;
    };
    let mut result = Ok(());
    if inner.content_changed.replace(false) {
        result = match &*inner.content.borrow() {
            Content::Url(url) => native.view.load_url(url),
            Content::Html(html) => native.view.load_html(html),
        };
    }
    let commands = std::mem::take(&mut *inner.pending.borrow_mut());
    for command in commands {
        let done = match command {
            Command::Eval(script) => native.view.evaluate_script(&script),
            Command::Reload => native.view.reload(),
            Command::Focus => native.view.focus(),
            Command::ReleaseFocus => native.view.focus_parent(),
        };
        result = result.and(done);
    }
    drop(guard);
    if let Err(error) = result {
        inner.error.set(Some(failed(error)));
    }
}
