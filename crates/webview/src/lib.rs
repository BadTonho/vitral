//! Web content inside Vitral interfaces, using the system's web engine: WebView2 on
//! Windows, WKWebView on macOS and WebKitGTK on Linux.
//!
//! Add a [`WebViewExtension`] to the application, then place a [`webview`] element in any
//! view:
//!
//! ```no_run
//! use vitral_platform::{App, WindowOptions};
//! use vitral_view::{column, text};
//! use vitral_webview::{WebView, WebViewExtension, webview};
//!
//! App::new()
//!     .extension(WebViewExtension::new())
//!     .window(WindowOptions::new("Help"), || {
//!         let page = WebView::url("https://example.com");
//!         let title = page.clone();
//!         column((text(move || title.title()), webview(&page).grow(1.0)))
//!     })
//!     .run()
//!     .unwrap();
//! ```
//!
//! The page is a native window over the interface, so it always shows above what Vitral
//! draws. While a menu, popover or dialog covers its element, it is hidden, and the
//! element's own background shows instead. When a scroll container cuts off part of the
//! element, the page is fitted to the part left visible.
//!
//! Pages talk to the application with `window.ipc.postMessage(text)`, received by
//! [`WebView::on_message`], and the application runs scripts in them with
//! [`WebView::eval`].
//!
//! On Linux, pages need WebKitGTK and an X11 session (including XWayland); in a Wayland
//! window they report [`WebViewError::Unsupported`].

mod native;

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fmt,
    path::PathBuf,
    rc::{Rc, Weak},
};
use vitral_core::Rect;
use vitral_platform::{ExtensionCx, ExtensionProxy, PlatformExtension, WindowAccess};
use vitral_reactive::{Signal, effect, on_cleanup, signal};
use vitral_view::{
    Element, NativeBounds, NativeHostHandle, Services, WindowKey, native_host, use_service,
};

/// Why a page cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebViewError {
    /// No [`WebViewExtension`] was added, or the window it belongs to closed.
    Unavailable,
    /// The window system cannot hold a page inside a window, such as Wayland on Linux.
    Unsupported(String),
    /// The web engine failed, for example because it is not installed.
    Failed(String),
}

impl fmt::Display for WebViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WebViewError::Unavailable => f.write_str("webviews are unavailable in this window"),
            WebViewError::Unsupported(reason) => {
                write!(f, "webviews are not supported here: {reason}")
            }
            WebViewError::Failed(reason) => write!(f, "the webview failed: {reason}"),
        }
    }
}

impl std::error::Error for WebViewError {}

/// What a page shows first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Url(String),
    Html(String),
}

/// How a page is set up. Changes after it is created take effect when it is created again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WebViewOptions {
    /// Lets what is behind the element show through the page's transparent parts.
    pub transparent: bool,
    /// Allows the browser's developer tools, where the system supports them.
    pub devtools: bool,
    pub user_agent: Option<String>,
    /// Scripts that run in every page before its own.
    pub initialization_scripts: Vec<String>,
    /// The color shown before the page paints, and behind its transparent parts when it is
    /// not [`transparent`](Self::transparent), as red, green, blue and alpha.
    pub background: Option<[u8; 4]>,
    /// Refuses the downloads the page starts.
    pub deny_downloads: bool,
    /// Refuses the page's requests for the camera, microphone, location and other
    /// permissions instead of asking the user.
    pub deny_permissions: bool,
}

/// Something asked of a page before it existed, done once it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Eval(String),
    Reload,
    Focus,
    ReleaseFocus,
}

type MessageHandler = Rc<dyn Fn(&str)>;
type NavigationPolicy = Rc<dyn Fn(&str) -> bool>;
type NewWindowHandler = Rc<dyn Fn(&str)>;

pub(crate) struct Inner {
    pub options: RefCell<WebViewOptions>,
    /// What to show: changed by navigating, applied when the page exists.
    pub content: RefCell<Content>,
    /// Whether `content` changed since the page last loaded it.
    pub content_changed: Cell<bool>,
    pub pending: RefCell<Vec<Command>>,
    pub native: RefCell<Option<native::Native>>,
    pub title: Signal<String>,
    pub loading: Signal<bool>,
    pub url: Signal<String>,
    pub error: Signal<Option<WebViewError>>,
    pub on_message: RefCell<Vec<MessageHandler>>,
    pub on_navigation: RefCell<Option<NavigationPolicy>>,
    pub on_new_window: RefCell<Option<NewWindowHandler>>,
}

/// A web page, shown by a [`webview`] element. Clones share the page, so one clone can go
/// into the element and others into event handlers.
#[derive(Clone)]
pub struct WebView {
    pub(crate) inner: Rc<Inner>,
}

impl WebView {
    fn new(content: Content) -> Self {
        let url = match &content {
            Content::Url(url) => url.clone(),
            Content::Html(_) => String::new(),
        };
        Self {
            inner: Rc::new(Inner {
                options: RefCell::new(WebViewOptions::default()),
                content: RefCell::new(content),
                content_changed: Cell::new(false),
                pending: RefCell::new(Vec::new()),
                native: RefCell::new(None),
                title: signal(String::new()),
                loading: signal(false),
                url: signal(url),
                error: signal(None),
                on_message: RefCell::new(Vec::new()),
                on_navigation: RefCell::new(None),
                on_new_window: RefCell::new(None),
            }),
        }
    }

    /// A page that loads `url`.
    pub fn url(url: impl Into<String>) -> Self {
        Self::new(Content::Url(url.into()))
    }

    /// A page showing `html`.
    pub fn html(html: impl Into<String>) -> Self {
        Self::new(Content::Html(html.into()))
    }

    /// Changes how the page is set up.
    #[must_use]
    pub fn options(self, options: WebViewOptions) -> Self {
        *self.inner.options.borrow_mut() = options;
        self
    }

    #[must_use]
    pub fn transparent(self, transparent: bool) -> Self {
        self.inner.options.borrow_mut().transparent = transparent;
        self
    }

    #[must_use]
    pub fn devtools(self, devtools: bool) -> Self {
        self.inner.options.borrow_mut().devtools = devtools;
        self
    }

    #[must_use]
    pub fn user_agent(self, user_agent: impl Into<String>) -> Self {
        self.inner.options.borrow_mut().user_agent = Some(user_agent.into());
        self
    }

    /// Adds a script that runs in every page before its own.
    #[must_use]
    pub fn initialization_script(self, script: impl Into<String>) -> Self {
        self.inner
            .options
            .borrow_mut()
            .initialization_scripts
            .push(script.into());
        self
    }

    /// The color shown before the page paints, as red, green, blue and alpha.
    #[must_use]
    pub fn background(self, rgba: [u8; 4]) -> Self {
        self.inner.options.borrow_mut().background = Some(rgba);
        self
    }

    /// Refuses, or allows again, the downloads the page starts.
    #[must_use]
    pub fn deny_downloads(self, deny: bool) -> Self {
        self.inner.options.borrow_mut().deny_downloads = deny;
        self
    }

    /// Refuses, or lets the engine ask the user about, the page's permission requests.
    #[must_use]
    pub fn deny_permissions(self, deny: bool) -> Self {
        self.inner.options.borrow_mut().deny_permissions = deny;
        self
    }

    /// Loads `url`.
    pub fn navigate(&self, url: impl Into<String>) {
        let url = url.into();
        self.inner.url.set(url.clone());
        self.set_content(Content::Url(url));
    }

    /// Shows `html`.
    pub fn load_html(&self, html: impl Into<String>) {
        self.set_content(Content::Html(html.into()));
    }

    fn set_content(&self, content: Content) {
        *self.inner.content.borrow_mut() = content;
        self.inner.content_changed.set(true);
        native::flush(&self.inner);
    }

    /// Runs `script` in the page. Before the page exists, it runs once it does.
    pub fn eval(&self, script: impl Into<String>) {
        self.command(Command::Eval(script.into()));
    }

    pub fn reload(&self) {
        self.command(Command::Reload);
    }

    /// Gives the page the keyboard focus.
    pub fn focus(&self) {
        self.command(Command::Focus);
    }

    /// Gives the keyboard back to the window, after the page had it. Focusing an element
    /// does not take the keyboard from a page the user clicked, since the page is a native
    /// window of its own.
    pub fn release_focus(&self) {
        self.command(Command::ReleaseFocus);
    }

    fn command(&self, command: Command) {
        self.inner.pending.borrow_mut().push(command);
        native::flush(&self.inner);
    }

    /// Calls `handler` with each text the page sends with `window.ipc.postMessage`. Treat it
    /// as input from outside the application: check it before acting on it.
    pub fn on_message(&self, handler: impl Fn(&str) + 'static) {
        self.inner.on_message.borrow_mut().push(Rc::new(handler));
    }

    /// Decides which addresses the page may navigate to: `policy` returns `false` to block
    /// one. It runs while the engine waits, so it should decide from the address alone.
    pub fn on_navigation(&self, policy: impl Fn(&str) -> bool + 'static) {
        *self.inner.on_navigation.borrow_mut() = Some(Rc::new(policy));
    }

    /// Keeps the page from opening windows of its own, such as for links with
    /// `target="_blank"` or `window.open`: each address it asks for goes to `handler`
    /// instead, which may open it elsewhere. Set it before the page is created.
    pub fn on_new_window(&self, handler: impl Fn(&str) + 'static) {
        *self.inner.on_new_window.borrow_mut() = Some(Rc::new(handler));
    }

    /// Whether the page may open a window for `url`, as the engine asks when the page tries.
    /// With [`WebView::on_new_window`] set, it never may, and the handler receives `url`;
    /// tests call it to act as the page.
    pub fn request_new_window(&self, url: &str) -> bool {
        let handler = self.inner.on_new_window.borrow().clone();
        match handler {
            Some(handler) => {
                handler(url);
                false
            }
            None => true,
        }
    }

    /// The page's title; reading it in a closure property follows changes.
    pub fn title(&self) -> String {
        self.inner.title.get()
    }

    /// Whether a page is loading.
    pub fn is_loading(&self) -> bool {
        self.inner.loading.get()
    }

    /// The address last navigated to or loaded.
    pub fn current_url(&self) -> String {
        self.inner.url.get()
    }

    /// Why the page cannot be shown, if it cannot.
    pub fn error(&self) -> Option<WebViewError> {
        self.inner.error.get()
    }

    /// Whether a native page exists for it now.
    pub fn is_created(&self) -> bool {
        self.inner.native.borrow().is_some()
    }

    /// What a message from the page does, as if the page had sent it. The extension calls it
    /// for real messages; tests call it to act as the page.
    pub fn deliver_message(&self, message: &str) {
        let handlers: Vec<MessageHandler> = self.inner.on_message.borrow().clone();
        for handler in handlers {
            handler(message);
        }
    }

    /// Whether the page may go to `url`, by the policy given to [`WebView::on_navigation`].
    pub fn allows_navigation(&self, url: &str) -> bool {
        let policy = self.inner.on_navigation.borrow().clone();
        policy.is_none_or(|policy| policy(url))
    }
}

impl fmt::Debug for WebView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebView")
            .field("content", &self.inner.content.borrow())
            .field("created", &self.is_created())
            .finish_non_exhaustive()
    }
}

/// Where a page with these bounds goes, in logical pixels of the window, or `None` when it
/// should be hidden.
pub fn placement(bounds: Option<NativeBounds>) -> Option<Rect> {
    let bounds = bounds?;
    bounds.is_shown().then_some(bounds.visible)
}

/// An element showing `page`. Size it like any element, for example with
/// [`Element::grow`] or [`Element::size`]; give it a background to show while the page is
/// hidden or loading.
pub fn webview(page: &WebView) -> Element {
    let handle = NativeHostHandle::new();
    let host = use_service::<WindowPages>();
    let page = page.clone();
    if host.is_none() {
        page.inner.error.set(Some(WebViewError::Unavailable));
    }
    let synced = page.clone();
    let window = host.clone();
    effect(move || {
        let bounds = handle.bounds();
        if let Some(host) = &window {
            host.sync(&synced, placement(bounds));
        }
    });
    let weak = Rc::downgrade(&page.inner);
    on_cleanup(move || {
        // The element left the interface: the native page goes with it.
        if let Some(inner) = weak.upgrade() {
            inner.native.borrow_mut().take();
        }
    });
    native_host(handle)
}

/// Work a native page's callbacks leave for the event loop, which runs it with nothing
/// borrowed.
pub(crate) type Tasks = Rc<RefCell<VecDeque<Box<dyn FnOnce()>>>>;

/// The pages of one window and what creating them needs.
pub(crate) struct WindowPages {
    pub key: WindowKey,
    pub access: RefCell<Option<WindowAccess>>,
    pub data_dir: Option<PathBuf>,
    pub tasks: Tasks,
    pub proxy: ExtensionProxy,
    pub live: Rc<Cell<usize>>,
}

/// Asks the event loop to run the tasks.
#[derive(Debug)]
pub(crate) struct RunTasks;

impl WindowPages {
    fn sync(&self, page: &WebView, place: Option<Rect>) {
        let created = page.inner.native.borrow().is_some();
        if created {
            native::place(&page.inner, place);
            return;
        }
        let Some(place) = place else {
            return;
        };
        let access = self.access.borrow().clone();
        let Some(access) = access else {
            page.inner.error.set(Some(WebViewError::Unavailable));
            return;
        };
        match native::create(self, &access, page, place) {
            Ok(created) => {
                *page.inner.native.borrow_mut() = Some(created);
                page.inner.error.set(None);
                native::flush(&page.inner);
            }
            Err(error) => page.inner.error.set(Some(error)),
        }
    }

    /// Leaves `task` for the event loop and wakes it. Called from the engine's callbacks.
    pub(crate) fn later(tasks: &Tasks, proxy: &ExtensionProxy, task: impl FnOnce() + 'static) {
        tasks.borrow_mut().push_back(Box::new(task));
        proxy.send(RunTasks);
    }
}

/// Lets the application's windows show [`webview`] elements. Add it with
/// [`App::extension`](vitral_platform::App::extension).
pub struct WebViewExtension {
    data_dir: Option<PathBuf>,
    proxy: Option<ExtensionProxy>,
    tasks: Tasks,
    windows: Vec<Weak<WindowPages>>,
    live: Rc<Cell<usize>>,
}

impl WebViewExtension {
    pub fn new() -> Self {
        Self {
            data_dir: None,
            proxy: None,
            tasks: Tasks::default(),
            windows: Vec::new(),
            live: Rc::new(Cell::new(0)),
        }
    }

    /// Where pages keep cookies, storage and caches. Without it, each system's default is
    /// used; on Windows that is a folder next to the executable, which may not be writable,
    /// so installed applications should give a folder in the user's data directory.
    #[must_use]
    pub fn data_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.data_dir = Some(path.into());
        self
    }
}

impl Default for WebViewExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformExtension for WebViewExtension {
    fn started(&mut self, cx: &mut ExtensionCx) {
        self.proxy = Some(cx.proxy());
        if let Err(error) = native::start() {
            cx.report(error.to_string());
        }
    }

    fn services(&mut self, window: &WindowAccess, services: &mut Services) {
        let Some(proxy) = self.proxy.clone() else {
            return;
        };
        let pages = Rc::new(WindowPages {
            key: window.key(),
            access: RefCell::new(Some(window.clone())),
            data_dir: self.data_dir.clone(),
            tasks: self.tasks.clone(),
            proxy,
            live: self.live.clone(),
        });
        self.windows.retain(|pages| pages.strong_count() > 0);
        self.windows.push(Rc::downgrade(&pages));
        services.insert(pages);
    }

    fn window_closed(&mut self, window: WindowKey, _cx: &mut ExtensionCx) {
        // Pages still held by the closed window's views must not keep it alive.
        for pages in self.windows.iter().filter_map(Weak::upgrade) {
            if pages.key == window {
                pages.access.borrow_mut().take();
            }
        }
    }

    fn message(&mut self, message: Box<dyn std::any::Any + Send>, _cx: &mut ExtensionCx) {
        if message.downcast::<RunTasks>().is_err() {
            return;
        }
        loop {
            let task = self.tasks.borrow_mut().pop_front();
            let Some(task) = task else { break };
            task();
        }
    }

    fn about_to_wait(&mut self, cx: &mut ExtensionCx) {
        if let Some(wake) = native::pump(self.live.get()) {
            cx.wake_at(wake);
        }
    }
}

impl fmt::Debug for WebViewExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebViewExtension")
            .field("data_dir", &self.data_dir)
            .finish_non_exhaustive()
    }
}
